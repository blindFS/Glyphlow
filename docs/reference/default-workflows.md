---
title: Default workflows
description: The eight built-in workflows with their keys, roles, and exact action lists.
---

# Default workflows

Glyphlow ships with eight built-in workflows. They are used when `config.toml`
contains no `[[workflows]]` tables at all; the moment you define one, the whole
list is replaced. To keep a default alongside your own workflows, copy its block
from this page.

| Name | Key | Role | Steps | What it does |
| :--- | :--- | :--- | :--- | :--- |
| ProofRead | `PR` | `TextField` | 5 | Focuses the field, selects its text, opens the context menu, waits for "Proofread", presses it |
| Copy | `C` | `Image` | 3 | Opens the image context menu, waits for "Copy Image", presses it |
| Copy Link | `L` | `Image` | 3 | Opens the image context menu, waits for "Copy Image Address", presses it |
| Press | `[` | `Generic` | 1 | Presses the selected element |
| Menu | `]` | `Generic` | 3 | Opens the context menu, waits for any item, presses the one you pick |
| Grid Click | `G` | `Window` | 2 | Opens the recursive grid and clicks the accepted cell |
| ScreenShot | `R` | `Any` | 1 | Screenshots the selection (or focused window) to the clipboard |
| Read Clipboard | `C` | `Window` | 1 | Puts clipboard text into the Text menu |

The built-in `display` strings include a leading Nerd Font icon (not reproduced
below so the TOML stays portable). The names shown are what
`glyphlow-cli workflow run` matches, for example
`glyphlow-cli workflow run proof` or `glyphlow-cli workflow run clipboard`.

## Why two workflows share `C`

`Copy` requires an `Image` selection and appears in the **Image** menu;
`Read Clipboard` requires a `Window` selection and appears in the **Dashboard**
when nothing is picked. The two roles are never satisfied at the same time, so
only one of them is ever listed and the shared key never collides. This is a
useful pattern for keeping keys short: reuse a key across workflows whose
`starting_role`s are mutually exclusive.

## Copyable definitions

```toml
[[workflows]]
display = "ProofRead"
key = "PR"
starting_role = "TextField"
actions = [
  "Focus",
  "Select",
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Proofread" }, 1000] },
  "Press",
]

[[workflows]]
display = "Copy"
key = "C"
starting_role = "Image"
actions = [
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Copy Image$" }, 1000] },
  "Press",
]

[[workflows]]
display = "Copy Link"
key = "L"
starting_role = "Image"
actions = [
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Copy Image Address" }, 1000] },
  "Press",
]

[[workflows]]
display = "Press [Left Click]"
key = "["
starting_role = "Generic"
actions = ["Press"]

[[workflows]]
display = "Menu [Right Click]"
key = "]"
starting_role = "Generic"
actions = [
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = ".+" }, 1000] },
  "Press",
]

[[workflows]]
display = "Grid Click"
key = "G"
starting_role = "Window"
actions = ["GridMove", "Click"]

[[workflows]]
display = "ScreenShot"
key = "R"
starting_role = "Any"
actions = ["ScreenShot"]

[[workflows]]
display = "Read Clipboard"
key = "C"
starting_role = "Window"
actions = ["ReadClipboard"]
```

## Notes

- **`Copy` vs `Copy Link`:** the `$` anchor in `Copy Image$` keeps "Copy Image"
  from also matching "Copy Image Address". Without it, the longer menu item
  could match instead.
- **`Menu`:** `title = ".+"` matches every menu item with a non-empty title.
  With several matches, hints are drawn over the menu and you pick one.
- **`Grid Click`:** the grid covers the focused window. `Enter` at depth zero
  clicks at the pointer's current position.
- **`ScreenShot`:** needs no selection; with nothing selected it captures the
  focused window.
- **Not a default:** the README demo shows an older `9` "99 Hint Press"
  workflow (`{ Repeat = [99, [{ Activate = "Clickable" }, { Sleep = 1000 }]] }`).
  It is a nice example, not one of the eight defaults — see the
  [Cookbook](/workflows/examples#repeated-hint-picking) if you want it.
