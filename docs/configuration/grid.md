---
title: Grid
description: Configure the recursive grid used by GridMove, GridDrag, and the default Grid Click workflow.
---

# Grid

The recursive grid divides a window (or any rectangle) into cells labelled with
keys. Typing a label narrows the region to that cell and draws a new grid inside
it, so two or three keystrokes reach any pixel. It is used by the workflow
actions [`GridMove`](/workflows/actions#gridmove-griddrag) and
[`GridDrag`](/workflows/actions#gridmove-griddrag), and by the default
`G` Grid Click workflow.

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

## Field reference

| Field | Default | Meaning |
| :--- | :--- | :--- |
| `rows` | `3` | Number of rows per level |
| `cols` | `3` | Number of columns per level |
| `keys` | `"UIOJKLNM/"` | Cell labels in reading order (left to right, top to bottom) |
| `font` | `Andale Mono:12` | Font for the badge labels |
| `grid_color` | `#c0caf560` | Grid line color |
| `badge_bg_color` | `#769ff0d0` | Label badge background |
| `badge_fg_color` | `#111726ff` | Label badge text |

`font`, `grid_color`, `badge_bg_color`, and `badge_fg_color` accept the same
formats as the [theme](/configuration/theme#colors): `"Name"` or `"Name:size"`
for fonts, `#rrggbb` or `#rrggbbaa` for colors.

## Labels

`keys` is sanitized like `hint_keys` — upper-cased, de-duplicated, restricted to
typable characters — with one difference: `/` **is** allowed, because the grid
has no text search to reserve it for.

The default labels form a home-row block that reads like a 3×3 grid:

```text
U  I  O
J  K  L
N  M  /
```

Each character labels one cell, in reading order. A key that labels no cell is
ignored while the grid is open.

## Sizing and trimming

One key addresses one cell, so `rows × cols` cannot exceed the number of keys in
`keys`. When it would, the grid is trimmed rather than rejected:

- `rows` and `cols` are each raised to at least `1` (a `0` behaves like `1`).
- `rows` is capped at the number of keys.
- `cols` becomes `floor(keys / rows)`, at least `1`.

A warning is logged when trimming happens. With the default 9 keys:

| Configured | Drawn as |
| :--- | :--- |
| `3 × 3` | `3 × 3` |
| `4 × 4` | `4 × 2` |
| `1 × 20` | `1 × 9` |
| `5 × 5` | `5 × 1` |
| `0 × 0` | `1 × 1` |

To get a 4×4 grid you must supply at least 16 keys:

```toml
[grid]
rows = 4
cols = 4
keys = "QWERASDFZXCV1234"
```

## Using the grid

While the grid is open:

- Type a cell key to narrow the region to that cell and redraw the grid inside
  it. Repeat for as many levels as you like.
- `Enter` accepts the current cell. At depth zero the pointer's current position
  is used; deeper down the pointer moves to the cell's centre. For `GridDrag`,
  Glyphlow drags from the current pointer position to that target.
- `Backspace` widens back to the previous level.
- `Esc` cancels the grid and ends the workflow.
- Tap `Shift`, `Ctrl`, `Alt`, or `Cmd` to toggle sticky click modifiers for the
  click or drag, and `Tab` to switch between left and right button. The same
  notice as in hint picking shows the current state.

After `Enter`, the rest of the workflow runs with a temporary selection at the
grid point, so a following `Click`, `RightClick`, `MiddleClick`, or `Hover` acts
there. That is how `["GridMove", "Click"]` clicks without moving the real
selection.

The region the first level covers is the selected window when the selection is
a window, and the focused window otherwise.
