---
title: General options
description: Scroll distance, element thresholds, OCR languages, dictionaries, visibility checking, and Electron startup delay.
---

# General options

These keys live at the top level of `config.toml`. A value marked *per-app* can
also be overridden in [`[apps."bundle.id"]`](/configuration/app-overrides).

| Key | Type | Default | Per-app | Summary |
| :--- | :--- | :--- | :--- | :--- |
| `scroll_distance` | float | `0.05` | yes | Scroll step for the Scroll menu |
| `hide_scrolling_menu` | bool | `false` | no | Hide the menu while scrolling |
| `hide_covered_elements` | bool | `true` | yes | Fade hints covered by other elements |
| `element_min_width` | integer | `15` | yes | Minimum element width in points |
| `element_min_height` | integer | `15` | yes | Minimum element height in points |
| `image_min_size` | integer | `20` | yes | Minimum image width/height in points |
| `colored_frame_min_size` | integer | `200` | yes | Size from which frames get colored |
| `ocr_languages` | string array | `["en-US"]` | no | VisionKit recognition languages |
| `dictionaries` | string array | `["New Oxford American Dictionary"]` | no | Dictionary sources for lookup |
| `visibility_checking_level` | enum | `"Loose"` | yes | How strictly visibility is checked |
| `electron_initial_wait_ms` | integer | `100` | no | Startup delay for Electron-like apps |
| `hint_keys` | string | `"ABCDEFGHIJKLMNOPQRSTUVWXYZ"` | no | Alphabet used for hint labels |
| `global_trigger_key` | table | `ALT + G` | no | Hotkey that opens the dashboard |
| `menu` | table | built-in entries | no | Keys and labels of the built-in menu rows |
| `text_actions` | array of tables | `[]` | no | Custom Text-menu commands |
| `editor` | table | none | no | External editor command |
| `workflows` | array of tables | built-ins | no | Custom workflows |
| `apps` | table | `{}` | — | Per-app overrides |

Keys with their own pages:
[`global_trigger_key`, `menu`, and `hint_keys`](/configuration/keys),
[`text_actions` and `editor`](/configuration/text-actions),
[`workflows`](/workflows/), [`apps`](/configuration/app-overrides), and the
theme table at [Theme](/configuration/theme).

## Scrolling

### `scroll_distance`

Default: `0.05`.

How far one scroll action moves:

- On a **scroll bar**, it is the change applied to the bar's `AXValue`, which
  runs from `0` to `1`, clamped to that range.
- On any **other selected element** (the fallback when no scroll bar was found),
  it is the fraction of the element's height turned into synthetic wheel events,
  with a minimum of 1 pixel.

In the Scroll menu, the default `I` multiplies the live value by 1.5 and `D`
divides it by 1.5, so you can adjust the step interactively. The adjustment is
not written back to the config file. Both keys are configurable under
[`[menu]`](/configuration/keys#built-in-menu-entries).

### `hide_scrolling_menu`

Default: `false`.

When `true`, the Scroll menu is not drawn, but its keys (by default `J`, `K`,
`I`, `D`, `GG`, `Shift+G`) still work, and error messages such as
"Wrong key sequence" still appear. Useful if you only use scroll bars to scroll
and do not want the overlay in the way.

## Element detection

Glyphlow walks the focused window's accessibility tree and keeps elements that
are visible and large enough. These thresholds decide what counts.

### `element_min_width` / `element_min_height`

Default: `15` points each.

Elements narrower or shorter than this are skipped. The check is deliberately
skipped for:

- generic elements, scroll bars, and check boxes,
- elements matched by a `CustomTarget` search (`SearchFor` / `WaitFor`), as long
  as their frame is not zero-sized.

Text fields are kept even when empty, but still have to meet the minimum size.
Other elements that carry a text context are checked for text first: empty text,
or text that is only whitespace and ASCII punctuation, is dropped; the rest
still have to meet the minimum size.

### `image_min_size`

Default: `20`.

Images whose smaller dimension is below this many points are skipped. Keeps
icons and tracking pixels out of the `M` Image target.

### `colored_frame_min_size`

Default: `200`.

Elements whose largest dimension is at least this many points get a frame color
from [`theme.frame_colors`](/configuration/theme#frame-colors), cycling through
the list, instead of the default hint color. Raise it if small elements are too
colorful; lower it to color more of the screen.

### `visibility_checking_level`

Default: `"Loose"`. Values: `"Loosest"`, `"Loose"`, `"Medium"`, `"Strict"`.

Controls how much of the ancestor chain an element's frame has to intersect to
be considered visible:

| Level | Requirement |
| :--- | :--- |
| `Loosest` | The frame only has to intersect the whole screen. Used internally for custom-target searches so menu windows of other processes are found. |
| `Loose` | The frame has to intersect the window frame. |
| `Medium` | The frame has to intersect its own parent, as well as the window frame. |
| `Strict` | The frame has to intersect **all** its ancestors. |

Start with `Loose`. `Strict` is useful for apps with deep, sloppy accessibility
trees (Safari, Electron content) where off-screen or clipped nodes leak in;
`Loosest` is useful when elements you can clearly see are missing.

### `electron_initial_wait_ms`

Default: `100`.

When the focused app is Electron-like — Electron, Chrome, Chromium, Edge, Brave,
Avalonia, or Qt (detected from frameworks in `Contents/Frameworks`) — Glyphlow
touches the app's accessibility tree and waits this many milliseconds just
before its **first** traversal of that app process. The wait happens once per
process (tracked by pid and launch date): switching back to an app that was
already traversed does not wait again. This gives the app time to bootstrap its
UI tree (Discord is the canonical example). Increase it if the first activation
of a newly launched app comes up empty.

Electron-like apps also get a few other accommodations: `Press` and `ShowMenu`
use synthetic clicks instead of accessibility actions, and covered-element
fading is skipped because the hit test is unreliable there.

### `ocr_languages`

Default: `["en-US"]`.

Languages passed to VisionKit for Image OCR (`O`, `Target::ImageOCR`, or
`FrameOCR`). Order is a preference order. Example:

```toml
ocr_languages = ["zh-Hans", "ja-JP", "en-US"]
```

The first OCR run may compile CoreML models; if the result is not ready yet,
Glyphlow shows "Compiling OCR models for the first time, try again in a few
seconds." The compiled cache lives in `~/Library/Caches/glyphlow/` and can be
deleted safely.

### `dictionaries`

Default: `["New Oxford American Dictionary"]`.

Dictionary names used by the Text menu's `D` action. The first dictionary that
has an entry supplies the definition, rendered with the dictionary's own CSS in
a pop-up. Example:

```toml
dictionaries = ["牛津英汉汉英词典", "New Oxford American Dictionary"]
```

## What is *not* per-app

Only the fields listed as *per-app* above can appear in `[apps."bundle.id"]`.
Theme, `menu`, keys, workflows, text actions, OCR languages, dictionaries,
grid, and `hide_scrolling_menu` are global.
