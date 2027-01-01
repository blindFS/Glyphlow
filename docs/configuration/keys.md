---
title: Keys & hint labels
description: The global trigger, built-in menu keys and labels, hint_keys alphabet, and key binding names used by workflow actions.
---

# Keys & hint labels

Glyphlow has three separate key systems, and they follow different rules:

1. **The global trigger** — a modifier chord that opens the dashboard from
   anywhere.
2. **Menu keys and hint labels** — plain character strings typed while an
   overlay is up, resolved by prefix matching.
3. **Synthesized key bindings** — `KeyCombo`, `KeyDown`, `KeyUp` in workflows,
   parsed from strings like `"CTRL + SHIFT + Z"`.

## Global trigger

The default trigger is `Option + G`. It is configured as a table with a single
`keys` string:

```toml
[global_trigger_key]
keys = "ALT + G"
```

The trigger fires in Idle mode when every key in the binding is currently held
down, regardless of the order they were pressed in. `ALT`, `CTRL`, and `SHIFT`
match either side of the keyboard; `META` (Cmd) only matches the **left** Cmd
key. A single-key binding such as `keys = "F"` is accepted, but a bare letter
would be swallowed in every app — always combine a letter with a modifier.

Changing the trigger requires restarting Glyphlow.

## Key binding names

`global_trigger_key.keys` and the workflow actions `KeyCombo`, `KeyDown`, and
`KeyUp` all use the same grammar:

- Parts are separated by `+` and trimmed, e.g. `"CTRL + SHIFT + Z"`.
- Names are case-insensitive (`"ctrl + c"` works).
- The accepted names are:

| Name | Key |
| :--- | :--- |
| `A` … `Z` | Letter keys |
| `ALT` | Option (⌥) |
| `CTRL` | Control (⌃) |
| `META` | Command (⌘) |
| `SHIFT` | Shift (⇧) |
| `SPACE` | Space |

::: warning Letters and modifiers only
Digits and punctuation are **not** accepted inside key bindings. A binding like
`"CTRL + 1"` or `"META + ["` fails config parsing with `Invalid key: 1`. This
applies only to synthesized key bindings; workflow `key`, text action `key`, and
`hint_keys` are plain strings and accept digits and punctuation normally.
:::

The order of keys in a binding is the order they are pressed (`KeyCombo` presses
them left to right with a 20 ms pause and releases them in reverse).

## Hint labels (`hint_keys`)

`hint_keys` is the ordered alphabet used to label hints:

```toml
hint_keys = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
```

Before use, the string is normalized:

- ASCII letters are upper-cased.
- Duplicates are removed (first occurrence wins).
- Only characters that can actually be typed as a hint are kept:
  `A`–`Z`, `0`–`9`, and `` ` - = [ ] \ ; ' , . ``. Non-ASCII characters are
  dropped. `/` is excluded because pressing `/` starts a [text search](/guide/using-glyphlow#search-by-text).
- Dropped characters are logged as warnings.
- If fewer than two distinct usable keys remain, the alphabet falls back to
  `A`–`Z`.

Labels are generated in base *N*, where *N* is the number of keys in the
alphabet, using the keys in order as digits. The default 26-letter alphabet
gives `A`–`Z`, then `AA`, `AB`, … once there are more than 26 hints. Once any
traversal needs multi-character labels, every label is padded to the same width
using the first key of the alphabet, so no label is a prefix of another.

A smaller alphabet means shorter key travel but more two-character labels
sooner:

```toml
# Home row only: 9 keys, so 9 single-key hints and 81 two-key hints
hint_keys = "ASDFGHJKL"
```

```toml
# Letters plus digits: 36 keys, first 36 hints are single keys
hint_keys = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"
```

Hint labels are not used by the recursive grid, which has its own
[`grid.keys`](/configuration/grid).

## Menu keys and chords

When the dashboard or an element menu is open, typed characters build a prefix
and rows are filtered by `key.starts_with(prefix)`.

### Row order and resolution

Rows are collected in this order:

1. Built-in rows of the menu scope, configured by
   [`[menu]`](#built-in-menu-entries).
2. Configured `[[text_actions]]` (Text menu only).
3. The configured `[editor]` (Dashboard and Text menus only).
4. Configured `[[workflows]]` that are valid for the current selection and app
   (every menu except Scroll).

Resolution rules:

- **An exact match wins immediately**, even if another row has a longer key with
  the same prefix. Typing `G` runs a row keyed `G` at once and never waits for
  `GG`.
- **The first row with a given key wins.** Later rows with the same key are
  shadowed; a debug message (`Menu key ... is shadowed`) is logged.
- A character that reaches no row is ignored and removed from the prefix.
- `Backspace` removes one character; with an empty prefix it re-shows the menu
  (and in the dictionary view, returns to the Text menu).
- `Esc` or `Space` closes the overlay.

### Built-in menu entries

The built-in menu rows come from the `[menu]` table. Each entry has a `key` and
a `label`:

```toml
[menu.press]
key = "Q"
label = "Click"
```

Setting an entry replaces both fields; omitted entries keep their defaults.
Both `key` and `label` are required when an entry is set — a partial
`[menu.press]` fails parsing with `missing field …`. Keys are not normalized:
use uppercase letters, digits, and punctuation, with multi-character chords
matched by prefix (a lowercase key simply never matches). Labels are free-form
strings; Nerd Font glyphs are allowed. `image_ocr` is shared by the Dashboard
and Image menus, and changes apply live. The full copyable default block is on
[Default menu entries](/reference/default-menu).

| Menu | Field → action (default key / default label) |
| :--- | :--- |
| Dashboard | `text` → Text (`T` / `󰦨 Text`), `press` → Press (`P` / `󰳽 Press`), `scroll_bar` → ScrollBar (`S` / `󱕒 ScrollBar`), `input` → Input (`I` / `󰊄 Input`), `image` → Image (`M` / `󰋩 Image`), `element_explorer` → Element Explorer (`E` / `󰙅 Element Explorer`), `image_ocr` → Image OCR (`O` / `󱄺 Image OCR`) |
| Text | `copy` → Copy (`C` / `⮺ Copy`), `dictionary` → Dictionary (`D` / `◫ Dictionary`), `split` → Split (`S` / `󰃻 Split`) |
| Image | `image_ocr` → Image OCR (`O` / `󱄺 Image OCR`) |
| Scroll | `scroll_down` → Down/Right (`J` / `> Down/Right`), `scroll_up` → Up/Left (`K` / `< Up/Left`), `scroll_increase` → Distance Increase (`I` / `+ Distance Increase`), `scroll_decrease` → Distance Decrease (`D` / `- Distance Decrease`), `scroll_top` → Top (`GG` / `󰢦 Top`), `scroll_bottom` → Bottom (`󰘶G` / `󰢢 Bottom`) |

`scroll_bottom` defaults to `"󰘶G"` because tapping Shift while a menu is open
types the internal `󰘶` glyph, so the row works as `Shift` then `G`. To use an
ordinary key instead, set its `key`, for example `key = "B"`.

Because built-ins come first and exact matches fire immediately, with the
defaults in the Text menu `C`, `D`, and `S` always mean Copy, Dictionary, and
Split. A workflow or text action keyed `C` is shadowed, and one keyed `CV` or
`CD` can never be typed because the first `C` already fires Copy. The same
applies to Dashboard built-ins: a workflow keyed `G` is fine (no default
built-in `G`), while a workflow keyed `GE` is unreachable because `G` completes
first if such a row exists. Changing a built-in key moves that shadowing to the
new key.

The Scroll menu never includes workflows or text actions, so their keys never
collide with the Scroll rows.

### What a menu key may contain

- Letters must be **uppercase** in the config: typing a letter always delivers
  its uppercase character, so `key = "g"` never matches. Write `key = "G"`.
- Digits and punctuation are matched as typed: `` ` - = [ ] \ ; ' , . / ``.
- Multi-character chords work: `key = "PR"`, `key = "GG"`, `key = "9"`.
- Do not use `Space` (it closes the overlay). While a menu is open, a bare
  modifier types a stand-in glyph: `Shift` types `󰘶`, `Ctrl` `⌃`, `Alt` `⌥`,
  `Cmd` `⌘`, `Tab` `⇥`, and `Enter` `⏎`; keys with no stand-in glyph are
  ignored. That is how the default Scroll row `scroll_bottom = "󰘶G"` works as
  `Shift` then `G`; you can replace it with any ordinary key. Custom keys can
  use those glyphs, but ordinary keys are clearer.
- Avoid `/` in keys when you rely on typing it in hint filtering, but it is
  accepted in menus.

### Prefix chords as a key map

Multi-character keys make a natural two-level layout: the first character names
a group, and typing it filters the menu to that group's rows.

```toml
[[workflows]]
display = "ProofRead"
key = "AO"        # A → Apple Intelligence group, O → ProofRead
starting_role = "TextField"
actions = [
  "Focus", "Select", "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Proofread" }, 1000] },
  "Press",
]

[[workflows]]
display = "Rewrite"
key = "AR"
starting_role = "TextField"
actions = [
  "Focus", "Select", "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Rewrite" }, 1000] },
  "Press",
]

[[workflows]]
display = "Grid Click"
key = "GC"        # G → grid group, C → click
starting_role = "Window"
actions = ["GridMove", "Click"]
```

Two conditions make a group work:

1. **No exact row on the prefix.** If anything in that menu — a built-in, a
   text action, the editor, or a workflow — is keyed `A`, typing `A` runs it at
   once and `AO` / `AR` can never be typed. Pick a prefix letter that is unused
   in the menu. (With the defaults, `C`, `D`, and `S` are built in for the Text
  menu, and `T P S I M E O` for the Dashboard — unless you changed
  `[menu]`.)
2. **The grouped rows must be valid when you type the prefix.** Only workflows
   that pass the role and app checks are offered, so `AO` and `AR` appear in the
   Text menu only when a text field is selected, and `GC` / `GD` appear in the
   Dashboard only for a window selection or no selection.

Because of the second rule, a single letter can be reused across roles: `C` for
Copy on an `Image` selection and `C` for Read Clipboard on a `Window` selection
never appear in the same menu. See
[Key layout with prefix chords](/workflows/combos#key-layout-with-prefix-chords)
for a worked example.

## Key bindings in workflows

```toml
[[workflows]]
display = "Select All and Copy"
key = "Y"
starting_role = "Generic"
actions = [
  { KeyCombo = { keys = "META + A" } },
  { KeyCombo = { keys = "META + C" } },
]
```

Use `KeyDown` to hold keys across later steps and `KeyUp` to release them
explicitly; any keys still held when the workflow ends are released newest
first. See [Action reference](/workflows/actions#keycombo-keydown-keyup) for
details.
