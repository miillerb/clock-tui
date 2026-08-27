# Theme registry

`tclock` ships three built-in themes — `default`, `evangelion` and `nerv`.
`theme.toml` registers themes beyond that set, without patching and rebuilding
the binary.

## Where the file goes

The same search order as `config.toml`, highest priority first:

```text
$XDG_CONFIG_HOME/tclock/theme.toml  # when XDG_CONFIG_HOME is absolute
~/.config/tclock/theme.toml
<OS-native config dir>/tclock/theme.toml
```

Only the first file that exists is read. A missing file is not an error: the
built-ins are the whole registry until you choose to extend it.

## Register a theme

```toml
[themes.flexoki]
clock = "#4385BE"   # the big digits
text = "#878580"    # date and header lines
widget = "#CECDC3"  # widget body
title = "#CECDC3"   # widget titles
marker = "#3AA99F"  # widget markers
```

List what the binary can render, built-in and registered:

```bash
tclock --list-themes
```

Select it for one run, without touching config:

```bash
tclock --theme flexoki
TCLOCK_WIDGET_THEME=flexoki tclock
```

An explicit `--theme` wins over the environment variable. Both override the
last theme selected with `Shift+T` for one run.

## Colors

Every role accepts what `--color` accepts:

| Form | Example | Notes |
|---|---|---|
| Name | `"cyan"` | One of the sixteen named colors |
| Hex | `"#4385BE"` | Absolute |
| Palette index | `"colour171"`, `"color171"`, `"171"` | Absolute, 0–255 |

Prefer an index or a hex triplet. The sixteen named colors are indices 0–15,
remapped by the client terminal's color scheme: the same `blue` that is legible
under one scheme can sit a few points from the background under another, and
neither the config nor the binary can tell which case it is in.

A role you leave out inherits the base style instead of some color of ours, so a
theme can restyle only the digits and leave widget chrome alone:

```toml
[themes.digits-only]
clock = "#4385BE"
```

Three booleans control weight: `bold_title` and `bold_marker` default to `true`,
matching the built-ins; `bold_clock` defaults to `false`.

## Names

Names are compared case-insensitively with a Unicode fold, so `Indigo`, `INDIGO`
and `indigo` are one theme, and so are `Âmbar` and `ÂMBAR`.

A bare TOML key is ASCII-only, so an accented name has to be quoted:

```toml
[themes."Âmbar"]   # not [themes.Âmbar]
```

Registering a name that matches a built-in **overrides** it. That is how you
replace `default` rather than only adding beside it.

## The `Shift+T` cycle

Registered themes join the cycle on their own: registering is the only step
needed to reach one. They are appended after whatever `widget_themes` lists, in
alphabetical order.

```toml
# config.toml
[clock]
widget_themes = ["default", "evangelion", "nerv"]
```

With `flexoki` registered, the cycle is
`default → evangelion → nerv → flexoki`.

Each successful switch is saved in `state.toml` beside `config.toml`, without
rewriting the user's configuration or its comments. The next run starts from
that theme. If a saved name is no longer configured or registered, it is
ignored and the cycle starts from its first configured theme instead.

Two details worth knowing, because both are load-bearing:

- **Alphabetical, not file order.** The registry is a hash map, whose iteration
  order varies between runs. Sorting is what keeps the cycle from reshuffling
  itself every time you start `tclock`.
- **Deduplicated.** Naming a registered theme in `widget_themes` as well is
  harmless — `Shift+T` will not stop on it twice.

## Errors

A theme with an unparseable color is dropped and reported by name and role, and
the rest of the file keeps working:

```text
tclock: theme 'quebrado': clock: Invalid color: #zzz
```

One typo costs you that theme, not the file. `tclock --list-themes` prints the
same diagnostics, which is the quickest way to confirm a theme registered at
all — otherwise a name the registry never accepted is indistinguishable from a
theme that happens to render like `default`.

An unknown field is a parse error rather than a silently ignored line, so
`clocks = "#4385BE"` fails instead of producing a theme where nothing applies.

## Widget commands

The active theme name reaches every widget subprocess as `TCLOCK_WIDGET_THEME`.
The name is a contract between your config and those commands: a command has to
understand the name it receives to match its own palette. See
[System-health widget themes](./widget-themes.md) for the bundled example.
