---
title: Cookbook
description: Ready-to-paste workflows for writing tools, grids, hint loops, apps, URLs, dialogs, and app-specific actions.
---

# Cookbook

Every recipe on this page is a complete `[[workflows]]` block you can paste into
`config.toml`.

::: warning Replacing the defaults
Defining any `[[workflows]]` replaces the eight built-in workflows entirely. If
you want to keep some defaults, copy their definitions from
[Default workflows](/reference/default-workflows) into the same file. Keys used
here avoid the built-in menu keys (`T P S I M E O` in the dashboard, `C D S` in
the Text menu, `O` in the Image menu).
:::

## Writing tools

Apple Intelligence's writing tools live in the context menu of editable text.
The pattern is always: focus the field, select its contents, open the context
menu, wait for the item, press it.

```toml
[[workflows]]
display = "Rewrite"
key = "R"
starting_role = "TextField"
actions = [
  "Focus",
  "Select",
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Rewrite" }, 1000] },
  "Press",
]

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
```

If your system language uses different menu titles, inspect them with
[this recipe](/workflows/debugging#inspecting-a-menu-item) and adjust the regex.

## Grid workflows

**Click once with the grid** (the built-in default):

```toml
[[workflows]]
display = "Grid Click"
key = "G"
starting_role = "Window"
actions = ["GridMove", "Click"]
```

**Keep clicking with the grid until `Esc`** — each round opens the grid again:

```toml
[[workflows]]
display = "Grid Click Loop"
key = "Q"
starting_role = "Window"
actions = [{ Repeat = [99, ["GridMove", "Click"]] }]
```

**Drag and drop with the grid** — `GridDrag` drags from the pointer's current
position to the cell you accept; the drag button follows sticky modifiers
(`Tab` for right button):

```toml
[[workflows]]
display = "Grid Drag"
key = "D"
starting_role = "Window"
actions = ["GridDrag"]
```

**Click the current pointer position** — accepting the grid at depth zero uses
the pointer position, so `Enter` alone clicks where the pointer already is:

```toml
[[workflows]]
display = "Click at Pointer"
key = "J"
starting_role = "Window"
actions = ["GridMove", "Click"]
```

## Repeated hint picking

**99 Hint Press** — pick a clickable element, press it, wait a second, repeat:

```toml
[[workflows]]
display = "99 Hint Press"
key = "9"
starting_role = "Window"
actions = [{ Repeat = [99, [{ Activate = "Clickable" }, { Sleep = 1000 }]] }]
```

`Activate` always waits for a hint pick, even when only one element matches.
`Sleep 1000` gives the app time to settle after the click before the next picker
opens. Press `Esc` during a picker to stop the loop.

## Apps and URLs

**Launch or switch to an app** — no selection needed:

```toml
[[workflows]]
display = "Safari"
key = "A"
starting_role = "Any"
actions = [{ OpenApp = "com.apple.Safari" }]

[[workflows]]
display = "Notes"
key = "N"
starting_role = "Any"
actions = [{ OpenApp = "com.apple.Notes" }]
```

**Open an app, wait, then start picking**:

```toml
[[workflows]]
display = "Safari and Press"
key = "W"
starting_role = "Any"
actions = [
  { OpenApp = "com.apple.Safari" },
  { Sleep = 800 },
  { Activate = "Clickable" },
]
```

**Open a URL** — bare hosts get `https://`, and `mailto:`/`tel:`/`sms:` are kept:

```toml
[[workflows]]
display = "Open GitHub"
key = "H"
starting_role = "Any"
actions = [{ OpenUrl = "https://github.com" }]

[[workflows]]
display = "New Mail"
key = "0"
starting_role = "Any"
actions = [{ OpenUrl = "mailto:me@example.com" }]
```

**Click an absolute screen coordinate** — move the pointer, then click where it
is (no selection, so `Click` uses the pointer position):

```toml
[[workflows]]
display = "Click Top Left"
key = "X"
starting_role = "Any"
actions = [{ Move = [80, 80] }, "Click"]
```

## Clipboard and text

**Read the clipboard into the Text menu** — any workflow that starts from
nothing:

```toml
[[workflows]]
display = "Read Clipboard"
key = "C"
starting_role = "Window"
actions = ["ReadClipboard"]
```

**Select all and copy in the focused field**:

```toml
[[workflows]]
display = "Select All and Copy"
key = "Y"
starting_role = "TextField"
actions = [
  "Focus",
  "Select",
  { KeyCombo = { keys = "META + A" } },
  { KeyCombo = { keys = "META + C" } },
]
```

**Type a system shortcut** — `KeyCombo` synthesizes the chord and releases it:

```toml
[[workflows]]
display = "Spotlight"
key = "Z"
starting_role = "Any"
actions = [{ KeyCombo = { keys = "META + SPACE" } }]
```

**Cmd-click or Shift-click a picked element** — hold the modifier around a
synthetic click:

```toml
[[workflows]]
display = "Cmd Click"
key = "B"
starting_role = "Clickable"
actions = [
  { KeyDown = { keys = "META" } },
  "Click",
  { KeyUp = { keys = "META" } },
]

[[workflows]]
display = "Shift Click"
key = "F"
starting_role = "Clickable"
actions = [
  { KeyDown = { keys = "SHIFT" } },
  "Click",
  { KeyUp = { keys = "SHIFT" } },
]
```

## Dialogs and menus

**Confirm a dialog** — works anywhere; waits up to three seconds for an OK or
Save button:

```toml
[[workflows]]
display = "Confirm Dialog"
key = "U"
starting_role = "Any"
actions = [
  { WaitFor = [{ role = "Button", title = "^(OK|Save)$" }, 3000] },
  "Press",
]
```

**Press a specific context-menu item** — here "Translate" in a browser:

```toml
[[workflows]]
display = "Translate Selection"
key = "L"
starting_role = "Generic"
actions = [
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Translate", action = "AXPress" }, 1500] },
  "Press",
]
```

**Pick any item from the context menu** — hints are drawn over the menu items:

```toml
[[workflows]]
display = "Menu"
key = "]"
starting_role = "Generic"
actions = [
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = ".+" }, 1000] },
  "Press",
]
```

## App-specific workflows

Limit a workflow to particular bundle ids with `valid_app_ids`. It is hidden in
other apps, and `glyphlow-cli workflow run` refuses it there.

```toml
[[workflows]]
display = "Copy Image Address"
key = "L"
starting_role = "Image"
valid_app_ids = ["com.apple.Safari", "com.google.Chrome", "com.brave.Browser"]
actions = [
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Copy Image Address" }, 1000] },
  "Press",
]

[[workflows]]
display = "Finder Grid"
key = "F"
starting_role = "Window"
valid_app_ids = ["com.apple.finder"]
actions = ["GridMove", "Click"]
```

## Combining with text actions

Workflows cannot interpolate the selected text, but they can hand over to the
Text menu, where your [`[[text_actions]]`](/configuration/text-actions) and the
editor live:

```toml
[[workflows]]
display = "Act on Text"
key = "V"
starting_role = "TextField"
actions = [
  "Focus",
  "Select",
  "GlyphlowMenu",   # opens the Text menu for the selection; workflow stops here
]
```

A common pair is a text action that transforms the selection (URL-encode,
uppercase) followed by the built-in `C` Copy — the Text menu reopens after a
non-empty stdout, so you just press `C`.

## Complete personal example

A config that keeps the built-in essentials and adds writing tools, a grid
loop, app launchers, and a text action:

```toml
[global_trigger_key]
keys = "ALT + G"

[[text_actions]]
display = "Open in Google"
key = "G"
command = "bash"
args = [
  "-c",
  "open \"https://google.com/search?q=$(printf %s \"$1\" | jq -sRr @uri)\"",
  "_",
  "{glyphlow_text}",
]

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
display = "Grid Click"
key = "G"
starting_role = "Window"
actions = [{ Repeat = [99, ["GridMove", "Click"]] }]

[[workflows]]
display = "Safari"
key = "A"
starting_role = "Any"
actions = [{ OpenApp = "com.apple.Safari" }]

[[workflows]]
display = "Open GitHub"
key = "H"
starting_role = "Any"
actions = [{ OpenUrl = "https://github.com" }]

[[workflows]]
display = "Read Clipboard"
key = "C"
starting_role = "Window"
actions = ["ReadClipboard"]

[[workflows]]
display = "ScreenShot"
key = "R"
starting_role = "Any"
actions = ["ScreenShot"]
```
