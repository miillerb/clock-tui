//! The clock-mode palette: built-in themes, the theme.toml registry, and the
//! name folding both share.
//!
//! A theme name is a contract between the user's config and the widget
//! commands, which receive it as an environment variable. Every comparison
//! goes through  so registration, lookup and cycle
//! deduplication cannot disagree about whether two spellings are the same
//! theme.

use std::collections::HashMap;

use ratatui::style::{Color, Modifier, Style};

use crate::app::parse_color;
use crate::config::{ThemeFile, ThemeSpec};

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::modes::clock_widget::ansi::widget_text;

    fn registry(toml: &str) -> (ThemeRegistry, Vec<String>) {
        let file: ThemeFile = toml::from_str(toml).expect("theme.toml should parse");
        ThemeRegistry::from_file(&file)
    }

    #[test]
    fn evangelion_theme_preserves_original_nerv_palette() {
        let text = widget_text(
            "Health",
            "ok",
            ClockTheme::named("evangelion", Style::default()),
        );

        assert_eq!(text.lines[0].spans[0].style.fg, Some(Color::Indexed(118)));
        assert_eq!(text.lines[0].spans[1].style.fg, Some(Color::Indexed(99)));
        assert_eq!(text.lines[1].spans[0].style.fg, Some(Color::Indexed(103)));
    }

    #[test]
    fn registered_theme_supplies_every_role() {
        let (registry, errors) = registry(
            r##"
                [themes.flexoki]
                clock = "#4385BE"
                text = "#878580"
                widget = "#CECDC3"
                title = "#CECDC3"
                marker = "#3AA99F"
                "##,
        );
        assert!(errors.is_empty(), "{errors:?}");

        let theme = ClockTheme::resolve("flexoki", Style::default(), &registry);

        assert_eq!(theme.clock_style.fg, Some(Color::Rgb(0x43, 0x85, 0xBE)));
        assert_eq!(theme.text_style.fg, Some(Color::Rgb(0x87, 0x85, 0x80)));
        assert_eq!(theme.widget_style.fg, Some(Color::Rgb(0xCE, 0xCD, 0xC3)));
        assert_eq!(
            theme.widget_marker_style.fg,
            Some(Color::Rgb(0x3A, 0xA9, 0x9F))
        );
    }

    #[test]
    fn registered_theme_accepts_palette_indices() {
        let (registry, errors) = registry(
            r##"
                [themes.indexed]
                clock = "colour171"
                text = "color208"
                widget = "103"
                "##,
        );
        assert!(errors.is_empty(), "{errors:?}");

        let theme = ClockTheme::resolve("indexed", Style::default(), &registry);

        assert_eq!(theme.clock_style.fg, Some(Color::Indexed(171)));
        assert_eq!(theme.text_style.fg, Some(Color::Indexed(208)));
        assert_eq!(theme.widget_style.fg, Some(Color::Indexed(103)));
    }

    #[test]
    fn registered_theme_overrides_a_builtin_of_the_same_name() {
        let (registry, _) = registry(
            r##"
                [themes.nerv]
                clock = "#000001"
                "##,
        );

        let overridden = ClockTheme::resolve("nerv", Style::default(), &registry);
        let builtin = ClockTheme::named("nerv", Style::default());

        assert_eq!(overridden.clock_style.fg, Some(Color::Rgb(0, 0, 1)));
        assert_eq!(builtin.clock_style.fg, Some(Color::Indexed(196)));
    }

    #[test]
    fn theme_names_are_case_insensitive() {
        let (registry, _) = registry(
            r##"
                [themes.Flexoki]
                clock = "#4385BE"
                "##,
        );

        for name in ["flexoki", "FLEXOKI", "  Flexoki  "] {
            let theme = ClockTheme::resolve(name, Style::default(), &registry);
            assert_eq!(
                theme.clock_style.fg,
                Some(Color::Rgb(0x43, 0x85, 0xBE)),
                "{name} should resolve to the registered theme"
            );
        }
    }

    #[test]
    fn a_bad_color_drops_only_its_own_theme() {
        let (registry, errors) = registry(
            r##"
                [themes.broken]
                clock = "#nothex"

                [themes.good]
                clock = "#4385BE"
                "##,
        );

        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("broken"), "{errors:?}");
        // The healthy theme survives; the broken one falls back to the builtin
        // match, which yields the default theme.
        assert_eq!(
            ClockTheme::resolve("good", Style::default(), &registry)
                .clock_style
                .fg,
            Some(Color::Rgb(0x43, 0x85, 0xBE))
        );
        assert!(!registry.known_names().contains(&"broken".to_string()));
    }

    #[test]
    fn known_names_merges_builtins_with_registered_themes() {
        let (registry, _) = registry(
            r##"
                [themes.flexoki]
                clock = "#4385BE"

                [themes.nerv]
                clock = "#4385BE"
                "##,
        );

        // nerv is both builtin and registered, and must appear once.
        assert_eq!(
            registry.known_names(),
            vec!["default", "evangelion", "flexoki", "nerv"]
        );
    }

    #[test]
    fn accented_theme_names_fold_case_like_ascii_ones() {
        // to_ascii_lowercase would key this as "café" and look it up as
        // "cafÉ", so the theme would register and then never be found.
        let (registry, errors) = registry(
            r##"
                # Bare TOML keys are ASCII-only, so an accented name must be quoted.
                [themes."Café"]
                clock = "#4385BE"
                "##,
        );
        assert!(errors.is_empty(), "{errors:?}");

        for name in ["café", "CAFÉ", "Café", "  cAfÉ  "] {
            assert_eq!(
                ClockTheme::resolve(name, Style::default(), &registry)
                    .clock_style
                    .fg,
                Some(Color::Rgb(0x43, 0x85, 0xBE)),
                "{name} should resolve to the registered theme"
            );
        }
    }

    #[test]
    fn an_empty_registry_leaves_builtins_untouched() {
        let registry = ThemeRegistry::default();

        assert_eq!(
            registry.known_names(),
            vec!["default", "evangelion", "nerv"]
        );
        assert_eq!(
            ClockTheme::resolve("nerv", Style::default(), &registry)
                .clock_style
                .fg,
            ClockTheme::named("nerv", Style::default()).clock_style.fg
        );
    }

    #[test]
    fn omitted_roles_inherit_the_base_style() {
        let (registry, _) = registry(
            r##"
            [themes.clockonly]
            clock = "#4385BE"
            "##,
        );
        let base = Style::default().fg(Color::Indexed(42));

        let theme = ClockTheme::resolve("clockonly", base, &registry);

        assert_eq!(theme.clock_style.fg, Some(Color::Rgb(0x43, 0x85, 0xBE)));
        assert_eq!(theme.text_style.fg, Some(Color::Indexed(42)));
        assert_eq!(theme.widget_style.fg, Some(Color::Indexed(42)));
    }

    #[test]
    fn registered_names_are_sorted_not_hash_ordered() {
        // The registry is backed by a HashMap, whose iteration order varies per
        // run. Unsorted, the Shift+T cycle would reorder itself between runs.
        let (registry, _) = registry(
            r##"
            [themes.zulu]
            clock = "#4385BE"

            [themes.alpha]
            clock = "#4385BE"

            [themes.mike]
            clock = "#4385BE"

            [themes.bravo]
            clock = "#4385BE"
            "##,
        );

        let names = registry.registered_names();
        assert_eq!(names, vec!["alpha", "bravo", "mike", "zulu"]);

        // Stable across repeated calls on the same registry, too.
        assert_eq!(registry.registered_names(), names);
    }
}
