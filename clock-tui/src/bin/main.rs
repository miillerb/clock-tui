use std::error::Error;
use std::io::{self, Write};
use std::time::Duration;

use clap::Parser;
use clock_tui::app::App;
use clock_tui::app::Mode;
use crossterm::cursor::Show;
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, MouseEvent, MouseEventKind,
};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode};
use crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen};
use crossterm::ExecutableCommand;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

struct TerminalSession;

impl TerminalSession {
    fn enter() -> Result<Self, Box<dyn Error>> {
        enable_raw_mode()?;
        if let Err(error) = io::stdout().execute(EnterAlternateScreen) {
            let _ = disable_raw_mode();
            return Err(Box::new(error));
        }
        if let Err(error) = io::stdout().execute(EnableMouseCapture) {
            let _ = io::stdout().execute(LeaveAlternateScreen);
            let _ = disable_raw_mode();
            return Err(Box::new(error));
        }
        Ok(Self)
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = io::stdout().execute(Show);
        let _ = io::stdout().execute(DisableMouseCapture);
        let _ = disable_raw_mode();
        let _ = io::stdout().execute(LeaveAlternateScreen);
    }
}

/// Whether the draw loop should keep running after handling one event.
enum Flow {
    Continue,
    Quit,
}

/// Answers `--list-themes` before the alternate screen is entered, so the
/// output survives on the user's scrollback like any other CLI query.
fn print_theme_names() {
    let (names, errors) = clock_tui::app::list_theme_names();
    for error in &errors {
        eprintln!("tclock: {error}");
    }
    for name in names {
        println!("{name}");
    }
}

/// Key routing. `q` is reserved and checked first; then popup input, which is
/// modal; then a widget's own binding, which may shadow a mode switch; and
/// only then the built-in keys.
fn on_key(app: &mut App, key: KeyCode) -> Flow {
    if app.has_help_open() {
        app.on_help_key(key);
        return Flow::Continue;
    }
    if key == KeyCode::Char('q') {
        return Flow::Quit;
    }
    if app.has_widget_popup_open() {
        app.on_widget_popup_key(key);
        return Flow::Continue;
    }
    if app.open_widget_popup_action(key) {
        return Flow::Continue;
    }
    if key == KeyCode::Char('?') {
        app.toggle_help();
        return Flow::Continue;
    }

    match key {
        KeyCode::Char('c') => app.set_mode(Mode::Clock {
            timezone: None,
            no_date: false,
            no_seconds: false,
            millis: false,
        }),
        KeyCode::Char('w') => app.set_mode(Mode::Stopwatch),
        KeyCode::Char('t') => app.set_mode(Mode::Timer {
            durations: vec![],
            titles: vec![],
            repeat: false,
            no_millis: false,
            paused: false,
            auto_quit: false,
            execute: vec![],
        }),
        KeyCode::Char(' ' | 'T' | 'g' | 'z') | KeyCode::Home | KeyCode::End => app.on_key(key),
        _ => {}
    }
    Flow::Continue
}

fn on_mouse(app: &mut App, mouse: MouseEvent) {
    if app.has_help_open() {
        match mouse.kind {
            MouseEventKind::ScrollDown => app.on_help_scroll(1),
            MouseEventKind::ScrollUp => app.on_help_scroll(-1),
            _ => {}
        }
        return;
    }
    match mouse.kind {
        MouseEventKind::ScrollDown => app.on_mouse_scroll(mouse.column, mouse.row, 1),
        MouseEventKind::ScrollUp => app.on_mouse_scroll(mouse.column, mouse.row, -1),
        _ => {}
    }
}

fn draw_loop(
    app: &mut App,
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
) -> io::Result<()> {
    while !app.is_ended() {
        app.tick();
        terminal.draw(|f| app.ui(f))?;

        if !event::poll(Duration::from_millis(250))? {
            continue;
        }

        let flow = match event::read()? {
            Event::Key(key) => on_key(app, key.code),
            Event::Mouse(mouse) => {
                on_mouse(app, mouse);
                Flow::Continue
            }
            _ => Flow::Continue,
        };
        if let Flow::Quit = flow {
            return Ok(());
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    // Parsed first so `--help` isn't printed to the alternate screen.
    let mut app = App::parse();

    if app.list_themes {
        print_theme_names();
        return Ok(());
    }

    // The guard restores raw mode / alternate screen on early errors.
    let terminal_session = TerminalSession::enter()?;
    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal = Terminal::new(backend)?;

    app.init_app();
    draw_loop(&mut app, &mut terminal)?;

    // Restore the terminal before printing exit messages: on_exit writes to
    // the real screen, which the alternate screen would otherwise swallow.
    terminal.show_cursor()?;
    drop(terminal);
    drop(terminal_session);

    app.on_exit();
    io::stdout().flush()?;

    Ok(())
}
