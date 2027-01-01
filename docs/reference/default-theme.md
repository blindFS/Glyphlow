---
title: Default theme
description: Every theme field with its default value.
---

# Default theme

These are the values Glyphlow uses when a `[theme]` field is omitted. The palette
is a Tokyo Night-inspired scheme: blue hints, amber headers, green selected
text, purple and red accents.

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

## Values

| Field | Default | Notes |
| :--- | :--- | :--- |
| `hint_font` | `Andale Mono:12` | |
| `hint_margin_size` | `3` | Padding and corner radius |
| `hint_bg_color` | <span class="swatch" style="background:#769ff0"></span>`#769ff0d0` | Hint background, default frame color, trail, left-click ripple |
| `hint_fg_color` | <span class="swatch" style="background:#111726"></span>`#111726ff` | Hint label text |
| `hint_hl_color` | <span class="swatch" style="background:#111726"></span>`#11172620` | Typed prefix fade |
| `menu_font` | `Andale Mono:20` | |
| `menu_margin_size` | `10` | Padding and corner radius |
| `menu_bg_color` | <span class="swatch" style="background:#111726"></span>`#111726dd` | |
| `menu_fg_color` | <span class="swatch" style="background:#a3aed2"></span>`#a3aed2ff` | |
| `menu_hl_color` | <span class="swatch" style="background:#769ff0"></span>`#769ff0d0` | Menu keys and prefix |
| `menu_text_hl_color` | <span class="swatch" style="background:#9ece6a"></span>`#9ece6aff` | Text preview in the Text menu |
| `menu_header_hl_color` | <span class="swatch" style="background:#e0af68"></span>`#e0af68ff` | Headers, warnings, multi-selection notice |
| `menu_error_hl_color` | <span class="swatch" style="background:#f7768e"></span>`#f7768eff` | Errors |
| `frame_colors` | amber, green, purple, red | Large frames and ripples |
| `shadow_color` | <span class="swatch" style="background:#414868"></span>`#414868d0` | Shadows |
| `enable_animation` | `true` | Trails, ripples, fades |

See [Theme](/configuration/theme) for color and font formats, how frame colors
cycle, and examples.

## Default grid

The recursive grid has its own defaults, separate from `[theme]`:

```toml
[grid]
rows = 3
cols = 3
keys = "UIOJKLNM/"
font = "Andale Mono:12"
grid_color = "#c0caf560"
badge_bg_color = "#769ff0d0"
badge_fg_color = "#111726ff"
```

See [Grid](/configuration/grid).

## Default menu entries

The built-in menu rows have their own defaults under `[menu]`, separate from
`[theme]` and `[grid]`. See
[Default menu entries](/reference/default-menu) for the full key and label
table and a copyable default block.
