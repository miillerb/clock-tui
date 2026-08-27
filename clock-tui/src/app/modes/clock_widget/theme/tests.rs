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
