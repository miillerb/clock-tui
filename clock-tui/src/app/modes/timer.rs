use std::{cell::RefCell, cmp::min, process::Command, time::Instant};

use crate::app::modes::pause::Pause;
use crate::clock_text::font::bricks::BricksFont;
use crate::clock_text::ClockText;
use chrono::Duration;
use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Style},
    widgets::Widget,
};

use super::{
    elapsed_since, format_duration, render_centered, should_flash, DurationFormat, PAUSED_FOOTER,
};

const DEFAULT_TIMER_MINUTES: i64 = 5;

pub struct Timer {
    pub size: u16,
    pub style: Style,
    pub repeat: bool,
    pub durations: Vec<Duration>,
    pub titles: Vec<String>,
    pub execute: Vec<String>,
    auto_quit: bool,
    format: DurationFormat,
    passed: Duration,
    started_at: Option<Instant>,
    execute_result: RefCell<Option<String>>,
    flash_state: RefCell<bool>,
}

impl Timer {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        size: u16,
        style: Style,
        durations: Vec<Duration>,
        titles: Vec<String>,
        repeat: bool,
        format: DurationFormat,
        paused: bool,
        auto_quit: bool,
        execute: Vec<String>,
    ) -> Self {
        Self {
            size,
            style,
            durations: normalize_durations(durations),
            titles,
            repeat,
            execute,
            auto_quit,
            format,
            passed: Duration::zero(),
            started_at: (!paused).then(Instant::now),
            execute_result: RefCell::new(None),
            flash_state: RefCell::new(false),
        }
    }

    pub(crate) fn default_durations() -> Vec<Duration> {
        vec![Duration::minutes(DEFAULT_TIMER_MINUTES)]
    }

    pub(crate) fn remaining_time(&self) -> (Duration, usize) {
        if self.durations.is_empty() {
            return (Duration::zero(), 0);
        }

        let total_passed = if let Some(started_at) = self.started_at {
            self.passed + elapsed_since(started_at)
        } else {
            self.passed
        };

        let mut idx = 0;
        let mut next_checkpoint = self.durations[0];
        while next_checkpoint < total_passed {
            if idx >= self.durations.len() - 1 && !self.repeat {
                break;
            }
            idx = (idx + 1) % self.durations.len();
            next_checkpoint += self.durations[idx];
        }

        (next_checkpoint - total_passed, idx)
    }

    pub(crate) fn is_finished(&self) -> bool {
        self.auto_quit && self.execute_result.borrow().is_some()
    }
}

fn normalize_durations(durations: Vec<Duration>) -> Vec<Duration> {
    if durations.is_empty() {
        Timer::default_durations()
    } else {
        durations
    }
}

fn execute(execute: &[String]) -> String {
    let mut cmd = Command::new("sh");
    cmd.arg("-c");
    let cmd_str = execute.join(" ");
    cmd.arg(cmd_str);
    let output = cmd.output();
    match output {
        Ok(output) => {
            if !output.status.success() {
                format!("[ERROR] {}", String::from_utf8_lossy(&output.stderr))
            } else {
                format!("[SUCCEED] {}", String::from_utf8_lossy(&output.stdout))
            }
        }
        Err(e) => {
            format!("[FAILED] {}", e)
        }
    }
}

impl Timer {
    /// The title of the duration currently counting down, or none when no
    /// titles were configured. The last title covers every extra duration.
    fn header_for(&self, idx: usize) -> Option<String> {
        (!self.titles.is_empty()).then(|| self.titles[min(idx, self.titles.len() - 1)].clone())
    }

    /// The pause marker outranks the execute result: while paused, what the
    /// user needs to see is that the timer is not running.
    fn footer(&self) -> Option<String> {
        if self.is_paused() {
            Some(PAUSED_FOOTER.to_string())
        } else {
            self.execute_result.borrow().clone()
        }
    }

    fn draw_time(&self, area: Rect, buf: &mut Buffer, time: Duration, idx: usize, style: Style) {
        let font = BricksFont::new(self.size);
        let text = ClockText::new(format_duration(time, self.format), &font, style);
        render_centered(
            area,
            buf,
            &text,
            self.header_for(idx),
            self.footer(),
            Style::default(),
        );
    }

    /// Runs the configured `--execute` command once, the first time the timer
    /// goes negative. The empty string marks "already ran" for a timer without
    /// a command, so the check stays a single `is_none`.
    fn run_execute_once(&self) {
        if self.execute_result.borrow().is_some() {
            return;
        }
        let result = if self.execute.is_empty() {
            String::new()
        } else {
            execute(&self.execute)
        };
        *self.execute_result.borrow_mut() = Some(result);
    }

    fn fill(area: Rect, buf: &mut Buffer, style: Style) {
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                buf[(x, y)].set_style(style);
            }
        }
    }

    /// Past zero the screen flashes, and the elapsed time is drawn in black on
    /// the lit background so it stays readable through the bright phase.
    fn render_expired(&self, area: Rect, buf: &mut Buffer, remaining: Duration, idx: usize) {
        self.run_execute_once();

        let lit = should_flash(remaining);
        *self.flash_state.borrow_mut() = lit;
        let background = if lit { Color::Green } else { Color::Black };
        Self::fill(area, buf, Style::default().bg(background));

        if lit {
            self.draw_time(area, buf, -remaining, idx, self.style.fg(Color::Black));
        }
    }
}

impl Widget for &Timer {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let (remaining_time, idx) = self.remaining_time();

        if remaining_time < Duration::zero() {
            self.render_expired(area, buf, remaining_time, idx);
        } else {
            self.draw_time(area, buf, remaining_time, idx, self.style);
        }
    }
}

impl Pause for Timer {
    fn is_paused(&self) -> bool {
        self.started_at.is_none()
    }

    fn pause(&mut self) {
        if let Some(started_at) = self.started_at {
            self.passed += elapsed_since(started_at);
            self.started_at = None;
        }
    }

    fn started_at(&self) -> Option<Instant> {
        self.started_at
    }

    fn set_started_at(&mut self, started_at: Option<Instant>) {
        self.started_at = started_at;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_duration_list_falls_back_to_default_timer() {
        let timer = Timer::new(
            1,
            Style::default(),
            Vec::new(),
            Vec::new(),
            false,
            DurationFormat::HourMinSec,
            true,
            false,
            Vec::new(),
        );

        assert_eq!(timer.durations, Timer::default_durations());
        assert_eq!(
            timer.remaining_time(),
            (Duration::minutes(DEFAULT_TIMER_MINUTES), 0)
        );
    }

    /// A paused timer's footer is live state — the digits stopped moving — and
    /// the title is configuration. Making room for the title must never cost
    /// the footer, which is what the header-first placement would do if it
    /// were allowed to spend the two rows the footer needs.
    #[test]
    fn making_room_for_the_title_never_costs_the_paused_footer() {
        fn shape(height: u16) -> Vec<&'static str> {
            let timer = Timer::new(
                1,
                Style::default(),
                vec![Duration::minutes(5)],
                vec!["Foco".to_string()],
                false,
                DurationFormat::HourMinSec,
                true,
                false,
                Vec::new(),
            );
            let area = Rect::new(0, 0, 60, height);
            let mut buffer = Buffer::empty(area);
            (&timer).render(area, &mut buffer);
            (0..height)
                .map(|y| {
                    let row: String = (0..area.width).map(|x| buffer[(x, y)].symbol()).collect();
                    if row.contains('\u{2588}') {
                        "digitos"
                    } else if row.trim().is_empty() {
                        "branco"
                    } else {
                        "rotulo"
                    }
                })
                .collect()
        }

        // Eight rows cannot hold both: the title needs its line plus the gap
        // under it, and the footer needs a gap plus its own line, which is one
        // row more than there is. The footer wins — the digits being frozen is
        // the thing the user cannot work out from the screen.
        assert_eq!(
            shape(8),
            vec![
                "branco", "digitos", "digitos", "digitos", "digitos", "digitos", "branco",
                "rotulo",
            ]
        );

        // Nine rows fit both, each with its own single blank row.
        assert_eq!(
            shape(9),
            vec![
                "rotulo", "branco", "digitos", "digitos", "digitos", "digitos", "digitos",
                "branco", "rotulo",
            ]
        );

        // A comfortable area is unchanged: margin, title, gap, digits, gap,
        // footer — exactly where they were before any of this.
        assert_eq!(
            shape(11)[..3],
            ["branco", "rotulo", "branco"],
            "altura confortavel nao deveria ter mudado"
        );
    }

    /// The stopwatch passes no header at all, so the placement ladder never
    /// runs for it. Pinned because the ladder lives in shared code: a future
    /// change that made it unconditional would move the stopwatch too.
    #[test]
    fn stopwatch_layout_is_untouched_by_the_header_ladder() {
        use super::super::stopwatch::Stopwatch;

        let stopwatch = Stopwatch::new(1, Style::default());
        let area = Rect::new(0, 0, 60, 9);
        let mut buffer = Buffer::empty(area);
        (&stopwatch).render(area, &mut buffer);

        let digit_rows: Vec<u16> = (0..area.height)
            .filter(|&y| (0..area.width).any(|x| buffer[(x, y)].symbol() == "\u{2588}"))
            .collect();
        // (9 - 5) / 2 == 2: still centered, not pushed down.
        assert_eq!(digit_rows.first(), Some(&2));
    }
}
