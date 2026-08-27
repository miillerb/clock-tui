//! The modal overlays drawn on top of the clock: a widget's popup action and
//! the transient theme name.
//!
//! Both are placed against the terminal rectangle rather than against the
//! widget that opened them, so a popup from a narrow column is not itself
//! narrow.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::text::{Line, Text};
use ratatui::widgets::{Block, Clear, Paragraph, Widget, Wrap};

use super::ansi::ansi_lines;
use super::command::run_command;
use super::layout::widget_text_height;
use super::theme::ClockTheme;
use super::ClockWidgets;
use super::{
    duration_or_default, scrolled_by, ClockWidget, ClockWidgetPopupActionConfig, DEFAULT_TIMEOUT,
    POPUP_MARGIN, POPUP_MAX_HEIGHT, POPUP_MAX_WIDTH, THEME_POPUP_DURATION, THEME_POPUP_HEIGHT,
    THEME_POPUP_MARGIN,
};

#[derive(Clone)]
pub(super) struct WidgetPopupAction {
    pub(super) key: char,
    pub(super) label: Option<String>,
    pub(super) title: Option<String>,
    pub(super) command: Vec<String>,
    pub(super) timeout: Duration,
}

pub(super) struct WidgetPopup {
    pub(super) widget_index: usize,
    pub(super) action_index: usize,
    pub(super) title: String,
    pub(super) output: String,
    pub(super) scroll: u16,
}

pub(super) struct PopupMessage {
    pub(super) widget_index: usize,
    pub(super) action_index: usize,
    pub(super) output: String,
}

impl WidgetPopup {
    pub(super) fn scroll_by(&mut self, delta: i16) {
        self.scroll = scrolled_by(self.scroll, delta);
    }

    pub(super) fn clamp_scroll(&mut self, area: Rect) {
        self.scroll = self.scroll.min(self.max_scroll(area));
    }

    pub(super) fn max_scroll(&self, area: Rect) -> u16 {
        widget_text_height("", &self.output, area.width).saturating_sub(area.height)
    }
}

pub(super) fn popup_action(
    config: ClockWidgetPopupActionConfig,
    widget_command: &[String],
    widget_timeout: Duration,
) -> WidgetPopupAction {
    let mut command = if config.command.is_empty() {
        widget_command.to_vec()
    } else {
        config.command
    };
    command.extend(config.args);

    WidgetPopupAction {
        key: config.key,
        label: normalize_optional_text(config.label),
        title: normalize_optional_text(config.title),
        command,
        timeout: config
            .timeout_secs
            .map(|secs| duration_or_default(secs, DEFAULT_TIMEOUT))
            .unwrap_or(widget_timeout),
    }
}

/// The basename of the command, used as a widget's title when it has none.
/// A widget frame labelled with a full path is unreadable in a narrow column,
/// and the basename is what the user recognises anyway.
fn command_basename(command: &str) -> String {
    Path::new(command)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(command)
        .to_string()
}

pub(super) fn popup_title(widget: &ClockWidget, action: &WidgetPopupAction) -> String {
    if let Some(title) = &action.title {
        return title.clone();
    }

    let base = widget
        .title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(str::to_string)
        .or_else(|| widget.command.first().map(|c| command_basename(c)))
        .unwrap_or_else(|| "widget".to_string());

    match action.label.as_deref() {
        Some(label) => format!("{base} · {label}"),
        None => base,
    }
}

fn normalize_optional_text(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub(super) fn centered_popup_area(area: Rect) -> Rect {
    let horizontal_margin = POPUP_MARGIN.saturating_mul(2);
    let vertical_margin = POPUP_MARGIN.saturating_mul(2);
    let width = area
        .width
        .saturating_sub(horizontal_margin)
        .min(POPUP_MAX_WIDTH);
    let height = area
        .height
        .saturating_sub(vertical_margin)
        .min(POPUP_MAX_HEIGHT);

    Rect {
        x: area.x.saturating_add(area.width.saturating_sub(width) / 2),
        y: area
            .y
            .saturating_add(area.height.saturating_sub(height) / 2),
        width,
        height,
    }
}

pub(super) fn top_right_popup_area(area: Rect, content_width: usize) -> Rect {
    let margin = THEME_POPUP_MARGIN.saturating_mul(2);
    let available_width = area.width.saturating_sub(margin);
    let available_height = area.height.saturating_sub(margin);
    if available_width < 3 || available_height < THEME_POPUP_HEIGHT {
        return Rect::default();
    }

    let content_width = u16::try_from(content_width).unwrap_or(u16::MAX);
    let width = content_width.saturating_add(2).min(available_width).max(3);

    Rect {
        x: area
            .x
            .saturating_add(area.width)
            .saturating_sub(THEME_POPUP_MARGIN)
            .saturating_sub(width),
        y: area.y.saturating_add(THEME_POPUP_MARGIN),
        width,
        height: THEME_POPUP_HEIGHT,
    }
}

impl ClockWidgets {
    /// Accepts a popup result only for the popup still open, so a result from
    /// one closed in the meantime cannot appear over its replacement.
    pub(super) fn collect_popup_result(&mut self) {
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

    pub(super) fn popup_action_target(&self, key: char) -> Option<(usize, usize)> {
        let active = self
            .active_widget
            .filter(|&index| self.widgets.get(index).is_some_and(|widget| widget.visible))
            .and_then(|index| self.action_index(index, key).map(|action| (index, action)));
        if active.is_some() {
            return active;
        }

        // The active widget wins, so a key bound by two widgets goes to the one
        // the pointer last touched. Falling back by index keeps the binding
        // usable before the mouse has been anywhere.
        (0..self.widgets.len())
            .filter(|&index| self.widgets[index].visible)
            .find_map(|index| self.action_index(index, key).map(|action| (index, action)))
    }

    fn action_index(&self, widget: usize, key: char) -> Option<usize> {
        self.widgets[widget]
            .popup_actions
            .iter()
            .position(|action| action.key == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popup_area_is_centered_and_bounded() {
        assert_eq!(
            centered_popup_area(Rect::new(10, 5, 200, 60)),
            Rect::new(55, 20, POPUP_MAX_WIDTH, POPUP_MAX_HEIGHT)
        );
        assert_eq!(
            centered_popup_area(Rect::new(0, 0, 80, 24)),
            Rect::new(2, 2, 76, 20)
        );
    }

    #[test]
    fn theme_popup_area_uses_the_top_right_corner() {
        assert_eq!(
            top_right_popup_area(Rect::new(10, 5, 80, 24), "Tema: evangelion".len()),
            Rect::new(71, 6, 18, 3)
        );
        assert_eq!(
            top_right_popup_area(Rect::new(0, 0, 3, 3), "Tema: default".len()),
            Rect::default()
        );
    }
}
