---
title: Action combos
description: Useful combinations of workflow actions for context menus, writing tools, grids, picker loops, custom targets, app launches, and hand-offs.
---

# Action combos

Most useful workflows are not single actions. They are a few primitives arranged
in a fixed order: open a menu, wait for an item, press it; focus a field, select
its text, then act. This page collects the combinations that come up again and
again, what each one is for, and the smallest TOML that does it.

For what each action does on its own, see the [Action reference](/workflows/actions).
For complete pasteable workflows built from these combos, see the
[Cookbook](/workflows/examples).

## At a glance

| Goal | Combo | Why it works |
| :--- | :--- | :--- |
| Press a known context-menu item | `ShowMenu` → `WaitFor` → `Press` | the menu is a separate window; `WaitFor` searches app-wide |
| Pick any context-menu item | `ShowMenu` → `WaitFor` (many matches) → `Press` | several matches draw hints and pause for a pick |
| Run a writing tool on a field | `Focus` → `Select` → `ShowMenu` → `WaitFor` → `Press` | focus and select all, then press the menu item |
| Replace a shortcut on a field | `Focus` → `KeyCombo` | synthesizes `⌘A`, `⌘C`, … without a menu |
| Modifier-click a picked element | `KeyDown` → `Click` → `KeyUp` | holds the modifier around the synthetic click |
| Click with the grid | `GridMove` → `Click` | accepting the grid leaves a pseudo selection at the point |
| Click repeatedly with the grid | `Repeat` → `GridMove` → `Click` | each round reopens the grid; `Esc` stops it |
| Move to a start point, then drag | `GridMove` → `GridDrag` | first accept moves the pointer, second accept drags to it |
| Press picked elements in a loop | `Repeat` → `Activate("Clickable")` → `Sleep` | one picker per round, paced by `Sleep` |
| Open an app, then pick from it | `OpenApp` → `Sleep` → `Activate` | `Sleep` gives the app time to become frontmost |
| Open an app, then press a control | `OpenApp` → `WaitFor` → `Press` | `WaitFor` polls until the control appears |
| Hover something, then press its button | `SearchFor` → `Hover` → `SearchFor` → `Press` | hover reveals the button the second search finds |
| Confirm a dialog | `WaitFor` → `Press` | waits for an `OK`/`Save` button, then presses it |
| Inspect a menu item | `ShowMenu` → `WaitFor` → `Debug` | shows the picked item's title, role, and actions |
| Walk up the tree, then open the menu | `GoParent` → `GlyphlowMenu` | re-targets the parent and hands over to its menu |
| Hand a selection to the Text menu | `Focus` → `Select` → `GlyphlowMenu` | text actions, editor, and Copy apply to the field |
| Click an absolute point | `Move` → `Click` | no selection needed; `Click` uses the pointer position |
| Screenshot a region or window | `ScreenShot` | terminal, or announces when nothing follows |
| Bring clipboard text into the Text menu | `ReadClipboard` | terminal; opens the Text menu for the clipboard |

## Context menus

`ShowMenu` opens the context menu of the selected element. The menu belongs to a
separate window, which is why the next step is a `WaitFor` rather than a
`SearchFor`: it polls the whole app until the item exists, then `Press` presses
the sole match.

```toml
[[workflows]]
display = "Rewrite"
key = "R"
starting_role = "TextField"
actions = [
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Rewrite" }, 1000] },
  "Press",
]
```

**Fixed item vs. any item.** Anchor the title with `$` when one item's name is a
prefix of another (`"Copy Image$"` does not match "Copy Image Address"). When
you do not know or do not care which item, match every titled item and let the
hints pick:

```toml
actions = [
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = ".+" }, 1000] },
  "Press",
]
```

That is the default `]` Menu workflow. Add `action = "AXPress"` to the target to
skip separators and disabled decorations. For the `Image` role, the same combo
copies an image or its link with a single keystroke.

## Writing tools on editable text

Apple Intelligence's Rewrite and Proofread live in the context menu of editable
text. The five-step form makes sure they apply to the whole field:

```toml
[[workflows]]
display = "ProofRead"
key = "AO"
starting_role = "TextField"
actions = [
  "Focus",                                                     # keyboard focus
  "Select",                                                    # select the whole value
  "ShowMenu",                                                  # open the context menu
  { WaitFor = [{ role = "MenuItem", title = "Proofread" }, 1000] },
  "Press",                                                     # press the menu item
]
```

`Focus` and `Select` are also useful on their own: `Focus` → `KeyCombo` replaces
a shortcut that only works in a focused field, and `Focus` → `Select` →
`GlyphlowMenu` hands the whole value to the Text menu without opening a context
menu.

`"Select"` accepts the older aliases `"SelectAll"` and `"SelectTextPiece"`.

## Modifier clicks

A plain `Click` on a picked element is a left click with any sticky modifiers
toggled while picking. When the modifier has to stay held across several steps,
or around something other than `Click`, wrap the action:

```toml
actions = [
  { KeyDown = { keys = "META" } },
  "Click",
  { KeyUp = { keys = "META" } },
]
```

- `KeyDown` records the keys; `KeyUp` releases them. Keys still held when the
  workflow ends are released newest first, so nothing stays stuck.
- The same wrapper works around `Press`, `ShowMenu`, or `GridDrag`: the keys
  stay held for the whole sequence. Sticky modifiers toggled while picking are
  the lighter alternative, and `Press` turns those into a synthetic click
  because an accessibility press cannot carry them.
- While picking hints or using the grid, tapping `Shift`, `Ctrl`, `Alt`, or
  `Cmd` toggles that modifier without a workflow at all, and `Tab` switches the
  click to the right button.

## Grid combos

`GridMove` and `GridDrag` open the recursive grid and pause the workflow until
you accept a cell. On accept they leave a **pseudo selection** at the grid point,
so the next action acts there.

**Click once** — the default `G` Grid Click:

```toml
actions = ["GridMove", "Click"]
```

**Click in a loop** — each round reopens the grid until you press `Esc`:

```toml
actions = [{ Repeat = [99, ["GridMove", "Click", { Sleep = 100 }]] }]
```

The short `Sleep` gives the app time to react before the grid reappears.

**Drag between two grid points** — `GridMove` first moves the pointer to a start
point; `GridDrag` then drags from that point to a second grid point:

```toml
actions = ["GridMove", "GridDrag"]
```

**Right- or middle-click at a grid point** — replace `Click` with `RightClick` or
`MiddleClick`. Sticky modifiers and the active button (`Tab`) also apply to
`Click` after the grid.

**Park the pointer** — `["GridMove", "Hover"]` moves the pointer to the accepted
point without clicking, which is handy for revealing hover controls.

## Picker loops and field shortcuts

`Activate` opens the regular target picker and waits for a hint — even when only
one element matches, which is what makes loops work:

```toml
actions = [{ Repeat = [99, [{ Activate = "Clickable" }, { Sleep = 1000 }]] }]
```

Each round picks a clickable element, presses it, waits a second, and opens the
picker again. `Esc` during a picker ends the loop.

`Activate` also composes with keyboard actions. For example, pick any editable
field and copy its contents without opening a menu:

```toml
actions = [
  { Activate = "Editable" },
  { KeyCombo = { keys = "META + A" } },
  { KeyCombo = { keys = "META + C" } },
]
```

`Activate("Editable")` focuses the field and continues the queue; the two
`KeyCombo`s then select everything and copy it. Swap the second `KeyCombo` for
`{ KeyCombo = { keys = "META + V" } }` to paste into a picked field instead.

## Search, wait, and act

`SearchFor` and `WaitFor` find an element by description, then continue with it
as the selection. One match is taken automatically; several become hints; none
stops the workflow.

**Confirm a dialog** — works from `starting_role = "Any"`:

```toml
actions = [
  { WaitFor = [{ role = "Button", title = "^(OK|Save)$" }, 3000] },
  "Press",
]
```

**Hover a notification, then press its Close button** — two searches in one
workflow, with `Hover` revealing the button the first search cannot see:

```toml
[[workflows]]
display = "Clear System Notification"
key = "NC"
starting_role = "Any"
valid_app_ids = ["com.apple.notificationcenterui"]
actions = [
  { SearchFor = { role = "Group", subrole = "Banner | Alert" } },
  "Hover",
  { SearchFor = { description = "Close", role = "Button" } },
  "Press",
]
```

The first `SearchFor` selects the banner (or draws hints when several
notifications are showing), `Hover` moves the pointer over it so the Close
button appears, and the second `SearchFor` finds that button and `Press`
dismisses it.

**Inspect what a search found** — replace `"Press"` with `"Debug"` to see the
matched element's title, label, description, role, and actions. This is the
quickest way to learn the exact `title` or `description` to match on.

**Pick from many matches** — a search that matches several elements turns into a
picker:

```toml
actions = [
  { SearchFor = { role = "Button", label = "(?i)close|dismiss" } },
  "Press",
]
```

## Launching apps and URLs

`OpenApp` and `OpenUrl` return as soon as the request is handed to the system;
the app or page may still be opening. Two ways to continue from there:

**Wait for a specific control** — `WaitFor` refreshes the front window on every
poll, so it doubles as "wait until the app is frontmost and its UI is ready":

```toml
[[workflows]]
display = "Shadowrocket Toggle"
key = "AS"
starting_role = "Any"
actions = [
  { OpenApp = "com.liguangming.Shadowrocket" },
  { WaitFor = [{ role = "CheckBox", subrole = "Switch" }, 1000] },
  "Press",
]
```

**Wait a fixed time, then pick** — when you do not know what to wait for:

```toml
actions = [
  { OpenApp = "com.apple.Safari" },
  { Sleep = 800 },
  { Activate = "Clickable" },
]
```

**Open a URL** — `OpenUrl` takes a full URL, `mailto:`, `tel:`, `sms:`, or a
bare host such as `example.com/docs`, which gets `https://` prepended. Pair it
with `WaitFor` when the next step needs the page or app it opens.

## Tree walking and inspection

**Re-target the parent element** — `GoParent` replaces the selection with the
element's accessibility parent and switches the target to `ChildElement`, so the
next menu is for the parent:

```toml
[[workflows]]
display = "Select Parent"
key = "ZP"
starting_role = "Generic"
actions = ["GoParent", "GlyphlowMenu"]
```

Use `["GoParent", "Debug"]` instead to print the parent's attributes, or chain
`GoParent` steps to climb several levels. `Debug` keeps Glyphlow in the
element-menu state, so you can also step parents and re-run it key by key. For
raw trees, the `E` target (`ChildElement`, the Element Explorer) is the
interactive alternative.

**Inspect before building** — `"Debug"` on any picked element prints its role,
subrole, title, label, description, value, position, and size. Put a workflow
like this behind a key you will remember:

```toml
[[workflows]]
display = "Debug"
key = "ZD"
starting_role = "Generic"
actions = ["Debug"]
```

## Hand-offs and terminal steps

Some actions end the workflow on purpose; they belong last.

- **`GlyphlowMenu`** opens the normal menu for the current selection (Text,
  Image, Scroll, or Dashboard) and discards the rest of the queue.
- **`ReadClipboard`** turns clipboard text into a pseudo selection and opens the
  Text menu; with no text on the clipboard it warns and closes.
- **`Debug`** shows its notification, stops the workflow, and leaves the
  element menu active so you can keep inspecting key by key.
- **`ScreenShot`** continues the queue; its "Screenshot copied to clipboard."
  message is announced only if nothing runs after it.

```toml
# Bring clipboard text into the Text menu, ready for a text action or Copy
[[workflows]]
display = "Read Clipboard"
key = "C"
starting_role = "Window"
actions = ["ReadClipboard"]
```

```toml
# Hand a picked text field's full contents to the Text menu
[[workflows]]
display = "Act on Text"
key = "V"
starting_role = "TextField"
actions = ["Focus", "Select", "GlyphlowMenu"]
```

## Key layout with prefix chords

Because menu keys resolve by prefix, the first character can act as a group
name: typing `A` filters the menu to rows whose key starts with `A`, and the
second key runs one. This keeps a large config easy to remember.

| Prefix | Group | Example keys |
| :--- | :--- | :--- |
| `A` | Apple Intelligence / app toggles | `AO` ProofRead, `AR` Rewrite, `AS` Shadowrocket Toggle |
| `G` | Grid | `GC` Grid Click, `GD` Grid Drag |
| `Z` | Inspect and tree | `ZD` Debug, `ZP` Select Parent |
| `N` | Notifications | `NC` Clear System Notification |

Rules to keep in mind:

- The prefix letter must not itself be an exact row in the same menu — a
  built-in (see [`menu`](/configuration/keys#built-in-menu-entries)), a
  text action, the editor, or an earlier workflow. If it is, that row fires
  immediately and the longer keys can never be typed.
- Workflows are only offered when their `starting_role` and `valid_app_ids`
  match the current selection and app, so the same single-letter key can be
  reused by workflows that never appear in the same menu (for example `C` for
  Copy on an image and Read Clipboard on a window).
- `glyphlow-cli workflow list` prints every workflow's key, role, and apps; a
  shadowed key is logged at debug level when the menu is drawn.

See [Menu keys and chords](/configuration/keys#menu-keys-and-chords) for the
full resolution rules.

## Limits to design around

| Situation | What happens | Do instead |
| :--- | :--- | :--- |
| An action follows `GlyphlowMenu`, `ReadClipboard`, or `Debug` | It never runs — those steps stop the queue | Put them last |
| `Activate` finds a single match | Still shows one hint and waits | Use `SearchFor` / `WaitFor` when a sole match should be taken automatically |
| `GridMove` / `GridDrag` with a non-window element selected | The focused window is used as the grid region | Use `starting_role = "Window"` |
| `SearchFor` / `WaitFor` for an element in another app | Only the focused application is searched | Bring the app to the front first (`OpenApp`, or switch to it) |
| `Sleep` before an element exists | Blocks the queue and may still be too short | Prefer `WaitFor` with a generous timeout |
| A `Repeat` loop never meets its end | Runs `count` times | Press `Esc` to stop a picker or grid and end the workflow |
| `SearchFor` right after `OpenApp` | Searches the old front app | Use `WaitFor`, which refreshes the front window on each poll |
