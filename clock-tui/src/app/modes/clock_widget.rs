use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread,
    thread::JoinHandle,
    time::{Duration, Instant},
};

use ratatui::{
    buffer::Buffer,
    layout::{Constraint, Direction, Layout, Rect},
};

use crate::config::{
    ClockWidgetConfig, ClockWidgetPopupActionConfig, WidgetPosition, DEFAULT_WIDGET_REFRESH_SECS,
    DEFAULT_WIDGET_TIMEOUT_SECS,
};

pub(crate) mod ansi;
mod command;
mod layout;
mod popup;
mod theme;
mod widget;

use command::run_command;
use layout::{bottom_widget_height, padded_widget_area, rect_contains, WIDGET_COLUMN_SPACING};
pub(crate) use layout::{clock_height_for_size, clock_size_for_area, visible_widget_count};
use popup::{PopupMessage, WidgetPopup};
use theme::{collect_groups, normalize_themes};
pub(crate) use theme::{normalize_theme_name, ClockTheme, ThemeRegistry};
use widget::{ClockWidget, WidgetMessage};

const DEFAULT_REFRESH: Duration = Duration::from_secs(DEFAULT_WIDGET_REFRESH_SECS);
pub(super) const DEFAULT_TIMEOUT: Duration = Duration::from_secs(DEFAULT_WIDGET_TIMEOUT_SECS);
const SQUARE_TERMINAL_WIDGETS: usize = 2;
const WIDE_TERMINAL_WIDGETS: usize = 4;
const ULTRAWIDE_TERMINAL_WIDGETS: usize = 6;

// Terminal cells are generally about twice as tall as they are wide in pixels.
// Use this to approximate visual aspect ratio from character-cell dimensions.
const CELL_HEIGHT_TO_WIDTH_RATIO: f32 = 2.0;
const WIDE_TERMINAL_ASPECT: f32 = 1.5;
const ULTRAWIDE_TERMINAL_ASPECT: f32 = 2.2;
const WORKER_POLL_INTERVAL: Duration = Duration::from_millis(50);
const PROCESS_GROUP_KILL_GRACE: Duration = Duration::from_millis(100);
const MAX_WIDGET_OUTPUT_BYTES: usize = 64 * 1024;
const CLOCK_GLYPH_COLUMNS: usize = 6;
const CLOCK_GLYPH_ROWS: usize = 5;
const CLOCK_CHARACTER_SPACING: u16 = 2;
const CLOCK_HORIZONTAL_MARGIN: u16 = 4;
// The rows the clock block reserves around its digits, named because the sum
// used to be a single 4 that nobody could take apart. Two above and one below,
// which read as the same margin on screen: the widget area under the clock
// adds a padding row of its own, so one row here is already two blank rows
// between the last digit and the first line of a widget.
const CLOCK_TOP_MARGIN: u16 = 2;
const CLOCK_HEADER_GAP: u16 = 1;
const CLOCK_BOTTOM_MARGIN: u16 = 1;
// When bottom-positioned widgets coexist with the widget row, the row keeps at
// least this many rows so the columns stay usable.
const MIN_WIDGET_ROW_HEIGHT: u16 = 8;
// A bottom widget that can't get at least this many rows is hidden instead of
// rendering an unusable sliver.
const MIN_BOTTOM_WIDGET_HEIGHT: u16 = 3;
const WIDGET_THEME_ENV: &str = "TCLOCK_WIDGET_THEME";
const WIDGET_WIDTH_ENV: &str = "TCLOCK_WIDGET_WIDTH";
const POPUP_MAX_WIDTH: u16 = 110;
const POPUP_MAX_HEIGHT: u16 = 30;
const POPUP_MARGIN: u16 = 2;
const THEME_POPUP_DURATION: Duration = Duration::from_secs(2);
const THEME_POPUP_HEIGHT: u16 = 3;
const THEME_POPUP_MARGIN: u16 = 1;

pub(crate) struct ClockWidgets {
    widgets: Vec<ClockWidget>,
    tx: Sender<WidgetMessage>,
    rx: Receiver<WidgetMessage>,
    cancel: Arc<AtomicBool>,
    viewports: Vec<Rect>,
    active_widget: Option<usize>,
    themes: Vec<String>,
    theme_index: usize,
    theme_registry: ThemeRegistry,
    theme_popup_started_at: Option<Instant>,
    theme_popup_saved: bool,
    groups: Vec<String>,
    group_index: usize,
    popup_tx: Sender<PopupMessage>,
    popup_rx: Receiver<PopupMessage>,
    popup: Option<WidgetPopup>,
    popup_viewport: Rect,
    popup_cancel: Option<Arc<AtomicBool>>,
    popup_handle: Option<JoinHandle<()>>,
}

impl ClockWidgets {
    pub(crate) fn new(configs: Vec<ClockWidgetConfig>, themes: Vec<String>) -> Self {
        let (tx, rx) = mpsc::channel();
        let (popup_tx, popup_rx) = mpsc::channel();
        let now = Instant::now();

        Self {
            groups: collect_groups(&configs),
            widgets: configs
                .into_iter()
                .map(|config| ClockWidget::from_config(config, now))
                .collect(),
            tx,
            rx,
            cancel: Arc::new(AtomicBool::new(false)),
            viewports: Vec::new(),
            active_widget: None,
            themes: normalize_themes(themes),
            theme_index: 0,
            theme_registry: ThemeRegistry::default(),
            theme_popup_started_at: None,
            theme_popup_saved: true,
            group_index: 0,
            popup_tx,
            popup_rx,
            popup: None,
            popup_viewport: Rect::default(),
            popup_cancel: None,
            popup_handle: None,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.widgets.is_empty()
    }

    /// Remove every widget from the active layout. Running commands may finish,
    /// but `tick` will not schedule another refresh while they remain hidden.
    pub(crate) fn hide_all(&mut self) {
        for widget in &mut self.widgets {
            widget.visible = false;
        }
        self.viewports.fill(Rect::default());
        self.active_widget = None;
    }

    pub(crate) fn tick(&mut self) {
        let now = Instant::now();
        self.collect_widget_results(now);
        self.collect_popup_result();
        self.start_due_widgets(now);
    }

    /// Takes whatever the workers finished since the last tick. A result that
    /// arrives after a rerun was requested is dropped: it was produced with the
    /// old theme or the old width, so showing it would be a step backwards.
    fn collect_widget_results(&mut self, now: Instant) {
        let mut finished = Vec::new();

        while let Ok(message) = self.rx.try_recv() {
            let Some(widget) = self.widgets.get_mut(message.index) else {
                continue;
            };
            if !widget.rerun_requested {
                widget.output = message.output;
            }
            widget.clamp_scroll_to_output();
            widget.running = false;
            widget.next_run = if widget.rerun_requested {
                widget.rerun_requested = false;
                now
            } else {
                now + widget.refresh
            };
            finished.extend(widget.handle.take());
        }

        for handle in finished {
            let _ = handle.join();
        }
    }

    /// Starts every visible widget whose refresh is due. Hidden widgets and
    /// widgets outside the active group are skipped, which is what makes a
    /// hidden group cost no subprocesses.
    fn start_due_widgets(&mut self, now: Instant) {
        let theme = self.current_theme().to_string();
        let current_group = self.current_group().map(str::to_string);

        for (index, widget) in self.widgets.iter_mut().enumerate() {
            let in_active_group = widget
                .group
                .as_deref()
                .is_none_or(|group| current_group.as_deref() == Some(group));
            if !widget.visible || !in_active_group || widget.running || now < widget.next_run {
                continue;
            }

            widget.running = true;
            let command = widget.command.clone();
            let timeout = widget.timeout;
            let theme = theme.clone();
            let viewport_width = (widget.viewport_width > 0).then_some(widget.viewport_width);
            let tx = self.tx.clone();
            let cancel = self.cancel.clone();

            widget.handle = Some(thread::spawn(move || {
                let output = run_command(command, timeout, cancel, theme, viewport_width);
                let _ = tx.send(WidgetMessage { index, output });
            }));
        }
    }

    pub(crate) fn render(
        &mut self,
        area: Rect,
        terminal_area: Rect,
        buf: &mut Buffer,
        theme: ClockTheme,
    ) {
        self.viewports = vec![Rect::default(); self.widgets.len()];
        for widget in &mut self.widgets {
            widget.visible = false;
        }
        if area.height == 0 || area.width == 0 {
            return;
        }

        let row_indices = self.indices_at(WidgetPosition::Auto);
        let bottom_indices = self.indices_at(WidgetPosition::Bottom);
        let row_count = visible_widget_count(terminal_area, row_indices.len());

        let bottom_heights = self.bottom_heights(&bottom_indices, area, row_count > 0);
        let bottom_total: u16 = bottom_heights.iter().map(|(_, height)| height).sum();
        let row_area = Rect {
            height: area.height - bottom_total,
            ..area
        };

        self.render_row(&row_indices[..row_count], row_area, buf, theme);
        self.render_bottom_band(&bottom_heights, area, area.y + row_area.height, buf, theme);
    }

    /// Indices of the widgets at `position` that belong to the active group.
    fn indices_at(&self, position: WidgetPosition) -> Vec<usize> {
        self.widgets
            .iter()
            .enumerate()
            .filter(|(_, widget)| widget.position == position && self.in_active_group(widget))
            .map(|(index, _)| index)
            .collect()
    }

    /// How tall each bottom widget gets: what its content needs, capped by what
    /// is left. One that cannot get `MIN_BOTTOM_WIDGET_HEIGHT` gets zero and is
    /// hidden, because a one-row sliver of a frame is unreadable anyway.
    fn bottom_heights(
        &self,
        indices: &[usize],
        area: Rect,
        row_present: bool,
    ) -> Vec<(usize, u16)> {
        let budget = if row_present {
            area.height.saturating_sub(MIN_WIDGET_ROW_HEIGHT)
        } else {
            area.height
        };

        let mut heights = Vec::new();
        let mut used: u16 = 0;
        for &index in indices {
            let widget = &self.widgets[index];
            let needed = bottom_widget_height(&widget.title(), &widget.output, area.width);
            let granted = needed.min(budget.saturating_sub(used));
            if granted < MIN_BOTTOM_WIDGET_HEIGHT {
                heights.push((index, 0));
                continue;
            }
            heights.push((index, granted));
            used = used.saturating_add(granted);
        }
        heights
    }

    fn render_row(&mut self, indices: &[usize], area: Rect, buf: &mut Buffer, theme: ClockTheme) {
        if indices.is_empty() || area.height == 0 {
            return;
        }

        let constraints = (0..indices.len())
            .map(|_| Constraint::Ratio(1, indices.len() as u32))
            .collect::<Vec<_>>();
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .spacing(WIDGET_COLUMN_SPACING)
            .constraints(constraints)
            .split(area);

        for (&index, chunk) in indices.iter().zip(chunks.iter()) {
            self.render_widget_in(index, padded_widget_area(*chunk), buf, theme);
        }
    }

    fn render_bottom_band(
        &mut self,
        heights: &[(usize, u16)],
        area: Rect,
        mut y: u16,
        buf: &mut Buffer,
        theme: ClockTheme,
    ) {
        for &(index, height) in heights {
            if height == 0 {
                continue;
            }
            let band = Rect {
                x: area.x,
                y,
                width: area.width,
                height,
            };
            y = y.saturating_add(height);
            self.render_widget_in(index, padded_widget_area(band), buf, theme);
        }
    }

    /// Places one widget in its viewport. Recording the viewport is what makes
    /// mouse scrolling and the width handed to the subprocess agree with what
    /// was actually drawn.
    fn render_widget_in(
        &mut self,
        index: usize,
        viewport: Rect,
        buf: &mut Buffer,
        theme: ClockTheme,
    ) {
        self.viewports[index] = viewport;
        let widget = &mut self.widgets[index];
        widget.set_viewport_width(viewport.width);
        widget.visible = true;
        widget.render(viewport, buf, theme);
    }

    pub(crate) fn scroll_at(&mut self, column: u16, row: u16, delta: i16) {
        if self.popup.is_some() {
            self.scroll_popup(delta);
            return;
        }
        if let Some(index) = self.hit_test(column, row) {
            self.active_widget = Some(index);
            if let Some(widget) = self.widgets.get_mut(index) {
                widget.scroll_by(delta);
            }
        }
    }

    pub(crate) fn scroll_active_to_top(&mut self) {
        if let Some(popup) = self.popup.as_mut() {
            popup.scroll = 0;
            return;
        }
        if let Some(widget) = self
            .active_widget
            .and_then(|index| self.widgets.get_mut(index))
        {
            widget.scroll = 0;
        }
    }

    pub(crate) fn scroll_active_to_bottom(&mut self) {
        if let Some(popup) = self.popup.as_mut() {
            popup.scroll = popup.max_scroll(self.popup_viewport);
            return;
        }
        if let Some(index) = self.active_widget {
            if let (Some(widget), Some(area)) =
                (self.widgets.get_mut(index), self.viewports.get(index))
            {
                widget.scroll = widget.max_scroll(*area);
            }
        }
    }

    fn hit_test(&self, column: u16, row: u16) -> Option<usize> {
        self.viewports
            .iter()
            .position(|area| rect_contains(*area, column, row))
    }
}

impl Drop for ClockWidgets {
    fn drop(&mut self) {
        self.close_popup();
        self.cancel.store(true, Ordering::Relaxed);
        for widget in &mut self.widgets {
            if let Some(handle) = widget.handle.take() {
                let _ = handle.join();
            }
        }
    }
}

/// Applies a signed scroll delta without wrapping past either end. Both the
/// widget and the popup scroll this way, and a difference between them would
/// show up as the mouse wheel behaving differently inside a popup.
pub(super) fn scrolled_by(scroll: u16, delta: i16) -> u16 {
    if delta.is_negative() {
        scroll.saturating_sub(delta.unsigned_abs())
    } else {
        scroll.saturating_add(delta as u16)
    }
}

pub(super) fn duration_or_default(secs: u64, default: Duration) -> Duration {
    if secs == 0 {
        default
    } else {
        Duration::from_secs(secs)
    }
}

#[cfg(test)]
mod tests;
