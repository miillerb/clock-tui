use std::path::{Path, PathBuf};

use chrono_tz::Tz;
use serde::{Deserialize, Deserializer, Serialize};

pub(crate) const DEFAULT_WIDGET_REFRESH_SECS: u64 = 15 * 60;
pub(crate) const DEFAULT_WIDGET_TIMEOUT_SECS: u64 = 30;
pub(crate) const DEFAULT_WIDGET_THEMES: [&str; 3] = ["default", "evangelion", "nerv"];

fn deserialize_timezone<'de, D>(deserializer: D) -> Result<Option<Tz>, D::Error>
where
    D: Deserializer<'de>,
{
    let s: Option<String> = Option::deserialize(deserializer)?;
    match s {
        Some(s) => s.parse().map(Some).map_err(serde::de::Error::custom),
        None => Ok(None),
    }
}

fn deserialize_widget_command<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum CommandValue {
        Program(String),
        Args(Vec<String>),
    }

    match CommandValue::deserialize(deserializer)? {
        CommandValue::Program(program) => Ok(vec![program]),
        CommandValue::Args(args) => Ok(args),
    }
}

#[derive(Debug, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub default: DefaultConfig,
    #[serde(default)]
    pub clock: ClockConfig,
    #[serde(default)]
    pub timer: TimerConfig,
    #[serde(default)]
    pub stopwatch: StopwatchConfig,
    #[serde(default)]
    pub countdown: CountdownConfig,
}

#[derive(Debug, Deserialize)]
pub struct DefaultConfig {
    #[serde(default = "default_mode")]
    pub mode: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_size")]
    pub size: u16,
}

#[derive(Debug, Deserialize)]
pub struct ClockConfig {
    #[serde(default = "default_true")]
    pub show_date: bool,
    #[serde(default = "default_true")]
    pub show_seconds: bool,
    #[serde(default = "default_false")]
    pub show_millis: bool,
    #[serde(default, deserialize_with = "deserialize_timezone")]
    pub timezone: Option<Tz>,
    #[serde(default)]
    pub widgets: Vec<ClockWidgetConfig>,
    #[serde(default = "default_widget_themes")]
    pub widget_themes: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WidgetPosition {
    /// Placed in the horizontal widget row below the clock (the default).
    #[default]
    Auto,
    /// Placed in a full-width band at the bottom, beneath the widget row,
    /// sized to fit the widget's output.
    Bottom,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClockWidgetConfig {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_widget_command")]
    pub command: Vec<String>,
    #[serde(default)]
    pub popup_actions: Vec<ClockWidgetPopupActionConfig>,
    #[serde(default = "default_widget_refresh_secs")]
    pub refresh_secs: u64,
    #[serde(default = "default_widget_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default)]
    pub position: WidgetPosition,
    /// Optional group name. Widgets sharing a group are shown together, and
    /// only one group is on screen at a time (cycled with `g`). Widgets with no
    /// group are always shown. Group order follows first appearance in config,
    /// so the first grouped widget's group is the one shown at startup.
    #[serde(default)]
    pub group: Option<String>,
}

/// A global key binding contributed by a clock widget.
///
/// Triggering the key while the widget is visible runs `command`, or reruns
/// the widget's command when omitted, appends `args`, and shows the result in a
/// modal popup. This keeps popup behavior generic: widget commands decide what
/// their action means, while the clock framework only handles execution and UI.
#[derive(Debug, Clone, Deserialize)]
pub struct ClockWidgetPopupActionConfig {
    pub key: char,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_widget_command")]
    pub command: Vec<String>,
    #[serde(default)]
    pub args: Vec<String>,
    /// Optional action-specific timeout. Omit it to inherit the widget timeout.
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct TimerConfig {
    #[serde(default = "default_timer_durations")]
    pub durations: Vec<String>,
    #[serde(default)]
    pub titles: Vec<String>,
    #[serde(default)]
    pub repeat: bool,
    #[serde(default = "default_true")]
    pub show_millis: bool,
    #[serde(default)]
    pub start_paused: bool,
    #[serde(default)]
    pub auto_quit: bool,
    #[serde(default)]
    pub execute: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct StopwatchConfig {}

#[derive(Debug, Default, Deserialize)]
pub struct CountdownConfig {
    #[serde(default)]
    pub time: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub show_millis: bool,
    #[serde(default)]
    pub continue_on_zero: bool,
    #[serde(default)]
    pub reverse: bool,
}

impl Default for DefaultConfig {
    fn default() -> Self {
        Self {
            mode: default_mode(),
            color: default_color(),
            size: default_size(),
        }
    }
}

impl Default for ClockConfig {
    fn default() -> Self {
        Self {
            show_date: default_true(),
            show_seconds: default_true(),
            show_millis: default_false(),
            timezone: None,
            widgets: Vec::new(),
            widget_themes: default_widget_themes(),
        }
    }
}

impl Default for TimerConfig {
    fn default() -> Self {
        Self {
            durations: default_timer_durations(),
            titles: Vec::new(),
            repeat: false,
            show_millis: default_true(),
            start_paused: false,
            auto_quit: false,
            execute: Vec::new(),
        }
    }
}

fn default_mode() -> String {
    "clock".to_string()
}

fn default_color() -> String {
    "green".to_string()
}

fn default_size() -> u16 {
    1
}

fn default_true() -> bool {
    true
}

fn default_false() -> bool {
    false
}

fn default_timer_durations() -> Vec<String> {
    vec!["25m".to_string(), "5m".to_string()]
}

fn default_widget_refresh_secs() -> u64 {
    DEFAULT_WIDGET_REFRESH_SECS
}

fn default_widget_timeout_secs() -> u64 {
    DEFAULT_WIDGET_TIMEOUT_SECS
}

fn default_widget_themes() -> Vec<String> {
    DEFAULT_WIDGET_THEMES
        .iter()
        .map(|theme| (*theme).to_string())
        .collect()
}

const CONFIG_FILE_NAME: &str = "config.toml";
const THEME_FILE_NAME: &str = "theme.toml";
const STATE_FILE_NAME: &str = "state.toml";

#[derive(Debug, Deserialize, Serialize)]
struct RuntimeState {
    selected_theme: String,
}

/// Candidate locations for one of tclock's files, highest priority first.
/// Shared by config.toml and theme.toml so a user who moved one never has to
/// discover that the other looks somewhere else.
fn tclock_paths_from_dirs(
    xdg_config_home: Option<PathBuf>,
    home_dir: Option<PathBuf>,
    native_config_dir: Option<PathBuf>,
    file_name: &str,
) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(xdg) = xdg_config_home.filter(|path| path.is_absolute()) {
        dirs.push(xdg);
    }
    if let Some(home) = home_dir {
        dirs.push(home.join(".config"));
    }
    if let Some(native) = native_config_dir {
        dirs.push(native);
    }

    let mut paths = Vec::new();
    for dir in dirs {
        let path = dir.join("tclock").join(file_name);
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
}

/// A theme registered in `theme.toml`, outside the binary's built-in set.
///
/// Every field is a color string accepted by the same parser as `--color`:
/// a name, `#RRGGBB`, or a 256-palette index (`colour171`, `color171`, `171`).
/// Omitted fields inherit the base style, so a theme can restyle only the
/// clock and leave widget chrome alone.
#[derive(Deserialize, Debug, Clone, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ThemeSpec {
    #[serde(default)]
    pub clock: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub widget: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub marker: Option<String>,
    /// Built-in themes render title and marker bold; registered themes match
    /// that by default so they sit in the same visual language.
    #[serde(default = "default_true")]
    pub bold_title: bool,
    #[serde(default = "default_true")]
    pub bold_marker: bool,
    /// Bold clock digits. Off by default: the built-in `default` theme leaves
    /// them at the base weight, and that is the shape a new theme starts from.
    #[serde(default)]
    pub bold_clock: bool,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct ThemeFile {
    #[serde(default)]
    pub themes: std::collections::HashMap<String, ThemeSpec>,
}

impl ThemeFile {
    fn theme_paths_from_dirs(
        xdg_config_home: Option<PathBuf>,
        home_dir: Option<PathBuf>,
        native_config_dir: Option<PathBuf>,
    ) -> Vec<PathBuf> {
        tclock_paths_from_dirs(
            xdg_config_home,
            home_dir,
            native_config_dir,
            THEME_FILE_NAME,
        )
    }

    pub fn theme_paths() -> Vec<PathBuf> {
        Self::theme_paths_from_dirs(
            std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
            dirs::home_dir(),
            dirs::config_dir(),
        )
    }

    /// Missing theme.toml is not an error: the built-in themes are the whole
    /// registry until a user chooses to extend it.
    pub fn load() -> Self {
        Self::theme_paths()
            .into_iter()
            .find(|path| path.exists())
            .and_then(|path| Self::load_from_path(path).ok())
            .unwrap_or_default()
    }

    pub fn load_from_path(path: impl AsRef<Path>) -> Result<Self, String> {
        let path = path.as_ref();
        let content = std::fs::read_to_string(path)
            .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
        toml::from_str(&content)
            .map_err(|error| format!("failed to parse {}: {error}", path.display()))
    }
}

impl Config {
    fn config_paths_from_dirs(
        xdg_config_home: Option<PathBuf>,
        home_dir: Option<PathBuf>,
        native_config_dir: Option<PathBuf>,
    ) -> Vec<PathBuf> {
        tclock_paths_from_dirs(
            xdg_config_home,
            home_dir,
            native_config_dir,
            CONFIG_FILE_NAME,
        )
    }

    /// Ordered list of locations to look for the config file, highest priority
    /// first. An absolute `$XDG_CONFIG_HOME` and `~/.config` are honored on
    /// every platform (so the same `~/.config/tclock/config.toml` works on
    /// macOS and Linux), with the OS-native directory
    /// (`~/Library/Application Support` on macOS) kept as a fallback for
    /// existing setups. Duplicates are removed so the same file is never read
    /// twice.
    pub fn config_paths() -> Vec<PathBuf> {
        Self::config_paths_from_dirs(
            std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
            dirs::home_dir(),
            dirs::config_dir(),
        )
    }

    /// The config path tclock reads: the first candidate that exists, or the
    /// highest-priority candidate as a default when none exist yet.
    pub fn config_path() -> Option<PathBuf> {
        let paths = Self::config_paths();
        paths
            .iter()
            .find(|path| path.exists())
            .cloned()
            .or_else(|| paths.into_iter().next())
    }

    pub fn load() -> Option<Self> {
        Self::config_paths()
            .into_iter()
            .find(|path| path.exists())
            .and_then(Self::load_from_path)
    }

    pub fn load_from_path(path: impl AsRef<Path>) -> Option<Self> {
        let path = path.as_ref();
        if !path.exists() {
            return None;
        };

        let content = std::fs::read_to_string(path).ok()?;
        match toml::from_str(&content) {
            Ok(config) => Some(config),
            Err(e) => {
                eprintln!("解析配置文件失败: {}", e);
                None
            }
        }
    }

    /// Mutable runtime state lives beside config.toml so changing a theme never
    /// has to rewrite the user's commented configuration.
    pub(crate) fn state_path() -> Option<PathBuf> {
        Self::config_path().map(|path| path.with_file_name(STATE_FILE_NAME))
    }

    pub(crate) fn load_selected_theme(path: impl AsRef<Path>) -> Option<String> {
        let content = std::fs::read_to_string(path).ok()?;
        let state: RuntimeState = toml::from_str(&content).ok()?;
        let theme = state.selected_theme.trim();
        (!theme.is_empty()).then(|| theme.to_string())
    }

    pub(crate) fn save_selected_theme(path: impl AsRef<Path>, theme: &str) -> Result<(), String> {
        let path = path.as_ref();
        let parent = path
            .parent()
            .ok_or_else(|| format!("invalid state path: {}", path.display()))?;
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("failed to create {}: {error}", parent.display()))?;
        let content = toml::to_string(&RuntimeState {
            selected_theme: theme.to_string(),
        })
        .map_err(|error| format!("failed to serialize theme state: {error}"))?;
        std::fs::write(path, content)
            .map_err(|error| format!("failed to write {}: {error}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    fn temporary_state_path() -> PathBuf {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        std::env::temp_dir()
            .join(format!(
                "clock-tui-state-test-{}-{}",
                std::process::id(),
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ))
            .join(STATE_FILE_NAME)
    }

    #[test]
    fn clock_widget_defaults_and_string_command_parse() {
        let config: Config = toml::from_str(
            r#"
            [clock]
            [[clock.widgets]]
            title = "Pending"
            command = "ghpending"
            "#,
        )
        .unwrap();

        let widget = &config.clock.widgets[0];
        assert_eq!(widget.title.as_deref(), Some("Pending"));
        assert_eq!(widget.command, vec!["ghpending"]);
        assert!(widget.popup_actions.is_empty());
        assert_eq!(widget.refresh_secs, 15 * 60);
        assert_eq!(widget.timeout_secs, 30);
        assert_eq!(widget.position, WidgetPosition::Auto);
    }

    #[test]
    fn clock_widget_bottom_position_parse() {
        let config: Config = toml::from_str(
            r#"
            [clock]
            [[clock.widgets]]
            command = "system-health"
            position = "bottom"
            "#,
        )
        .unwrap();

        assert_eq!(config.clock.widgets[0].position, WidgetPosition::Bottom);
    }

    #[test]
    fn clock_widget_themes_default_and_parse() {
        let default_config: Config = toml::from_str("[clock]").unwrap();
        assert_eq!(
            default_config.clock.widget_themes,
            vec!["default", "evangelion", "nerv"]
        );

        let custom_config: Config = toml::from_str(
            r#"
            [clock]
            widget_themes = ["light", "dark"]
            "#,
        )
        .unwrap();
        assert_eq!(custom_config.clock.widget_themes, vec!["light", "dark"]);
    }

    #[test]
    fn clock_widget_arg_command_parse() {
        let config: Config = toml::from_str(
            r#"
            [clock]
            [[clock.widgets]]
            command = ["sh", "-c", "printf ok"]
            refresh_secs = 5
            timeout_secs = 2

            [[clock.widgets.popup_actions]]
            key = "d"
            label = "details"
            args = ["--details"]
            timeout_secs = 4
            "#,
        )
        .unwrap();

        let widget = &config.clock.widgets[0];
        assert_eq!(widget.command, vec!["sh", "-c", "printf ok"]);
        assert_eq!(widget.refresh_secs, 5);
        assert_eq!(widget.timeout_secs, 2);
        assert_eq!(widget.popup_actions.len(), 1);
        let action = &widget.popup_actions[0];
        assert_eq!(action.key, 'd');
        assert_eq!(action.label.as_deref(), Some("details"));
        assert_eq!(action.args, vec!["--details"]);
        assert_eq!(action.timeout_secs, Some(4));
    }

    #[test]
    fn config_paths_prefer_absolute_xdg_and_remove_duplicates() {
        let root = std::env::current_dir().unwrap();
        let xdg = root.join("xdg");
        let home = root.join("home");
        let paths = Config::config_paths_from_dirs(
            Some(xdg.clone()),
            Some(home.clone()),
            Some(xdg.clone()),
        );

        assert_eq!(
            paths,
            vec![
                xdg.join("tclock").join("config.toml"),
                home.join(".config").join("tclock").join("config.toml"),
            ]
        );
    }

    #[test]
    fn config_paths_ignore_relative_xdg_config_home() {
        let root = std::env::current_dir().unwrap();
        let home = root.join("home");
        let native = root.join("native");
        let paths = Config::config_paths_from_dirs(
            Some(PathBuf::from("relative")),
            Some(home.clone()),
            Some(native.clone()),
        );

        assert_eq!(
            paths,
            vec![
                home.join(".config").join("tclock").join("config.toml"),
                native.join("tclock").join("config.toml"),
            ]
        );
    }

    #[test]
    fn selected_theme_state_round_trips_separately_from_config() {
        let state_path = temporary_state_path();

        Config::save_selected_theme(&state_path, "flexoki").unwrap();

        assert_eq!(
            Config::load_selected_theme(&state_path).as_deref(),
            Some("flexoki")
        );
        assert!(!state_path.with_file_name(CONFIG_FILE_NAME).exists());

        std::fs::remove_dir_all(state_path.parent().unwrap()).unwrap();
    }
}

#[cfg(test)]
mod theme_file_tests {
    use super::*;

    #[test]
    fn theme_paths_mirror_config_paths_with_a_different_file_name() {
        let root = std::env::current_dir().unwrap();
        let xdg = root.join("xdg");
        let home = root.join("home");

        let config_paths =
            Config::config_paths_from_dirs(Some(xdg.clone()), Some(home.clone()), None);
        let theme_paths =
            ThemeFile::theme_paths_from_dirs(Some(xdg.clone()), Some(home.clone()), None);

        // Same directories, same order, same dedup: only the file name differs.
        assert_eq!(config_paths.len(), theme_paths.len());
        for (config, theme) in config_paths.iter().zip(&theme_paths) {
            assert_eq!(config.parent(), theme.parent());
            assert_eq!(config.file_name().unwrap(), "config.toml");
            assert_eq!(theme.file_name().unwrap(), "theme.toml");
        }
    }

    #[test]
    fn theme_spec_defaults_bold_title_and_marker_but_not_clock() {
        let file: ThemeFile = toml::from_str(
            r##"
            [themes.minimal]
            clock = "#4385BE"
            "##,
        )
        .unwrap();

        let spec = &file.themes["minimal"];
        assert!(spec.bold_title);
        assert!(spec.bold_marker);
        assert!(!spec.bold_clock);
        assert_eq!(spec.text, None);
    }

    #[test]
    fn unknown_theme_fields_are_rejected() {
        // deny_unknown_fields turns a typo into an error instead of a role that
        // silently never applies.
        let result: Result<ThemeFile, _> = toml::from_str(
            r##"
            [themes.typo]
            clocks = "#4385BE"
            "##,
        );

        assert!(result.is_err());
    }

    #[test]
    fn an_empty_theme_file_parses_to_an_empty_registry() {
        let file: ThemeFile = toml::from_str("").unwrap();
        assert!(file.themes.is_empty());
    }
}
