---
title: Configuration overview
description: Where Glyphlow's config.toml lives, how it reloads, and a complete annotated example.
---

# Configuration

Glyphlow is configured with a single TOML file. The first time the server runs
without one, it writes a complete default file and then loads it.

| Platform | Path |
| :--- | :--- |
| macOS (XDG set) | `$XDG_CONFIG_HOME/glyphlow/config.toml` |
| macOS (default) | `~/.config/glyphlow/config.toml` |

If the file exists but cannot be parsed at startup, Glyphlow logs the parse
error and runs on the built-in defaults — your file is left untouched so you can
fix it. While running, parse errors are reported as an on-screen notification
and the previous configuration stays active.

## Reload rules

The server watches `config.toml` and applies edits automatically. A few things
are baked into the keyboard listener at startup and cannot be swapped in live:

| Setting | Without restart | Restart required |
| :--- | :--- | :--- |
| `global_trigger_key` | — | Any change to the keys |
| `editor` | Changing `command`, `args`, or `display` | Changing `key`, or adding/removing `[editor]` |
| `[[text_actions]]` | Editing `command`, `args`, or `display` | Any change to the sequence of `key`s (including count or order) |
| `[[workflows]]` | Editing `display`, `starting_role`, `valid_app_ids`, or `actions` | Any change to the sequence of `key`s (including count or order) |
| Everything else | Applied immediately | — |

When a key layout change is detected, Glyphlow keeps the old trigger, editor,
text actions, or workflows in memory and shows **"Restart the app to apply full
changes"**. Other edits apply live with **"Configuration reloaded"**.

::: tip
Adding or removing a workflow changes the list of workflow keys, so it needs a
restart. To tweak a workflow's steps without restarting, keep its key list (and
the order of keys) the same.
:::

`glyphlow-cli workflow list` reads the file fresh every time, so it always shows
what is currently on disk, even before the server has been restarted.

## TOML basics

- Top-level options (`scroll_distance`, `hint_keys`, …) must appear **before the
  first `[table]` header**. Anything after a header belongs to that table.
- Single-instance tables use `[name]`: `[global_trigger_key]`, `[menu]`,
  `[theme]`, `[grid]`, `[editor]`.
- Lists of tables use double brackets: `[[workflows]]`, `[[text_actions]]`.
- Quote keys that contain dots: `[apps."com.apple.Safari"]`.
- Unknown keys are ignored rather than rejected, so a typo silently keeps the
  default. For example, `electron_intial_wait_ms = 1000` parses without any
  error and leaves the real `electron_initial_wait_ms` at `100`. Check the
  exact spelling against these pages.
- Every top-level option has a default; a partial file is valid. Entries you do
  define must be complete, though: each `[menu.<entry>]` needs both `key` and
  `label`, and each `[editor]` / `[[text_actions]]` needs all four fields.
  Omitting `[[workflows]]` entirely keeps the built-in workflows, but defining
  **any** `[[workflows]]` replaces the whole default list. See
  [Replacing the defaults](/workflows/#replacing-the-defaults).

## Complete example

This file touches most sections at once. Copy what you need — every section is
optional.

```toml
# ── Top-level options (must come before the first table header) ─────────────
scroll_distance = 0.08
hide_scrolling_menu = false
hide_covered_elements = true
element_min_width = 15
element_min_height = 15
image_min_size = 20
colored_frame_min_size = 200
ocr_languages = ["en-US", "zh-Hans"]
dictionaries = ["New Oxford American Dictionary"]
visibility_checking_level = "Loose"
electron_initial_wait_ms = 100
hint_keys = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"

[global_trigger_key]
keys = "ALT + G"

[menu.press]
# Move and rename the dashboard's Press row; omitted entries keep their defaults
key = "Q"
label = "Click"

[theme]
hint_font = "Andale Mono:14"
menu_font = "Andale Mono:20"
hint_bg_color = "#769ff0d0"
hint_fg_color = "#111726ff"
menu_bg_color = "#111726dd"
menu_fg_color = "#a3aed2ff"
menu_hl_color = "#769ff0d0"
menu_text_hl_color = "#9ece6aff"
menu_header_hl_color = "#e0af68ff"
menu_error_hl_color = "#f7768eff"
frame_colors = ["#e0af68ff", "#9ece6aff", "#bb9af7ff", "#f7768eff"]
shadow_color = "#414868d0"
enable_animation = true

[grid]
rows = 3
cols = 3
keys = "UIOJKLNM/"

# ── Text actions (shown only in the Text menu) ──────────────────────────────
[[text_actions]]
display = "Open in Google"
key = "G"
command = "bash"
args = [
  "-c",
  "open \"https://google.com/search?q=$(printf %s \"$1\" | jq -sRr @uri)\"",
  "_",
  "{glyphlow_text}",
]

# ── External editor ─────────────────────────────────────────────────────────
[editor]
display = "Editor"
key = "V"
command = "open"
args = ["-a", "Zed", "{glyphlow_temp_file}"]

# ── Workflows ───────────────────────────────────────────────────────────────
[[workflows]]
display = "Rewrite"
key = "R"
starting_role = "TextField"
actions = [
  "Focus",
  "Select",
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Rewrite" }, 1000] },
  "Press",
]

[[workflows]]
display = "Grid Click"
key = "G"
starting_role = "Window"
actions = ["GridMove", "Click"]

# ── Per-app overrides ───────────────────────────────────────────────────────
[apps."com.apple.Safari"]
visibility_checking_level = "Strict"
scroll_distance = 0.1
```

::: warning Two things to watch in the example
- The `[editor]` table appears **after** the `[[text_actions]]` block. That is
  fine because `[editor]` is a new top-level table; just do not put top-level
  scalars such as `scroll_distance` after it.
- The text action passes `{glyphlow_text}` as a positional argument (`$1`) to
  `bash -c` and URL-encodes it with `jq -sRr @uri`. Embedding the selection
  directly inside a shell string breaks on spaces, quotes, and `&`. See
  [Text actions & editor](/configuration/text-actions#passing-text-safely) for
  why this pattern is preferred.
:::

## Reference pages

| Page | Covers |
| :--- | :--- |
| [General options](/configuration/general) | Scroll distance, thresholds, OCR, dictionaries, visibility checking |
| [Theme](/configuration/theme) | Fonts, colors, frame colors, animation |
| [Keys & hint labels](/configuration/keys) | Global trigger, `menu`, `hint_keys`, menu keys and chords |
| [Grid](/configuration/grid) | Recursive grid size, labels, colors |
| [Text actions & editor](/configuration/text-actions) | `[[text_actions]]` and `[editor]` |
| [Per-app overrides](/configuration/app-overrides) | `[apps."bundle.id"]` |
| [Default theme](/reference/default-theme) | Every theme and grid field with its default |
| [Default menu entries](/reference/default-menu) | Every built-in menu row's key and label |
| [Default workflows](/reference/default-workflows) | The eight built-in workflows |
