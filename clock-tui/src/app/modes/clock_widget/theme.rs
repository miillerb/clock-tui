//! The clock-mode palette: built-in themes, the theme.toml registry, and the
//! name folding both share.
//!
//! A theme name is a contract between the user's config and the widget
//! commands, which receive it as an environment variable. Every comparison
//! goes through  so registration, lookup and cycle
//! deduplication cannot disagree about whether two spellings are the same
//! theme.

use std::collections::HashMap;
use std::time::Instant;

use ratatui::style::{Color, Modifier, Style};

use crate::app::parse_color;
use crate::config::{ClockWidgetConfig, ThemeFile, ThemeSpec};

use super::widget::ClockWidget;
use super::ClockWidgets;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ClockTheme {
    pub(crate) clock_style: Style,
    pub(crate) text_style: Style,
    pub(crate) widget_style: Style,
    pub(crate) widget_title_style: Style,
    pub(crate) widget_marker_style: Style,
}

/// Themes registered in `theme.toml`, keyed by lowercased name.
///
/// A registered theme wins over a built-in of the same name, which is what
/// makes the file useful for overriding as well as extending. Names the
/// registry does not know fall through to the built-in match.
#[derive(Clone, Debug, Default)]
pub(crate) struct ThemeRegistry {
    themes: HashMap<String, RegisteredTheme>,
}

#[derive(Clone, Copy, Debug, Default)]
struct RegisteredTheme {
    clock: Option<Color>,
    text: Option<Color>,
    widget: Option<Color>,
    title: Option<Color>,
    marker: Option<Color>,
    bold_clock: bool,
    bold_title: bool,
    bold_marker: bool,
}

impl RegisteredTheme {
    /// Reads every role, collecting the errors rather than stopping at the
    /// first: a theme with two bad colours should report both, and one bad
    /// colour must not silently drop the rest of the file.
    fn from_spec(name: &str, spec: &ThemeSpec) -> Result<Self, Vec<String>> {
        let mut errors = Vec::new();
        let mut role = |role: &str, value: &Option<String>| match value {
            None => None,
            Some(value) => match parse_color(value) {
                Ok(color) => Some(color),
                Err(error) => {
                    errors.push(format!("theme '{name}': {role}: {error}"));
                    None
                }
            },
        };

        let theme = Self {
            clock: role("clock", &spec.clock),
            text: role("text", &spec.text),
            widget: role("widget", &spec.widget),
            title: role("title", &spec.title),
            marker: role("marker", &spec.marker),
            bold_clock: spec.bold_clock,
            bold_title: spec.bold_title,
            bold_marker: spec.bold_marker,
        };

        if errors.is_empty() {
            Ok(theme)
        } else {
            Err(errors)
        }
    }

    fn to_theme(self, base_style: Style) -> ClockTheme {
        // A role left unset inherits base_style rather than defaulting to some
        // color of ours: that is what lets a theme restyle only the digits.
        let paint = |color: Option<Color>, bold: bool| {
            let style = match color {
                Some(color) => base_style.fg(color),
                None => base_style,
            };
            if bold {
                style
                    .add_modifier(Modifier::BOLD)
                    .remove_modifier(Modifier::DIM)
            } else {
                style
            }
        };

        ClockTheme {
            clock_style: paint(self.clock, self.bold_clock),
            text_style: paint(self.text, false),
            widget_style: paint(self.widget, false),
            widget_title_style: paint(self.title, self.bold_title),
            widget_marker_style: paint(self.marker, self.bold_marker),
        }
    }
}

impl ThemeRegistry {
    /// Returns the registry plus one message per rejected theme. A bad color
    /// drops only its own theme: one typo must not cost the user every other
    /// theme in the file.
    pub(crate) fn from_file(file: &ThemeFile) -> (Self, Vec<String>) {
        let mut themes = HashMap::new();
        let mut errors = Vec::new();

        for (name, spec) in &file.themes {
            // Unicode fold, not ASCII: to_ascii_lowercase leaves "Café" and
            // "CAFÉ" as different keys, so an accented theme name would
            // register under one spelling and never be found under another.
            let name = normalize_theme_name(name);
            if name.is_empty() {
                errors.push("theme with an empty name ignored".to_string());
                continue;
            }

            match RegisteredTheme::from_spec(&name, spec) {
                Ok(theme) => {
                    themes.insert(name, theme);
                }
                Err(mut theme_errors) => errors.append(&mut theme_errors),
            }
        }

        (Self { themes }, errors)
    }

    fn get(&self, name: &str) -> Option<&RegisteredTheme> {
        self.themes.get(normalize_theme_name(name).as_str())
    }

    /// Names registered in theme.toml, sorted. Sorted rather than in file
    /// order because the backing map is a HashMap: without it the Shift+T
    /// cycle would come out in a different order on every run.
    pub(crate) fn registered_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.themes.keys().cloned().collect();
        names.sort();
        names
    }

    /// Every theme name this binary can render, built-ins plus registered,
    /// sorted and deduplicated.
    pub(crate) fn known_names(&self) -> Vec<String> {
        let mut names: Vec<String> = BUILTIN_THEMES
            .iter()
            .map(|name| name.to_string())
            .chain(self.themes.keys().cloned())
            .collect();
        names.sort();
        names.dedup();
        names
    }
}

pub(crate) const BUILTIN_THEMES: [&str; 3] = ["default", "evangelion", "nerv"];

/// The canonical form of a theme name: trimmed and Unicode-lowercased.
///
/// Every comparison of theme names goes through here so that registration,
/// lookup and cycle deduplication cannot disagree about whether two spellings
/// are the same theme.
pub(crate) fn normalize_theme_name(name: &str) -> String {
    name.trim().to_lowercase()
}

impl ClockTheme {
    /// Registered themes take precedence over built-ins of the same name.
    pub(crate) fn resolve(name: &str, base_style: Style, registry: &ThemeRegistry) -> Self {
        match registry.get(name) {
            Some(theme) => theme.to_theme(base_style),
            None => Self::named(name, base_style),
        }
    }

    pub(crate) fn named(name: &str, base_style: Style) -> Self {
        match normalize_theme_name(name).as_str() {
            "evangelion" => Self::evangelion(base_style),
            "nerv" => Self::nerv(base_style),
            _ => Self::default_theme(base_style),
        }
    }

    fn default_theme(base_style: Style) -> Self {
        Self {
            clock_style: base_style,
            text_style: base_style,
            widget_style: base_style,
            widget_title_style: base_style
                .fg(Color::Gray)
                .add_modifier(Modifier::BOLD)
                .remove_modifier(Modifier::DIM),
            widget_marker_style: base_style
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD)
                .remove_modifier(Modifier::DIM),
        }
    }

    fn evangelion(base_style: Style) -> Self {
        // Original Evangelion-inspired palette: purple title, NERV orange
        // labels, muted lavender base, EVA green accent.
        Self {
            clock_style: base_style
                .fg(Color::Indexed(171))
                .add_modifier(Modifier::BOLD),
            text_style: base_style.fg(Color::Indexed(208)),
            widget_style: base_style.fg(Color::Indexed(103)),
            widget_title_style: base_style
                .fg(Color::Indexed(99))
                .add_modifier(Modifier::BOLD)
                .remove_modifier(Modifier::DIM),
            widget_marker_style: base_style
                .fg(Color::Indexed(118))
                .add_modifier(Modifier::BOLD)
                .remove_modifier(Modifier::DIM),
        }
    }

    fn nerv(base_style: Style) -> Self {
        // Screenshot-matched NERV palette: red monitor clock, orange interface
        // text on a dark substrate, with neon green active marks.
        Self {
            clock_style: base_style
                .fg(Color::Indexed(196))
                .add_modifier(Modifier::BOLD),
            text_style: base_style.fg(Color::Indexed(214)),
            widget_style: base_style.fg(Color::Indexed(172)),
            widget_title_style: base_style
                .fg(Color::Indexed(214))
                .add_modifier(Modifier::BOLD)
                .remove_modifier(Modifier::DIM),
            widget_marker_style: base_style
                .fg(Color::Indexed(48))
                .add_modifier(Modifier::BOLD)
                .remove_modifier(Modifier::DIM),
        }
    }
}

impl ClockWidgets {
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

    pub(super) fn current_group(&self) -> Option<&str> {
        self.groups.get(self.group_index).map(String::as_str)
    }

    /// A widget is eligible for layout when it has no group (always shown) or
    /// its group is the active one.
    pub(super) fn in_active_group(&self, widget: &ClockWidget) -> bool {
        match widget.group.as_deref() {
            None => true,
            Some(group) => Some(group) == self.current_group(),
        }
    }

    #[cfg(test)]
    pub(crate) fn current_group_for_test(&self) -> Option<&str> {
        self.current_group()
    }

    pub(super) fn current_theme(&self) -> &str {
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
}

pub(super) fn normalize_themes(themes: Vec<String>) -> Vec<String> {
    themes
        .into_iter()
        .map(|theme| theme.trim().to_string())
        .filter(|theme| !theme.is_empty())
        .collect()
}

/// Trim a configured group name, treating blank as "no group".
pub(super) fn normalize_group(group: Option<&str>) -> Option<String> {
    group
        .map(str::trim)
        .filter(|group| !group.is_empty())
        .map(str::to_string)
}

/// Group cycle order is the order groups first appear in the config, so the
/// first grouped widget decides which group is shown at startup.
pub(super) fn collect_groups(configs: &[ClockWidgetConfig]) -> Vec<String> {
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
mod tests;
