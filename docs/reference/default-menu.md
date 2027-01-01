---
title: Default menu entries
description: Every built-in menu row with its default key and label, and the TOML to override it.
---

# Default menu entries

The built-in rows of the Dashboard, Text, Image, and Scroll menus are defined by
the `[menu]` table. Every entry has a `key` and a `label`; omitting an entry
keeps its default, while setting one replaces both fields.

These are the defaults, written as a complete `[menu]` block you can copy and
edit:

```toml
[menu.text]
key = "T"
label = "󰦨 Text"

[menu.press]
key = "P"
label = "󰳽 Press"

[menu.scroll_bar]
key = "S"
label = "󱕒 ScrollBar"

[menu.input]
key = "I"
label = "󰊄 Input"

[menu.image]
key = "M"
label = "󰋩 Image"

[menu.element_explorer]
key = "E"
label = "󰙅 Element Explorer"

[menu.image_ocr]
key = "O"
label = "󱄺 Image OCR"

[menu.copy]
key = "C"
label = "⮺ Copy"

[menu.dictionary]
key = "D"
label = "◫ Dictionary"

[menu.split]
key = "S"
label = "󰃻 Split"

[menu.scroll_down]
key = "J"
label = "> Down/Right"

[menu.scroll_up]
key = "K"
label = "< Up/Left"

[menu.scroll_increase]
key = "I"
label = "+ Distance Increase"

[menu.scroll_decrease]
key = "D"
label = "- Distance Decrease"

[menu.scroll_top]
key = "GG"
label = "󰢦 Top"

[menu.scroll_bottom]
key = "󰘶G"
label = "󰢢 Bottom"
```

## Fields

| Entry | Menu | Action | Default key | Default label |
| :--- | :--- | :--- | :--- | :--- |
| `menu.text` | Dashboard | Activate the Text target | `T` | `󰦨 Text` |
| `menu.press` | Dashboard | Activate the Press target | `P` | `󰳽 Press` |
| `menu.scroll_bar` | Dashboard | Activate the ScrollBar target | `S` | `󱕒 ScrollBar` |
| `menu.input` | Dashboard | Activate the Input target | `I` | `󰊄 Input` |
| `menu.image` | Dashboard | Activate the Image target | `M` | `󰋩 Image` |
| `menu.element_explorer` | Dashboard | Activate the Element Explorer | `E` | `󰙅 Element Explorer` |
| `menu.image_ocr` | Dashboard, Image | Run Image OCR on the selection or window | `O` | `󱄺 Image OCR` |
| `menu.copy` | Text | Copy the selected text | `C` | `⮺ Copy` |
| `menu.dictionary` | Text | Look up the selection in Apple Dictionary | `D` | `◫ Dictionary` |
| `menu.split` | Text | Split the selection into word hints | `S` | `󰃻 Split` |
| `menu.scroll_down` | Scroll | Scroll down or right | `J` | `> Down/Right` |
| `menu.scroll_up` | Scroll | Scroll up or left | `K` | `< Up/Left` |
| `menu.scroll_increase` | Scroll | Multiply the scroll distance by 1.5 | `I` | `+ Distance Increase` |
| `menu.scroll_decrease` | Scroll | Divide the scroll distance by 1.5 | `D` | `- Distance Decrease` |
| `menu.scroll_top` | Scroll | Jump to the top | `GG` | `󰢦 Top` |
| `menu.scroll_bottom` | Scroll | Jump to the bottom | `󰘶G` | `󰢢 Bottom` |

## Notes

- **Both fields are required.** Setting a `[menu.<entry>]` table with only `key`
  or only `label` fails parsing with a `missing field` error. To change just the
  key, repeat the existing label, and vice versa.
- **Keys are matched as typed.** Use uppercase letters, digits, or punctuation;
  multi-character chords such as `GG` work by prefix. Keys are not normalized —
  a lowercase key simply never matches. See
  [What a menu key may contain](/configuration/keys#what-a-menu-key-may-contain).
- **`image_ocr` is shared** between the Dashboard and the Image menu; changing
  it moves both rows.
- **`scroll_bottom` uses the Shift glyph.** Tapping `Shift` while a menu is open
  types `󰘶`, so `"󰘶G"` works as `Shift` then `G`. Set `key = "B"` (or any other
  ordinary key) if you prefer a plain key.
- **Changing a built-in key moves its shadowing.** Built-in rows resolve before
  text actions, the editor, and workflows, so a workflow keyed with the new
  built-in key becomes unreachable; the old key is free again.
- **Live reload:** `[menu]` changes apply immediately with **"Configuration
  reloaded"**.

See [Keys & hint labels](/configuration/keys#built-in-menu-entries) for the
resolution rules, and [Configuration overview](/configuration/) for a full
example config.
