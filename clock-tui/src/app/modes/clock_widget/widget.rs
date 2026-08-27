//! One widget: its configuration, its last output and how it draws itself.
//!
//! A widget owns no scheduling of its own —  decides when it
//! runs. What lives here is the state that survives between runs, and the
//! frame that state is drawn into.

use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::{Paragraph, Widget, Wrap};

use crate::config::WidgetPosition;

use super::ansi::widget_text;
use super::layout::widget_text_height;
use super::popup::{popup_action, WidgetPopupAction};
use super::theme::normalize_group;
use super::theme::ClockTheme;
use super::{duration_or_default, scrolled_by, DEFAULT_REFRESH, DEFAULT_TIMEOUT};
use crate::config::ClockWidgetConfig;

pub(super) struct ClockWidget {
    pub(super) title: Option<String>,
    pub(super) command: Vec<String>,
    pub(super) popup_actions: Vec<WidgetPopupAction>,
    pub(super) refresh: Duration,
    pub(super) timeout: Duration,
    pub(super) position: WidgetPosition,
    pub(super) group: Option<String>,
    pub(super) output: String,
    pub(super) running: bool,
    pub(super) visible: bool,
    pub(super) scroll: u16,
    pub(super) next_run: Instant,
    pub(super) rerun_requested: bool,
    pub(super) viewport_width: u16,
    pub(super) handle: Option<JoinHandle<()>>,
}

pub(super) struct WidgetMessage {
    pub(super) index: usize,
    pub(super) output: String,
}

impl ClockWidget {
    /// A widget in its starting state: not running, not yet visible, and due
    /// immediately, so the first frame after startup already dispatches it.
    pub(super) fn from_config(config: ClockWidgetConfig, now: Instant) -> Self {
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
    pub(super) fn set_viewport_width(&mut self, width: u16) {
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

    pub(super) fn render(&mut self, area: Rect, buf: &mut Buffer, theme: ClockTheme) {
        self.clamp_scroll(area);
        let title = self.title();
        let paragraph = Paragraph::new(widget_text(&title, &self.output, theme))
            .style(theme.widget_style)
            .scroll((self.scroll, 0))
            .wrap(Wrap { trim: false });

        paragraph.render(area, buf);
    }

    pub(super) fn scroll_by(&mut self, delta: i16) {
        self.scroll = scrolled_by(self.scroll, delta);
    }

    pub(super) fn clamp_scroll(&mut self, area: Rect) {
        self.scroll = self.scroll.min(self.max_scroll(area));
    }

    pub(super) fn clamp_scroll_to_output(&mut self) {
        let line_count = widget_text_height(&self.title(), &self.output, 1);
        self.scroll = self.scroll.min(line_count.saturating_sub(1));
    }

    pub(super) fn max_scroll(&self, area: Rect) -> u16 {
        widget_text_height(&self.title(), &self.output, area.width).saturating_sub(area.height)
    }

    pub(super) fn title(&self) -> String {
        self.title
            .clone()
            .or_else(|| self.command.first().cloned())
            .unwrap_or_else(|| "widget".to_string())
    }
}
