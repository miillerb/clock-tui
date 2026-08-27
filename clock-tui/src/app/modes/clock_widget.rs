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
    style::Style,
    text::{Line, Text},
    widgets::{Block, Clear, Paragraph, Widget, Wrap},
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

use ansi::{ansi_lines, widget_text};
use command::run_command;
use layout::{bottom_widget_height, padded_widget_area, rect_contains, widget_text_height};
pub(crate) use layout::{clock_height_for_size, clock_size_for_area, visible_widget_count};
use popup::{
    centered_popup_area, popup_action, popup_title, top_right_popup_area, PopupMessage,
    WidgetPopup, WidgetPopupAction,
};
pub(crate) use theme::{normalize_theme_name, ClockTheme, ThemeRegistry};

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
const CLOCK_HEADER_VERTICAL_PADDING: u16 = 4;
const CLOCK_NO_HEADER_VERTICAL_PADDING: u16 = 2;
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

struct ClockWidget {
    title: Option<String>,
    command: Vec<String>,
    popup_actions: Vec<WidgetPopupAction>,
    refresh: Duration,
    timeout: Duration,
    position: WidgetPosition,
    group: Option<String>,
    output: String,
    running: bool,
    visible: bool,
    scroll: u16,
    next_run: Instant,
    rerun_requested: bool,
    viewport_width: u16,
    handle: Option<JoinHandle<()>>,
}

struct WidgetMessage {
    index: usize,
    output: String,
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

    /// Accepts a popup result only for the popup still open, so a result from
    /// one closed in the meantime cannot appear over its replacement.
    fn collect_popup_result(&mut self) {
        let mut finished = false;

        while let Ok(message) = self.popup_rx.try_recv() {
            let Some(popup) = self.popup.as_mut() else {
                continue;
            };
            if popup.widget_index != message.widget_index
                || popup.action_index != message.action_index
            {
                continue;
            }
            popup.output = message.output;
            popup.clamp_scroll(self.popup_viewport);
            finished = true;
        }

        if finished {
            if let Some(handle) = self.popup_handle.take() {
                let _ = handle.join();
            }
            self.popup_cancel = None;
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

    pub(crate) fn cycle_theme(&mut self) -> Option<String> {
        if self.themes.len() <= 1 {
            return None;
        }

        self.theme_index = (self.theme_index + 1) % self.themes.len();
        self.theme_popup_started_at = Some(Instant::now());
        self.theme_popup_saved = true;
        let now = Instant::now();
        for widget in &mut self.widgets {
            if widget.visible {
                widget.output = "Loading...".to_string();
                widget.scroll = 0;
            }
            if widget.running {
                widget.rerun_requested = true;
            } else {
                widget.next_run = now;
            }
        }
        Some(self.current_theme().to_string())
    }

    pub(crate) fn mark_theme_not_saved(&mut self) {
        self.theme_popup_saved = false;
    }

    /// Switch to the next widget group. Widgets outside the new group stop
    /// refreshing (they are no longer visible) but keep their last output, so
    /// coming back to a group is instant instead of showing "Loading...".
    pub(crate) fn cycle_group(&mut self) {
        if self.groups.len() <= 1 {
            return;
        }

        self.group_index = (self.group_index + 1) % self.groups.len();
        self.active_widget = None;
    }

    fn current_group(&self) -> Option<&str> {
        self.groups.get(self.group_index).map(String::as_str)
    }

    /// A widget is eligible for layout when it has no group (always shown) or
    /// its group is the active one.
    fn in_active_group(&self, widget: &ClockWidget) -> bool {
        match widget.group.as_deref() {
            None => true,
            Some(group) => Some(group) == self.current_group(),
        }
    }

    #[cfg(test)]
    pub(crate) fn current_group_for_test(&self) -> Option<&str> {
        self.current_group()
    }

    fn current_theme(&self) -> &str {
        self.themes
            .get(self.theme_index)
            .map(String::as_str)
            .unwrap_or("default")
    }

    pub(crate) fn set_theme_registry(&mut self, registry: ThemeRegistry) {
        self.theme_registry = registry;
    }

    pub(crate) fn current_clock_theme(&self, base_style: Style) -> ClockTheme {
        ClockTheme::resolve(self.current_theme(), base_style, &self.theme_registry)
    }

    #[cfg(test)]
    pub(crate) fn current_theme_for_test(&self) -> &str {
        self.current_theme()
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

    pub(crate) fn render_popup(
        &mut self,
        terminal_area: Rect,
        buf: &mut Buffer,
        theme: ClockTheme,
    ) {
        let Some(popup) = self.popup.as_mut() else {
            self.popup_viewport = Rect::default();
            return;
        };
        let area = centered_popup_area(terminal_area);
        if area.width == 0 || area.height == 0 {
            self.popup_viewport = Rect::default();
            return;
        }

        Clear.render(area, buf);
        let block = Block::bordered()
            .title(format!(" {} ", popup.title))
            .title_style(theme.widget_title_style)
            .title_bottom(" Esc close · ↑/↓ scroll ")
            .style(theme.widget_style);
        let inner = block.inner(area);
        self.popup_viewport = inner;
        popup.clamp_scroll(inner);
        block.render(area, buf);

        Paragraph::new(Text::from(ansi_lines(&popup.output, theme.widget_style)))
            .style(theme.widget_style)
            .scroll((popup.scroll, 0))
            .wrap(Wrap { trim: false })
            .render(inner, buf);
    }

    pub(crate) fn render_theme_popup(
        &mut self,
        terminal_area: Rect,
        buf: &mut Buffer,
        theme: ClockTheme,
    ) {
        let Some(started_at) = self.theme_popup_started_at else {
            return;
        };
        if Instant::now().saturating_duration_since(started_at) >= THEME_POPUP_DURATION {
            self.theme_popup_started_at = None;
            return;
        }

        let label = if self.theme_popup_saved {
            format!("Tema: {}", self.current_theme())
        } else {
            format!("Tema: {} (não salvo)", self.current_theme())
        };
        let area = top_right_popup_area(terminal_area, Line::from(label.as_str()).width());
        if area.width == 0 || area.height == 0 {
            return;
        }

        Clear.render(area, buf);
        let block = Block::bordered()
            .style(theme.widget_style)
            .border_style(theme.widget_marker_style);
        let inner = block.inner(area);
        block.render(area, buf);
        Paragraph::new(label)
            .style(theme.widget_title_style)
            .render(inner, buf);
    }

    /// Run the popup action bound to `key` for a visible widget.
    ///
    /// The last mouse-scrolled widget wins when it defines the key; otherwise
    /// the first visible widget in config order wins. The clock knows nothing
    /// about action semantics — it only executes the configured command.
    pub(crate) fn open_popup_action(&mut self, key: char) -> bool {
        if self.popup.is_some() {
            return false;
        }
        let Some((widget_index, action_index)) = self.popup_action_target(key) else {
            return false;
        };

        let widget = &self.widgets[widget_index];
        let action = &widget.popup_actions[action_index];
        let title = popup_title(widget, action);
        let command = action.command.clone();
        let timeout = action.timeout;
        let viewport_width = (widget.viewport_width > 0).then_some(widget.viewport_width);
        let theme = self.current_theme().to_string();
        let tx = self.popup_tx.clone();
        let cancel = Arc::new(AtomicBool::new(false));

        self.popup = Some(WidgetPopup {
            widget_index,
            action_index,
            title,
            output: "Loading...".to_string(),
            scroll: 0,
        });
        self.popup_viewport = Rect::default();
        self.popup_cancel = Some(cancel.clone());
        self.popup_handle = Some(thread::spawn(move || {
            let output = run_command(command, timeout, cancel, theme, viewport_width);
            let _ = tx.send(PopupMessage {
                widget_index,
                action_index,
                output,
            });
        }));
        true
    }

    pub(crate) fn close_popup(&mut self) {
        if let Some(cancel) = self.popup_cancel.take() {
            cancel.store(true, Ordering::Relaxed);
        }
        if let Some(handle) = self.popup_handle.take() {
            let _ = handle.join();
        }
        while self.popup_rx.try_recv().is_ok() {}
        self.popup = None;
        self.popup_viewport = Rect::default();
    }

    pub(crate) fn has_popup_open(&self) -> bool {
        self.popup.is_some()
    }

    pub(crate) fn scroll_popup(&mut self, delta: i16) {
        if let Some(popup) = self.popup.as_mut() {
            popup.scroll_by(delta);
            popup.clamp_scroll(self.popup_viewport);
        }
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

    fn popup_action_target(&self, key: char) -> Option<(usize, usize)> {
        self.active_widget
            .filter(|&index| self.widgets.get(index).is_some_and(|widget| widget.visible))
            .and_then(|index| {
                self.widgets[index]
                    .popup_actions
                    .iter()
                    .position(|action| action.key == key)
                    .map(|action_index| (index, action_index))
            })
            .or_else(|| {
                self.widgets
                    .iter()
                    .enumerate()
                    .filter(|(_, widget)| widget.visible)
                    .find_map(|(widget_index, widget)| {
                        widget
                            .popup_actions
                            .iter()
                            .position(|action| action.key == key)
                            .map(|action_index| (widget_index, action_index))
                    })
            })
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

impl ClockWidget {
    /// A widget in its starting state: not running, not yet visible, and due
    /// immediately, so the first frame after startup already dispatches it.
    fn from_config(config: ClockWidgetConfig, now: Instant) -> Self {
        let timeout = duration_or_default(config.timeout_secs, DEFAULT_TIMEOUT);
        let popup_actions = config
            .popup_actions
            .into_iter()
            .map(|action| popup_action(action, &config.command, timeout))
            .collect();

        Self {
            title: config.title,
            command: config.command,
            popup_actions,
            refresh: duration_or_default(config.refresh_secs, DEFAULT_REFRESH),
            timeout,
            position: config.position,
            group: normalize_group(config.group.as_deref()),
            output: "Loading...".to_string(),
            running: false,
            visible: false,
            scroll: 0,
            next_run: now,
            rerun_requested: false,
            viewport_width: 0,
            handle: None,
        }
    }
    fn set_viewport_width(&mut self, width: u16) {
        if self.viewport_width == width {
            return;
        }
        self.viewport_width = width;
        if self.running {
            self.rerun_requested = true;
        } else {
            self.next_run = Instant::now();
        }
    }

    fn render(&mut self, area: Rect, buf: &mut Buffer, theme: ClockTheme) {
        self.clamp_scroll(area);
        let title = self.title();
        let paragraph = Paragraph::new(widget_text(&title, &self.output, theme))
            .style(theme.widget_style)
            .scroll((self.scroll, 0))
            .wrap(Wrap { trim: false });

        paragraph.render(area, buf);
    }

    fn scroll_by(&mut self, delta: i16) {
        self.scroll = scrolled_by(self.scroll, delta);
    }

    fn clamp_scroll(&mut self, area: Rect) {
        self.scroll = self.scroll.min(self.max_scroll(area));
    }

    fn clamp_scroll_to_output(&mut self) {
        let line_count = widget_text_height(&self.title(), &self.output, 1);
        self.scroll = self.scroll.min(line_count.saturating_sub(1));
    }

    fn max_scroll(&self, area: Rect) -> u16 {
        widget_text_height(&self.title(), &self.output, area.width).saturating_sub(area.height)
    }

    fn title(&self) -> String {
        self.title
            .clone()
            .or_else(|| self.command.first().cloned())
            .unwrap_or_else(|| "widget".to_string())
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

fn normalize_themes(themes: Vec<String>) -> Vec<String> {
    themes
        .into_iter()
        .map(|theme| theme.trim().to_string())
        .filter(|theme| !theme.is_empty())
        .collect()
}

/// Trim a configured group name, treating blank as "no group".
fn normalize_group(group: Option<&str>) -> Option<String> {
    group
        .map(str::trim)
        .filter(|group| !group.is_empty())
        .map(str::to_string)
}

/// Group cycle order is the order groups first appear in the config, so the
/// first grouped widget decides which group is shown at startup.
fn collect_groups(configs: &[ClockWidgetConfig]) -> Vec<String> {
    let mut groups: Vec<String> = Vec::new();
    for config in configs {
        if let Some(group) = normalize_group(config.group.as_deref()) {
            if !groups.contains(&group) {
                groups.push(group);
            }
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use ratatui::style::Color;

    use super::*;

    #[test]
    fn visible_widgets_never_exceed_configured_count() {
        let area = Rect::new(0, 0, 240, 50);
        assert_eq!(visible_widget_count(area, 0), 0);
        assert_eq!(visible_widget_count(area, 3), 3);
        assert_eq!(visible_widget_count(area, 10), 6);
    }

    #[test]
    fn empty_title_suppresses_title_line() {
        let untitled = widget_text("", "hello\nworld", default_clock_theme());
        assert_eq!(untitled.lines.len(), 2);

        let titled = widget_text("Health", "hello\nworld", default_clock_theme());
        assert_eq!(titled.lines.len(), 3);

        assert_eq!(widget_text_height("", "one\ntwo", 80), 2);
    }

    #[test]
    fn widget_title_distinguishes_empty_omitted_and_missing() {
        let widgets = ClockWidgets::new(
            vec![
                ClockWidgetConfig {
                    title: Some(String::new()),
                    command: vec!["self-header".to_string()],
                    popup_actions: Vec::new(),
                    refresh_secs: DEFAULT_WIDGET_REFRESH_SECS,
                    timeout_secs: DEFAULT_WIDGET_TIMEOUT_SECS,
                    position: WidgetPosition::Auto,
                    group: None,
                },
                ClockWidgetConfig {
                    title: None,
                    command: vec!["fallback-command".to_string()],
                    popup_actions: Vec::new(),
                    refresh_secs: DEFAULT_WIDGET_REFRESH_SECS,
                    timeout_secs: DEFAULT_WIDGET_TIMEOUT_SECS,
                    position: WidgetPosition::Auto,
                    group: None,
                },
                ClockWidgetConfig {
                    title: None,
                    command: Vec::new(),
                    popup_actions: Vec::new(),
                    refresh_secs: DEFAULT_WIDGET_REFRESH_SECS,
                    timeout_secs: DEFAULT_WIDGET_TIMEOUT_SECS,
                    position: WidgetPosition::Auto,
                    group: None,
                },
            ],
            default_themes(),
        );

        assert_eq!(widgets.widgets[0].title(), "");
        assert_eq!(widgets.widgets[1].title(), "fallback-command");
        assert_eq!(widgets.widgets[2].title(), "widget");
    }

    #[test]
    fn bottom_widget_renders_full_width_under_the_row() {
        let mut widgets = ClockWidgets::new(
            vec![
                widget_config("one"),
                widget_config("two"),
                bottom_widget_config("health"),
            ],
            default_themes(),
        );
        widgets.widgets[2].output = numbered_lines(4);
        let area = Rect::new(0, 2, 80, 38);
        let terminal_area = Rect::new(0, 0, 80, 40);
        let mut buffer = Buffer::empty(terminal_area);

        widgets.render(area, terminal_area, &mut buffer, default_clock_theme());

        // row widgets side by side on top
        assert!(widgets.widgets[0].visible);
        assert!(widgets.widgets[1].visible);
        assert_eq!(widgets.viewports[0].y, widgets.viewports[1].y);
        assert!(widgets.viewports[1].x > widgets.viewports[0].x);

        // bottom widget: full band width, below the row, sized to content
        assert!(widgets.widgets[2].visible);
        let bottom = widgets.viewports[2];
        assert!(bottom.y > widgets.viewports[0].y);
        // band width minus padding
        assert_eq!(bottom.width, area.width - 2);
        // title + 4 output lines
        assert_eq!(bottom.height, 5);
        // band ends at the bottom edge of the widget area
        assert_eq!(bottom.y + bottom.height + 1, area.y + area.height);
    }

    #[test]
    fn bottom_widgets_do_not_count_against_row_widget_limit() {
        let mut configs = (0..ULTRAWIDE_TERMINAL_WIDGETS)
            .map(|index| widget_config(&format!("row-{index}")))
            .collect::<Vec<_>>();
        configs.push(bottom_widget_config("health"));
        let mut widgets = ClockWidgets::new(configs, default_themes());
        widgets.widgets[ULTRAWIDE_TERMINAL_WIDGETS].output = "ok".to_string();
        let area = Rect::new(0, 0, 240, 50);
        let mut buffer = Buffer::empty(area);

        widgets.render(area, area, &mut buffer, default_clock_theme());

        assert_eq!(widgets.widgets.len(), ULTRAWIDE_TERMINAL_WIDGETS + 1);
        assert!(widgets
            .widgets
            .iter()
            .take(ULTRAWIDE_TERMINAL_WIDGETS)
            .all(|widget| widget.visible));
        assert!(widgets.widgets[ULTRAWIDE_TERMINAL_WIDGETS].visible);
        assert!(widgets.viewports[ULTRAWIDE_TERMINAL_WIDGETS].y > widgets.viewports[0].y);
    }

    #[test]
    fn bottom_widget_alone_takes_band_without_row() {
        let mut widgets = ClockWidgets::new(vec![bottom_widget_config("health")], default_themes());
        widgets.widgets[0].output = numbered_lines(3);
        let area = Rect::new(0, 0, 60, 30);
        let mut buffer = Buffer::empty(Rect::new(0, 0, 60, 30));

        widgets.render(area, area, &mut buffer, default_clock_theme());

        assert!(widgets.widgets[0].visible);
        let viewport = widgets.viewports[0];
        assert_eq!(viewport.height, 4); // title + 3 lines
        assert_eq!(viewport.y + viewport.height + 1, area.height);
    }

    #[test]
    fn bottom_widget_is_capped_by_min_row_height() {
        let mut widgets = ClockWidgets::new(
            vec![widget_config("one"), bottom_widget_config("health")],
            default_themes(),
        );
        widgets.widgets[1].output = numbered_lines(100);
        let area = Rect::new(0, 0, 80, 20);
        let mut buffer = Buffer::empty(Rect::new(0, 0, 80, 20));

        widgets.render(area, area, &mut buffer, default_clock_theme());

        // the row keeps its minimum height even with oversized bottom output
        assert!(widgets.viewports[0].height >= MIN_WIDGET_ROW_HEIGHT - 2);
        let bottom = widgets.viewports[1];
        assert!(bottom.height <= area.height - MIN_WIDGET_ROW_HEIGHT);
        assert!(widgets.widgets[1].visible);
    }

    #[test]
    fn hidden_bottom_widget_does_not_run_or_hit_test() {
        let mut widgets = ClockWidgets::new(
            vec![widget_config("one"), bottom_widget_config("health")],
            default_themes(),
        );
        widgets.widgets[1].output = numbered_lines(5);
        // area too small to grant the bottom widget its minimum height
        let area = Rect::new(0, 0, 40, 9);
        let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 9));

        widgets.render(area, area, &mut buffer, default_clock_theme());

        assert!(!widgets.widgets[1].visible);
        assert_eq!(widgets.viewports[1], Rect::default());
        assert_eq!(widgets.hit_test(5, 5), Some(0));
    }

    #[test]
    fn widget_hit_testing_uses_last_rendered_viewports() {
        let mut widgets = ClockWidgets::new(
            vec![widget_config("one"), widget_config("two")],
            default_themes(),
        );
        let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 10));

        widgets.render(
            Rect::new(0, 2, 40, 8),
            Rect::new(0, 0, 40, 10),
            &mut buffer,
            default_clock_theme(),
        );

        assert_eq!(widgets.viewports.len(), 2);
        assert_eq!(widgets.hit_test(1, 3), Some(0));
        assert_eq!(widgets.hit_test(21, 3), Some(1));
        assert_eq!(widgets.hit_test(0, 0), None);
    }

    #[test]
    fn widget_scroll_clamps_and_home_end_target_active_widget() {
        let mut widgets = ClockWidgets::new(
            vec![widget_config("one"), widget_config("two")],
            default_themes(),
        );
        widgets.widgets[0].output = numbered_lines(20);
        widgets.widgets[1].output = numbered_lines(20);
        let mut buffer = Buffer::empty(Rect::new(0, 0, 40, 8));
        widgets.render(
            Rect::new(0, 0, 40, 8),
            Rect::new(0, 0, 40, 8),
            &mut buffer,
            default_clock_theme(),
        );

        widgets.scroll_at(1, 1, 50);
        widgets.render(
            Rect::new(0, 0, 40, 8),
            Rect::new(0, 0, 40, 8),
            &mut buffer,
            default_clock_theme(),
        );
        assert_eq!(widgets.active_widget, Some(0));
        assert_eq!(
            widgets.widgets[0].scroll,
            widgets.widgets[0].max_scroll(widgets.viewports[0])
        );
        assert_eq!(widgets.widgets[1].scroll, 0);

        widgets.scroll_active_to_top();
        assert_eq!(widgets.widgets[0].scroll, 0);
        widgets.scroll_active_to_bottom();
        assert_eq!(
            widgets.widgets[0].scroll,
            widgets.widgets[0].max_scroll(widgets.viewports[0])
        );
    }

    #[test]
    fn groups_cycle_in_first_appearance_order() {
        let mut widgets = ClockWidgets::new(
            vec![
                grouped_widget_config("weather", Some("weather")),
                grouped_widget_config("github", Some("github")),
                grouped_widget_config("forecast", Some("weather")),
            ],
            default_themes(),
        );

        // First group in config order is the one shown at startup.
        assert_eq!(widgets.current_group_for_test(), Some("weather"));

        widgets.cycle_group();
        assert_eq!(widgets.current_group_for_test(), Some("github"));

        // Only two distinct groups, so it wraps back rather than visiting
        // "weather" twice for the two weather widgets.
        widgets.cycle_group();
        assert_eq!(widgets.current_group_for_test(), Some("weather"));
    }

    #[test]
    fn render_shows_active_group_and_always_shows_ungrouped() {
        let mut widgets = ClockWidgets::new(
            vec![
                grouped_widget_config("weather", Some("weather")),
                grouped_widget_config("github", Some("github")),
                grouped_widget_config("calendar", None),
            ],
            default_themes(),
        );
        let area = Rect::new(0, 0, 80, 30);
        let mut buffer = Buffer::empty(area);

        widgets.render(area, area, &mut buffer, default_clock_theme());
        assert!(widgets.widgets[0].visible, "active group is rendered");
        assert!(!widgets.widgets[1].visible, "inactive group is hidden");
        assert!(widgets.widgets[2].visible, "ungrouped is always rendered");

        widgets.cycle_group();
        widgets.render(area, area, &mut buffer, default_clock_theme());
        assert!(!widgets.widgets[0].visible);
        assert!(widgets.widgets[1].visible);
        assert!(widgets.widgets[2].visible);
    }

    #[test]
    fn hidden_group_keeps_its_output_across_a_cycle() {
        let mut widgets = ClockWidgets::new(
            vec![
                grouped_widget_config("weather", Some("weather")),
                grouped_widget_config("github", Some("github")),
            ],
            default_themes(),
        );
        widgets.widgets[0].output = "22C sunny".to_string();

        widgets.cycle_group();
        widgets.cycle_group();

        // Unlike a theme cycle, switching groups must not reset output to
        // "Loading..." — returning to a group should be instant.
        assert_eq!(widgets.widgets[0].output, "22C sunny");
    }

    #[test]
    fn cycling_group_before_render_does_not_refresh_previous_group() {
        let mut widgets = ClockWidgets::new(
            vec![
                grouped_widget_config("weather", Some("weather")),
                grouped_widget_config("github", Some("github")),
            ],
            default_themes(),
        );

        widgets.widgets[0].visible = true;
        assert_eq!(widgets.current_group_for_test(), Some("weather"));

        widgets.cycle_group();
        widgets.tick();

        assert_eq!(widgets.current_group_for_test(), Some("github"));
        assert!(!widgets.widgets[0].running);
        assert!(!widgets.widgets[1].running);
    }

    #[test]
    fn hiding_all_widgets_stops_refreshes_and_preserves_layout_state() {
        let mut weather = grouped_widget_config("weather", Some("weather"));
        weather.popup_actions = vec![popup_action_config('d', &["details"])];
        let mut widgets = ClockWidgets::new(
            vec![weather, grouped_widget_config("github", Some("github"))],
            default_themes(),
        );
        let area = Rect::new(0, 0, 80, 20);
        let mut buffer = Buffer::empty(area);
        widgets.render(area, area, &mut buffer, default_clock_theme());
        widgets.widgets[0].output = "22C sunny".to_string();

        widgets.hide_all();
        widgets.tick();

        assert!(widgets.widgets.iter().all(|widget| !widget.visible));
        assert!(widgets.widgets.iter().all(|widget| !widget.running));
        assert!(widgets
            .viewports
            .iter()
            .all(|area| *area == Rect::default()));
        assert_eq!(widgets.active_widget, None);
        assert!(!widgets.open_popup_action('d'));
        assert_eq!(widgets.current_group_for_test(), Some("weather"));
        assert_eq!(widgets.widgets[0].output, "22C sunny");

        widgets.render(area, area, &mut buffer, default_clock_theme());
        assert!(widgets.widgets[0].visible);
        assert!(!widgets.widgets[1].visible);
        assert_eq!(widgets.widgets[0].output, "22C sunny");
    }

    #[test]
    fn cycling_is_inert_without_at_least_two_groups() {
        let mut widgets = ClockWidgets::new(
            vec![widget_config("a"), widget_config("b")],
            default_themes(),
        );
        let area = Rect::new(0, 0, 80, 30);
        let mut buffer = Buffer::empty(area);

        widgets.cycle_group();

        assert_eq!(widgets.current_group_for_test(), None);
        widgets.render(area, area, &mut buffer, default_clock_theme());
        assert!(widgets.widgets.iter().all(|widget| widget.visible));
    }

    #[test]
    fn blank_group_is_treated_as_ungrouped() {
        let widgets = ClockWidgets::new(
            vec![
                grouped_widget_config("spaces", Some("   ")),
                grouped_widget_config("real", Some("  github  ")),
            ],
            default_themes(),
        );

        assert_eq!(widgets.widgets[0].group, None);
        assert_eq!(widgets.widgets[1].group.as_deref(), Some("github"));
        assert_eq!(widgets.groups, vec!["github".to_string()]);
    }

    fn widget_config(title: &str) -> ClockWidgetConfig {
        ClockWidgetConfig {
            title: Some(title.to_string()),
            command: vec![title.to_string()],
            popup_actions: Vec::new(),
            refresh_secs: DEFAULT_WIDGET_REFRESH_SECS,
            timeout_secs: DEFAULT_WIDGET_TIMEOUT_SECS,
            position: WidgetPosition::Auto,
            group: None,
        }
    }

    fn popup_action_config(key: char, args: &[&str]) -> ClockWidgetPopupActionConfig {
        ClockWidgetPopupActionConfig {
            key,
            label: Some("details".to_string()),
            title: None,
            command: Vec::new(),
            args: args.iter().map(|arg| (*arg).to_string()).collect(),
            timeout_secs: None,
        }
    }

    fn grouped_widget_config(title: &str, group: Option<&str>) -> ClockWidgetConfig {
        ClockWidgetConfig {
            group: group.map(str::to_string),
            ..widget_config(title)
        }
    }

    fn default_themes() -> Vec<String> {
        vec![
            "default".to_string(),
            "evangelion".to_string(),
            "nerv".to_string(),
        ]
    }

    fn default_clock_theme() -> ClockTheme {
        ClockTheme::named("default", Style::default())
    }

    #[test]
    fn visible_widget_popup_action_runs_and_closes() {
        let mut config = widget_config("health");
        config.command = vec!["printf".to_string()];
        config.popup_actions = vec![popup_action_config('d', &["failed unit: example.service"])];
        let mut widgets = ClockWidgets::new(vec![config], default_themes());
        let area = Rect::new(0, 0, 80, 24);
        let mut buffer = Buffer::empty(area);
        widgets.render(area, area, &mut buffer, default_clock_theme());

        assert!(widgets.open_popup_action('d'));
        assert!(widgets.has_popup_open());
        let deadline = Instant::now() + Duration::from_secs(2);
        while widgets
            .popup
            .as_ref()
            .is_some_and(|popup| popup.output == "Loading...")
            && Instant::now() < deadline
        {
            thread::sleep(Duration::from_millis(10));
            widgets.tick();
        }

        assert_eq!(
            widgets.popup.as_ref().map(|popup| popup.output.as_str()),
            Some("failed unit: example.service")
        );
        widgets.render_popup(area, &mut buffer, default_clock_theme());
        assert!(widgets.popup_viewport.width > 0);

        widgets.close_popup();
        assert!(!widgets.has_popup_open());
    }

    #[test]
    fn active_widget_wins_when_popup_keys_overlap() {
        let mut first = widget_config("first");
        first.popup_actions = vec![popup_action_config('d', &["first"])];
        let mut second = widget_config("second");
        second.popup_actions = vec![popup_action_config('d', &["second"])];
        let mut widgets = ClockWidgets::new(vec![first, second], default_themes());
        let area = Rect::new(0, 0, 80, 20);
        let mut buffer = Buffer::empty(area);
        widgets.render(area, area, &mut buffer, default_clock_theme());

        widgets.scroll_at(60, 5, 0);
        assert!(widgets.open_popup_action('d'));

        assert_eq!(
            widgets.popup.as_ref().map(|popup| popup.widget_index),
            Some(1)
        );
    }

    #[test]
    fn cycling_theme_renders_a_temporary_popup() {
        let mut widgets = ClockWidgets::new(Vec::new(), default_themes());
        let area = Rect::new(0, 0, 80, 24);
        let mut buffer = Buffer::empty(area);

        assert_eq!(widgets.cycle_theme().as_deref(), Some("evangelion"));
        widgets.render_theme_popup(area, &mut buffer, default_clock_theme());

        let popup = top_right_popup_area(area, "Tema: evangelion".len());
        let label = (popup.x + 1..popup.x + popup.width - 1)
            .map(|x| buffer[(x, popup.y + 1)].symbol())
            .collect::<String>();
        assert_eq!(label, "Tema: evangelion");
        assert_eq!(
            buffer[(popup.x, popup.y)].style().fg,
            default_clock_theme().widget_marker_style.fg
        );

        widgets.mark_theme_not_saved();
        let mut buffer = Buffer::empty(area);
        widgets.render_theme_popup(area, &mut buffer, default_clock_theme());
        let unsaved_label = "Tema: evangelion (não salvo)";
        let popup = top_right_popup_area(area, Line::from(unsaved_label).width());
        let label = (popup.x + 1..popup.x + popup.width - 1)
            .map(|x| buffer[(x, popup.y + 1)].symbol())
            .collect::<String>();
        assert_eq!(label, unsaved_label);

        widgets.theme_popup_started_at =
            Some(Instant::now().checked_sub(THEME_POPUP_DURATION).unwrap());
        widgets.render_theme_popup(area, &mut buffer, default_clock_theme());
        assert_eq!(widgets.theme_popup_started_at, None);
    }

    #[test]
    fn cycling_theme_refreshes_visible_widgets_and_ignores_single_theme() {
        let mut widgets = ClockWidgets::new(
            vec![widget_config("one"), widget_config("hidden")],
            default_themes(),
        );
        let area = Rect::new(0, 0, 40, 8);
        let mut buffer = Buffer::empty(area);
        widgets.render(area, area, &mut buffer, default_clock_theme());
        widgets.widgets[0].output = "old".to_string();
        widgets.widgets[0].next_run = Instant::now() + Duration::from_secs(60);
        widgets.widgets[1].visible = false;
        widgets.widgets[1].output = "old hidden".to_string();
        widgets.widgets[1].next_run = Instant::now() + Duration::from_secs(60);

        assert_eq!(widgets.cycle_theme().as_deref(), Some("evangelion"));

        assert_eq!(widgets.current_theme(), "evangelion");
        assert_eq!(widgets.widgets[0].output, "Loading...");
        assert!(widgets.widgets[0].next_run <= Instant::now());
        assert_eq!(widgets.widgets[1].output, "old hidden");
        assert!(widgets.widgets[1].next_run <= Instant::now());

        let mut single = ClockWidgets::new(vec![widget_config("one")], vec!["only".to_string()]);
        single.render(area, area, &mut buffer, default_clock_theme());
        single.widgets[0].output = "old".to_string();
        assert_eq!(single.cycle_theme(), None);
        assert_eq!(single.current_theme(), "only");
        assert_eq!(single.widgets[0].output, "old");
        assert_eq!(single.theme_popup_started_at, None);
    }

    fn bottom_widget_config(title: &str) -> ClockWidgetConfig {
        ClockWidgetConfig {
            position: WidgetPosition::Bottom,
            ..widget_config(title)
        }
    }

    fn numbered_lines(count: usize) -> String {
        (0..count)
            .map(|index| format!("line {index}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn widget_title_chrome_uses_clock_theme_styles() {
        let text = widget_text("Health", "ok", ClockTheme::named("nerv", Style::default()));

        assert_eq!(text.lines[0].spans[0].style.fg, Some(Color::Indexed(48)));
        assert_eq!(text.lines[0].spans[1].style.fg, Some(Color::Indexed(214)));
        assert_eq!(text.lines[1].spans[0].style.fg, Some(Color::Indexed(172)));
    }

    #[test]
    fn popup_actions_are_generic_commands_with_widget_defaults() {
        let mut config = widget_config("health");
        config.command = vec!["printf".to_string()];
        config.timeout_secs = 7;
        config.popup_actions = vec![popup_action_config('d', &["failure details"])];

        let widgets = ClockWidgets::new(vec![config], default_themes());
        let action = &widgets.widgets[0].popup_actions[0];

        assert_eq!(action.key, 'd');
        assert_eq!(action.command, vec!["printf", "failure details"]);
        assert_eq!(action.timeout, Duration::from_secs(7));
        assert_eq!(popup_title(&widgets.widgets[0], action), "health · details");
    }

    #[test]
    fn popup_action_can_replace_command_and_timeout() {
        let mut config = widget_config("health");
        config.popup_actions = vec![ClockWidgetPopupActionConfig {
            key: 'x',
            label: None,
            title: Some("Custom diagnostics".to_string()),
            command: vec!["printf".to_string(), "%s".to_string()],
            args: vec!["alternate".to_string()],
            timeout_secs: Some(3),
        }];

        let widgets = ClockWidgets::new(vec![config], default_themes());
        let action = &widgets.widgets[0].popup_actions[0];

        assert_eq!(action.command, vec!["printf", "%s", "alternate"]);
        assert_eq!(action.timeout, Duration::from_secs(3));
        assert_eq!(
            popup_title(&widgets.widgets[0], action),
            "Custom diagnostics"
        );
    }
}
