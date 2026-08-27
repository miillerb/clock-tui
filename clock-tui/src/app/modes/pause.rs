use std::time::Instant;

/// Trait for implementing pause/resume functionality
pub trait Pause {
    /// Returns true if the widget is currently paused
    fn is_paused(&self) -> bool;

    /// Pauses the widget
    fn pause(&mut self);

    /// Resumes the widget. The default restarts the clock only when it is
    /// actually stopped, so a resume on a running widget cannot silently
    /// discard the time already accumulated.
    fn resume(&mut self) {
        if self.started_at().is_none() {
            self.set_started_at(Some(Instant::now()));
        }
    }

    /// When the widget last started running, or `None` while paused.
    fn started_at(&self) -> Option<Instant>;

    fn set_started_at(&mut self, started_at: Option<Instant>);

    /// Toggles the pause state
    fn toggle_paused(&mut self) {
        if self.is_paused() {
            self.resume();
        } else {
            self.pause();
        }
    }
}
