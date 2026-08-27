//! The modal overlays drawn on top of the clock: a widget's popup action and
//! the transient theme name.
//!
//! Both are placed against the terminal rectangle rather than against the
//! widget that opened them, so a popup from a narrow column is not itself
//! narrow.

use std::path::Path;
use std::time::Duration;

use ratatui::layout::Rect;

use super::layout::widget_text_height;
use super::{
    duration_or_default, scrolled_by, ClockWidget, ClockWidgetPopupActionConfig, DEFAULT_TIMEOUT,
    POPUP_MARGIN, POPUP_MAX_HEIGHT, POPUP_MAX_WIDTH, THEME_POPUP_HEIGHT, THEME_POPUP_MARGIN,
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
        .or_else(|| {
            widget.command.first().map(|command| {
                Path::new(command)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or(command)
                    .to_string()
            })
        })
        .unwrap_or_else(|| "widget".to_string());

    match &action.label {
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
