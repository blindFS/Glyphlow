---
title: Theme
description: Fonts, colors, frame colors, shadows, and animation for the Glyphlow overlay.
---

# Theme

Everything drawn by the overlay — hint boxes, menus, notifications, the grid, the
dictionary pop-up — takes its look from the `[theme]` table. Every field is
optional; omitted fields keep their default.

```toml
[theme]
hint_font = "Andale Mono:12"
hint_margin_size = 3
hint_bg_color = "#769ff0d0"
hint_fg_color = "#111726ff"
hint_hl_color = "#11172620"
menu_font = "Andale Mono:20"
menu_margin_size = 10
menu_bg_color = "#111726dd"
menu_fg_color = "#a3aed2ff"
menu_hl_color = "#769ff0d0"
menu_text_hl_color = "#9ece6aff"
menu_header_hl_color = "#e0af68ff"
menu_error_hl_color = "#f7768eff"
frame_colors = ["#e0af68ff", "#9ece6aff", "#bb9af7ff", "#f7768eff"]
shadow_color = "#414868d0"
enable_animation = true
```

## Field reference

| Field | Default | What it controls |
| :--- | :--- | :--- |
| `hint_font` | `Andale Mono:12` | Font for hint labels and grid badges |
| `hint_margin_size` | `3` | Padding around hint text; also the hint box corner radius |
| `hint_bg_color` | <span class="swatch" style="background:#769ff0"></span>`#769ff0d0` | Hint box background; default color for uncolored frames; mouse-trail color; left-click ripple fallback |
| `hint_fg_color` | <span class="swatch" style="background:#111726"></span>`#111726ff` | Hint label text |
| `hint_hl_color` | <span class="swatch" style="background:#111726"></span>`#11172620` | Faded color of the already-typed prefix of a hint label |
| `menu_font` | `Andale Mono:20` | Font for menus, notifications, and the dictionary pop-up |
| `menu_margin_size` | `10` | Padding inside the menu panel; also the menu corner radius |
| `menu_bg_color` | <span class="swatch" style="background:#111726"></span>`#111726dd` | Menu background |
| `menu_fg_color` | <span class="swatch" style="background:#a3aed2"></span>`#a3aed2ff` | Menu body text |
| `menu_hl_color` | <span class="swatch" style="background:#769ff0"></span>`#769ff0d0` | Menu key column and typed prefix |
| `menu_text_hl_color` | <span class="swatch" style="background:#9ece6a"></span>`#9ece6aff` | Preview of the selected text in the Text menu |
| `menu_header_hl_color` | <span class="swatch" style="background:#e0af68"></span>`#e0af68ff` | Menu headers, warnings, and the "Multi-selection is now …" notice |
| `menu_error_hl_color` | <span class="swatch" style="background:#f7768e"></span>`#f7768eff` | Error messages |
| `frame_colors` | 4 colors (below) | Frame colors for large elements and click ripples |
| `shadow_color` | <span class="swatch" style="background:#414868"></span>`#414868d0` | Shadow behind hints, grid labels, menus, and notifications |
| `enable_animation` | `true` | Mouse trail, click ripples, and hover/fade animations |

## Colors

Colors are written as hex strings in sRGB:

- `#rrggbb` — opaque.
- `#rrggbbaa` — with alpha, where `aa` is `00` (transparent) to `ff` (opaque).

The `#` is optional in the parser but conventional. The default palette is a
Tokyo Night-inspired scheme: blue hints, amber headers, green selected text,
purple and red accents, and translucent slate shadows.

An invalid color fails config parsing. At startup that means Glyphlow falls back
to the defaults and logs the error; during a live reload the previous config
stays in effect and the error is shown as a notification.

## Fonts

Fonts are written as `"Name"` or `"Name:size"`:

- `"Andale Mono:12"` — family name and point size.
- `"IosevkaTerm Nerd Font Mono:26"` — family name with spaces is fine.
- `"Menlo"` — without `:size`, the system font size is used.

The name must match a font installed on macOS (the same name you would pass to
`NSFont`). An unknown font name fails config parsing with
`Failed to find font with name …`. Nerd Font glyphs in `display` strings render
as long as the chosen font contains them.

## Frame colors

`frame_colors` is a list of colors used for elements whose largest dimension is
at least [`colored_frame_min_size`](/configuration/general#colored-frame-min-size)
(default `200` points). Small elements keep the plain hint background.

Colors are handed out in order, one per large element, wrapping around the list
when there are more large elements than colors. Because the counter advances
before the color is picked, the first large element receives `frame_colors[1]`
and the cycle continues from there — with the default four-color list, the order
is green, purple, red, amber, green, …

The same list colors click ripples when animation is on:

| Click | Ripple color |
| :--- | :--- |
| Right click | `frame_colors[0]` |
| Middle click | `frame_colors[1]` |
| Left click | `hint_bg_color` |

## Animation

`enable_animation = true` (the default) enables:

- a fading triangular trail when the pointer moves for `Hover`, `Move`, grid
  acceptance, and synthetic clicks,
- an expanding ripple at each synthetic click,
- fade transitions on hints and menus.

Set it to `false` for an instant, motion-free overlay (or when recording
demos).

## Examples

### Larger, higher-contrast hints

```toml
[theme]
hint_font = "Andale Mono:16"
hint_bg_color = "#ffcc00f0"
hint_fg_color = "#101010ff"
hint_hl_color = "#10101055"
```

### Compact, monochrome menu

```toml
[theme]
menu_font = "IosevkaTerm Nerd Font Mono:18"
menu_margin_size = 8
menu_bg_color = "#0b1020ee"
menu_fg_color = "#c8d3f5ff"
menu_hl_color = "#82aaffff"
menu_text_hl_color = "#c3e88dff"
menu_header_hl_color = "#ffcb6bff"
menu_error_hl_color = "#ff5370ff"
```

### No animation, fewer frame colors

```toml
[theme]
enable_animation = false
frame_colors = ["#2cb3edff"]
```

See [Default theme](/reference/default-theme) for the full default table with
every value written out.
