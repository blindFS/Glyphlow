---
title: Action reference
description: All 26 workflow actions with their TOML syntax, requirements, and behaviour.
---

# Action reference

Actions are the steps inside a workflow's `actions` array. In TOML each action
is either a string (a unit action with no argument) or a single-key inline table
whose key is the action name:

```toml
actions = [
  "Focus",                       # unit action
  { Sleep = 300 },               # number argument
  { Move = [400, 300] },         # two-number tuple
  { Activate = "Clickable" },    # enum string
  { KeyCombo = { keys = "META + C" } },
  { WaitFor = [{ role = "MenuItem", title = "Rewrite" }, 1000] },
]
```

The variant names are case-sensitive and spelled exactly as on this page. For
how actions fit together in practice, see [Action combos](/workflows/combos).

## Quick reference

| Action | TOML form | Needs | Queue effect |
| :--- | :--- | :--- | :--- |
| [`Move`](#move) | `{ Move = [x, y] }` | nothing | continues |
| [`Hover`](#hover) | `"Hover"` | selection frame | continues |
| [`Click`](#click-rightclick-middleclick) | `"Click"` | selection frame or pointer | continues |
| [`RightClick`](#click-rightclick-middleclick) | `"RightClick"` | selection frame or pointer | continues |
| [`MiddleClick`](#click-rightclick-middleclick) | `"MiddleClick"` | selection frame or pointer | continues |
| [`GridMove`](#gridmove-griddrag) | `"GridMove"` | window | waits for grid accept |
| [`GridDrag`](#gridmove-griddrag) | `"GridDrag"` | window | waits for grid accept |
| [`Focus`](#focus) | `"Focus"` | AX element | continues |
| [`Press`](#press) | `"Press"` | AX element | continues |
| [`Select`](#select) | `"Select"` | AX element | continues |
| [`ShowMenu`](#showmenu) | `"ShowMenu"` | AX element | continues |
| [`GoParent`](#goparent) | `"GoParent"` | AX element | continues |
| [`Debug`](#debug) | `"Debug"` | AX element | stops; stays in the element menu |
| [`KeyCombo`](#keycombo-keydown-keyup) | `{ KeyCombo = { keys = "CTRL + C" } }` | nothing | continues |
| [`KeyDown`](#keycombo-keydown-keyup) | `{ KeyDown = { keys = "SHIFT" } }` | nothing | continues (holds keys) |
| [`KeyUp`](#keycombo-keydown-keyup) | `{ KeyUp = { keys = "SHIFT" } }` | nothing | continues (releases keys) |
| [`Sleep`](#sleep) | `{ Sleep = 500 }` | nothing | continues after waiting |
| [`Repeat`](#repeat) | `{ Repeat = [3, ["GridMove", "Click"]] }` | inner actions | depends on inner actions |
| [`GlyphlowMenu`](#glyphlowmenu) | `"GlyphlowMenu"` | optional | stops; opens the menu |
| [`ReadClipboard`](#readclipboard) | `"ReadClipboard"` | nothing | stops; opens the Text menu |
| [`ScreenShot`](#screenshot) | `"ScreenShot"` | optional | continues; announces at the end |
| [`Activate`](#activate) | `{ Activate = "Clickable" }` | nothing | waits for a pick |
| [`SearchFor`](#searchfor) | `{ SearchFor = { role = "Button", title = "OK" } }` | nothing | waits for a pick, or continues on a sole match |
| [`WaitFor`](#waitfor) | `{ WaitFor = [{ … }, 1000] }` | nothing | waits for a pick, or continues on a sole match |
| [`OpenApp`](#openapp) | `{ OpenApp = "com.apple.Safari" }` | nothing | continues |
| [`OpenUrl`](#openurl) | `{ OpenUrl = "https://github.com" }` | nothing | continues |

"AX element" means the selection must have an accessibility element behind it;
a pseudo selection (OCR, clipboard) fails with an error notification and stops
the workflow.

## Pointer and clicking

### `Move`

```toml
{ Move = [x, y] }
```

Moves the pointer to absolute screen coordinates `(x, y)` in accessibility
coordinates (origin at the top-left of the main display). Draws the mouse trail
when animation is enabled. Needs no selection.

```toml
[[workflows]]
display = "Click Top Left"
key = "Q"
starting_role = "Any"
actions = [{ Move = [80, 80] }, "Click"]
```

### `Hover`

```toml
"Hover"
```

Moves the pointer to the centre of the selection's frame with the trail. Works
with any selection that has a frame, including pseudo selections.

### `Click`, `RightClick`, `MiddleClick`

```toml
"Click"
"RightClick"
"MiddleClick"
```

Clicks at the centre of the selection's frame. When nothing is selected, the
click lands wherever the pointer currently is; if the pointer position cannot be
read, an error is shown and the workflow stops.

- Sticky click modifiers active from hint picking or the grid are held around
  the click and then reset.
- `Click` uses the active click button (left by default; right if `Tab` was
  toggled), while `RightClick` and `MiddleClick` always use the right and
  middle button respectively.
- Each click draws a ripple when animation is enabled.

`Click` is how grid workflows click where the grid settled, and how a
`Move` + `Click` sequence clicks an absolute coordinate.

### `GridMove`, `GridDrag`

```toml
"GridMove"
"GridDrag"
```

Open the [recursive grid](/configuration/grid) over the selected window (or the
focused window when the selection is not a window) and pause the workflow.

- Type cell keys to narrow the region; `Enter` accepts.
- On accept, a pseudo selection is placed at the resulting point: the pointer's
  current position at depth zero, or the centre of the narrowed cell otherwise.
- `GridMove` moves the pointer there. `GridDrag` drags from the current pointer
  position to that point with the active click modifiers and button.
- The queue resumes with the pseudo selection in place, so a following `Click`
  or `Hover` acts at the grid point.
- `Esc` cancels the grid and ends the workflow.

## Element actions

### `Focus`

```toml
"Focus"
```

Sets `AXFocused` on the selected element, giving it keyboard focus. Requires an
AX element.

### `Press`

```toml
"Press"
```

Focuses the element and presses it:

- For Electron-like apps, `Cell` elements, or when sticky click modifiers are
  active, Glyphlow sends a synthetic click at the element's centre with the
  active modifiers and button instead of an accessibility press (an accessibility
  press cannot carry modifiers).
- Otherwise it calls `AXPress`. If that fails with a real error, it falls back
  to a synthetic left click; "cannot complete" and "attribute unsupported"
  errors are treated as false alarms and not retried.

Requires an AX element.

### `Select`

```toml
"Select"
```

Sets the element's selected text range to cover the selection's text context:
location is the piece's offset into the source element (zero for whole
elements), length is the context's length in UTF-16 units.

The aliases `"SelectAll"` and `"SelectTextPiece"` are accepted for older
configs; `"Select"` is the canonical spelling and what Glyphlow writes when it
saves a config. Requires an AX element.

```toml
# Select the whole field, then open the context menu on it
actions = ["Focus", "Select", "ShowMenu"]
```

### `ShowMenu`

```toml
"ShowMenu"
```

Opens the element's context menu. For Electron-like apps this is a synthetic
right click at the element's centre; otherwise it calls `AXShowMenu` and falls
back to a right click on a real error. Requires an AX element.

The menu is a separate window; combine with [`WaitFor`](#waitfor) to pick an item
from it.

### `GoParent`

```toml
"GoParent"
```

Replaces the selection with the element's accessibility parent (role `Generic`)
and sets the internal target to `ChildElement`, so a later `Enter` in filtering
drills into children rather than re-traversing. Does nothing if the element has
no parent. Requires an AX element.

### `Debug`

```toml
"Debug"
```

Shows a debug notification with the element's `App Bundle ID`, `Role`, optional
`Subrole`, `Pos`, `Size`, `Children num`, `Title`, `Label`, `Description`, and
`Value`, plus the current `Mouse Pos`. Glyphlow stays in the element-menu state
while the notification clears after five seconds, so menu keys keep working —
you can step to the parent with `GoParent` + `GlyphlowMenu` and run `Debug`
again. The workflow stops here (the rest of the queue is discarded), like
`GlyphlowMenu`.

Requires an AX element.

## Keyboard

### `KeyCombo`, `KeyDown`, `KeyUp`

```toml
{ KeyCombo = { keys = "CTRL + C" } }
{ KeyDown = { keys = "SHIFT" } }
{ KeyUp = { keys = "SHIFT" } }
```

Synthesize key events using the [key binding grammar](/configuration/keys#key-binding-names):
`A`–`Z` and `ALT`, `CTRL`, `META`, `SHIFT`, `SPACE` joined with ` + `. Digits
and punctuation are not valid inside these bindings.

| Action | Behaviour |
| :--- | :--- |
| `KeyCombo` | Presses each key in listed order with a 20 ms pause, then releases them in reverse. |
| `KeyDown` | Presses each key and keeps it held. Held keys are remembered across the workflow. |
| `KeyUp` | Releases the listed keys (in reverse order) and forgets them. |

Simulated keys are marked so Glyphlow's own event tap does not read them back as
user input. Any keys still held when the workflow ends — normally, by `Stop`, or
by deactivation — are released newest first.

```toml
# Cmd-click the picked element: hold Cmd, click, release
actions = [
  { KeyDown = { keys = "META" } },
  "Click",
  { KeyUp = { keys = "META" } },
]
```

```toml
# Select all and copy inside the focused field
actions = [
  "Focus",
  { KeyCombo = { keys = "META + A" } },
  { KeyCombo = { keys = "META + C" } },
]
```

## Waiting and flow

### `Sleep`

```toml
{ Sleep = 500 }
```

Sleeps for the given number of milliseconds, pumping the main run loop while
waiting so that app launches and UI updates can complete. Always continues.
Typical uses: give an app time to activate after `OpenApp`, or pace a repeated
action.

### `Repeat`

```toml
{ Repeat = [count, [inner, actions, ...]] }
```

Runs the inner action list `count` times in order.

- If an inner action pauses the workflow (a picker or the grid), the remaining
  inner steps and a `Repeat` with the remaining rounds are placed after whatever
  the paused action queued. When the interaction finishes, the loop resumes
  where it left off.
- A `Stop` inside the loop stops everything.
- A `Finish` inside the loop does not announce early; only the final action of
  the whole workflow decides the closing notification.
- An empty inner list simply runs `count` no-op rounds.

```toml
# Click repeatedly with the grid until you press Esc
actions = [{ Repeat = [99, ["GridMove", "Click"]] }]
```

```toml
# Repeated hint-press loop with a one-second pause between rounds
actions = [{ Repeat = [99, [{ Activate = "Clickable" }, { Sleep = 1000 }]] }]
```

### `GlyphlowMenu`

```toml
"GlyphlowMenu"
```

Opens the normal Glyphlow menu for the current selection (Text, Image, Scroll,
or Dashboard), or the dashboard if nothing is selected, then **stops** the
workflow — the rest of the queue is discarded. Useful as the final step of a
workflow that just selected something and wants to hand over to the menu.

### `ReadClipboard`

```toml
"ReadClipboard"
```

Reads text from the clipboard. If there is text, it becomes a pseudo selection
and the **Text menu** opens for it; the workflow stops here (the rest of the
queue is discarded). If the clipboard holds no text, a warning is shown and the
overlay closes.

### `ScreenShot`

```toml
"ScreenShot"
```

Clears the overlay, waits 50 ms so the cleared state reaches the display, takes
a screenshot of the selection's frame (or the whole focused window when nothing
is selected), and puts the image on the clipboard. If the screenshot is the last
effective step, the closing notification reads "Screenshot copied to
clipboard."; otherwise the queue continues. Failure shows an error and stops.

## Picking targets

### `Activate`

```toml
{ Activate = "Clickable" }
```

Opens the regular target picker and pauses the workflow until you pick a hint.
The argument is one of the target kinds:

| Target | Finds | After picking |
| :--- | :--- | :--- |
| `"Clickable"` | Buttons, links, menu items, check boxes, cells, clickable images, clickable groups, text fields | Presses the element (with sticky modifiers), then continues the queue |
| `"Text"` | Static text, headings, link text, non-empty text fields, button/menu-item/check-box labels | Selects the text and opens the Text menu |
| `"Image"` | Images | Selects the image and opens the Image menu |
| `"ImageOCR"` | Images, plus leaf groups; falls back to the whole window if none are found | Runs OCR on the picked region |
| `"Editable"` | Text fields, text areas, combo boxes | Focuses the field and continues the queue |
| `"Edit"` | Same elements as `Editable` | Opens the picked field's text in the external editor |
| `"ChildElement"` | The raw element tree, including duplicates and elements normal targets skip (Element Explorer) | Drills into the element's children |
| `"Scrollable"` | Scroll bars; falls back to synthetic wheel scrolling on the window | Selects the bar and opens the Scroll menu |

If the traversal finds nothing (apart from the `ImageOCR` and `Scrollable`
fallbacks noted above), Glyphlow shows "No relevant UI elements found." and the
workflow stops. Even a single match is still shown as one hint to type, which is
what makes the repeated `Activate` loop work.

```toml
# Pick a clickable element and press it
actions = [{ Activate = "Clickable" }]
```

## Searching for a custom target

### `SearchFor`

```toml
{ SearchFor = { role = "MenuItem", title = "Rewrite" } }
```

Searches the focused app's entire accessibility tree for an element matching a
[`CustomTarget`](/workflows/custom-targets) and continues with whatever it finds:

- **Exactly one match:** selected automatically; the queue continues.
- **Several matches:** hints are drawn and the workflow pauses until you pick
  one.
- **No match:** "No relevant UI elements found." is shown and the workflow
  stops.
- **Invalid regex:** an error names the bad pattern and the workflow stops.

The search is app-wide (starting from the application element, with the loosest
visibility check), so menu windows opened by `ShowMenu` are included.

### `WaitFor`

```toml
{ WaitFor = [{ role = "MenuItem", title = "Rewrite" }, 1000] }
```

Like `SearchFor`, but polls until the target appears or the timeout (in
milliseconds, the second element of the tuple) expires:

1. Wait 100 ms first.
2. Refresh the focused window and traverse the app for the target.
3. If nothing matched, wait 300 ms and repeat until the deadline.
4. On timeout, show "WaitFor timed out after N ms." and stop the workflow.

The first traversal that finds something leaves its hints drawn (or takes the
sole match), exactly like `SearchFor`.

```toml
# Open the context menu and press the "Copy Image" item when it appears
actions = [
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Copy Image$" }, 1000] },
  "Press",
]
```

See [Finding targets](/workflows/custom-targets) for every field of a custom
target and many examples.

## System

### `OpenApp`

```toml
{ OpenApp = "com.apple.Safari" }
```

Asks `NSWorkspace` to open the app with the given bundle id, activating it if it
is already running. The call returns once the request is handed off; the app
itself activates asynchronously, so follow it with a `Sleep` or a `WaitFor` if
the next step depends on the app being frontmost. An unknown bundle id shows
"No app with bundle id `…`" and stops. Needs no selection.

```toml
[[workflows]]
display = "Safari"
key = "A"
starting_role = "Any"
actions = [{ OpenApp = "com.apple.Safari" }]
```

### `OpenUrl`

```toml
{ OpenUrl = "https://github.com" }
```

Opens a URL with the system's default handler. The string is trimmed and must
be a single token. Normalization:

- Anything with `://` after a scheme, or starting with `mailto:`, `tel:`, or
  `sms:`, is used as written.
- Otherwise it is treated as a bare host (`example.com`, `localhost:3000`,
  `example.com/path?q=1`) and gets `https://` prepended — as long as it has no
  `@`, and either is `localhost` or contains a dot without leading/trailing
  dots.
- Anything else fails with "Not a URL `…`"; an unparseable URL or missing
  handler also shows an error. Failure stops the workflow.

```toml
[[workflows]]
display = "Open GitHub"
key = "H"
starting_role = "Any"
actions = [{ OpenUrl = "https://github.com" }]
```

```toml
# mailto: and bare hosts work too
actions = [
  { OpenUrl = "mailto:me@example.com" },
  { OpenUrl = "example.com/docs" },
]
```
