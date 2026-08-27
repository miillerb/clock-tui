//! Running a widget's command as a child process.
//!
//! The widget frame must keep drawing while a command runs, so every command
//! runs on a worker thread and reports back through a channel. Timeout,
//! cancellation and output capping all live here because they are the same
//! concern: a misbehaving command cannot be allowed to hang or flood the UI.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::ansi::format_output;
use super::{
    MAX_WIDGET_OUTPUT_BYTES, PROCESS_GROUP_KILL_GRACE, WIDGET_THEME_ENV, WIDGET_WIDTH_ENV,
    WORKER_POLL_INTERVAL,
};

/// The readers draining a child's pipes, joined together so a caller cannot
/// wait for one and forget the other — which would deadlock a child that
/// fills the pipe it is still writing to.
struct ChildOutput {
    stdout: Option<JoinHandle<Vec<u8>>>,
    stderr: Option<JoinHandle<Vec<u8>>>,
}

impl ChildOutput {
    /// Reads both pipes on their own threads. A child that writes more than
    /// the pipe buffer blocks until someone reads, so this cannot wait for the
    /// process first.
    fn drain(child: &mut Child) -> Self {
        Self {
            stdout: child
                .stdout
                .take()
                .map(|mut stdout| thread::spawn(move || read_to_end(&mut stdout))),
            stderr: child
                .stderr
                .take()
                .map(|mut stderr| thread::spawn(move || read_to_end(&mut stderr))),
        }
    }

    fn join(self) -> (Vec<u8>, Vec<u8>) {
        (join_output(self.stdout), join_output(self.stderr))
    }
}

fn spawn_child(
    command: &[String],
    theme: String,
    viewport_width: Option<u16>,
) -> std::io::Result<Child> {
    let mut child_command = Command::new(&command[0]);
    child_command
        .args(&command[1..])
        .env(WIDGET_THEME_ENV, theme)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(width) = viewport_width {
        child_command.env(WIDGET_WIDTH_ENV, width.to_string());
    }

    // Its own process group, so a timeout can signal the whole tree rather
    // than only the shell a widget script usually starts with.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        child_command.process_group(0);
    }

    child_command.spawn()
}

/// Kills the child, waits for it, and discards whatever it had written. Used
/// on the paths where the output is not going to be shown anyway.
fn abandon(child: &mut Child, output: ChildOutput) {
    terminate_child(child);
    let _ = child.wait();
    let _ = output.join();
}

pub(super) fn run_command(
    command: Vec<String>,
    timeout: Duration,
    cancel: Arc<AtomicBool>,
    theme: String,
    viewport_width: Option<u16>,
) -> String {
    if command.is_empty() {
        return "[error] missing command".to_string();
    }

    let mut child = match spawn_child(&command, theme, viewport_width) {
        Ok(child) => child,
        Err(error) => return format!("[error] failed to start {}: {error}", command[0]),
    };
    let output = ChildOutput::drain(&mut child);

    let started_at = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            abandon(&mut child, output);
            return "[cancelled]".to_string();
        }

        match child.try_wait() {
            Ok(Some(status)) => {
                let (stdout, stderr) = output.join();
                return format_output(status.success(), stdout, stderr);
            }
            Ok(None) if started_at.elapsed() >= timeout => {
                abandon(&mut child, output);
                return format!("[timeout] command exceeded {}s", timeout.as_secs());
            }
            Ok(None) => thread::sleep(WORKER_POLL_INTERVAL),
            Err(error) => {
                let _ = child.kill();
                return format!("[error] failed to wait for {}: {error}", command[0]);
            }
        }
    }
}

fn read_to_end(reader: &mut impl Read) -> Vec<u8> {
    let mut output = Vec::new();
    let mut buffer = [0; 8 * 1024];

    loop {
        let bytes_read = match reader.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(bytes_read) => bytes_read,
        };

        let remaining = MAX_WIDGET_OUTPUT_BYTES.saturating_sub(output.len());
        if remaining > 0 {
            output.extend_from_slice(&buffer[..bytes_read.min(remaining)]);
        }
    }

    output
}

fn join_output(handle: Option<JoinHandle<Vec<u8>>>) -> Vec<u8> {
    handle
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default()
}

fn terminate_child(child: &mut Child) {
    #[cfg(unix)]
    {
        terminate_process_group(child.id());
        if matches!(child.try_wait(), Ok(None)) {
            let _ = child.kill();
        }
    }

    #[cfg(not(unix))]
    {
        let _ = child.kill();
    }
}

#[cfg(unix)]
fn terminate_process_group(pid: u32) {
    let process_group = format!("-{}", pid);
    if silent_kill("-TERM", &process_group) {
        thread::sleep(PROCESS_GROUP_KILL_GRACE);
        let _ = silent_kill("-KILL", &process_group);
    }
}

#[cfg(unix)]
fn silent_kill(signal: &str, process_group: &str) -> bool {
    Command::new("kill")
        .arg(signal)
        // procps `kill` treats a negative PID as another option without this
        // separator, which can signal the caller's process group instead.
        .arg("--")
        .arg(process_group)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn terminate_process_group(_pid: u32) {}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::app::modes::clock_widget::DEFAULT_TIMEOUT;

    #[test]
    fn widget_output_reader_caps_large_outputs() {
        let input = vec![b'a'; MAX_WIDGET_OUTPUT_BYTES + 1024];
        let mut reader = Cursor::new(input);

        let output = read_to_end(&mut reader);

        assert_eq!(output.len(), MAX_WIDGET_OUTPUT_BYTES);
    }

    #[test]
    fn command_receives_current_widget_environment() {
        let output = run_command(
            vec![
                "sh".to_string(),
                "-c".to_string(),
                "printf '%s:%s' \"$TCLOCK_WIDGET_THEME\" \"$TCLOCK_WIDGET_WIDTH\"".to_string(),
            ],
            DEFAULT_TIMEOUT,
            Arc::new(AtomicBool::new(false)),
            "nerv".to_string(),
            Some(30),
        );

        assert_eq!(output, "nerv:30");
    }

    #[cfg(unix)]
    #[test]
    fn process_group_signal_treats_negative_pid_as_an_operand() {
        // This group is outside practical OS PID ranges. On procps `kill`,
        // omitting `--` here signals the surrounding test process group.
        assert!(!silent_kill("-TERM", "-2147483647"));
    }
}
