---
title: Per-app overrides
description: Tune thresholds, scrolling, and visibility checking for individual apps by bundle id.
---

# Per-app overrides

Accessibility trees differ wildly between apps. A threshold that works in
Finder may miss elements in Safari or flood hints in Discord. Per-app overrides
let you tune a handful of detection and scrolling settings for one app without
changing the global defaults.

```toml
[apps."com.apple.Safari"]
visibility_checking_level = "Strict"
scroll_distance = 0.1

[apps."com.hnc.Discord"]
hide_covered_elements = false
element_min_width = 10
element_min_height = 10
```

## Finding a bundle id

Bundle ids contain dots, so quote them as table keys. To look one up:

```bash
osascript -e 'id of app "Safari"'
```

You can also see the bundle id Glyphlow detected in the Element Explorer or a
`Debug` action, which prints `App Bundle ID`.

## Overridable fields

Only fields the engine re-reads at runtime can be overridden:

| Field | Type | Default | Effect |
| :--- | :--- | :--- | :--- |
| `scroll_distance` | float | `0.05` | Scroll step for the Scroll menu |
| `hide_covered_elements` | bool | `true` | Fade hints covered by other elements |
| `element_min_width` | integer | `15` | Minimum element width |
| `element_min_height` | integer | `15` | Minimum element height |
| `image_min_size` | integer | `20` | Minimum image width/height |
| `colored_frame_min_size` | integer | `200` | Size from which frames get colored |
| `visibility_checking_level` | enum | `"Loose"` | `"Loosest"`, `"Loose"`, `"Medium"`, `"Strict"` |

Every field is optional: anything omitted keeps the global value. Fields not in
this list (theme, `menu`, workflows, `hint_keys`, `grid`, `ocr_languages`,
`dictionaries`, `electron_initial_wait_ms`, `hide_scrolling_menu`) cannot be set
per app and are ignored if present.

See [General options](/configuration/general) for the meaning of each field.

## How overrides apply

- The active app is the bundle id of the focused window Glyphlow last resolved.
- When the focused app changes, Glyphlow first restores the global values it
  displaced for the previous app, then applies the new app's table.
- Overrides affect the next traversal and the live Scroll menu. Changing the
  config file while an app is focused re-applies that app's override on top of
  the new global values.
- Switching to an app with no table reverts everything to global values.

## Examples

**Strict visibility in a browser, looser in a chat app**

```toml
# Safari's web content has deep nested groups; Strict drops clipped nodes
[apps."com.apple.Safari"]
visibility_checking_level = "Strict"

# Discord's Electron tree reports overlapping nodes; keep them all visible
[apps."com.hnc.Discord"]
hide_covered_elements = false
visibility_checking_level = "Loose"
```

**Smaller elements and a longer scroll step in a dense app**

```toml
[apps."com.tinyspeck.slackmacgap"]
element_min_width = 12
element_min_height = 12
scroll_distance = 0.12
```

**Hide tiny icons in an image-heavy app**

```toml
[apps."com.apple.Photos"]
image_min_size = 48
colored_frame_min_size = 120
```
