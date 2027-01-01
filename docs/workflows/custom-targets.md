---
title: Finding targets
description: How SearchFor and WaitFor match elements with a CustomTarget, and recipes for menus, dialogs, and Apple Intelligence.
---

# Finding targets

Some steps need an element that is not there when the workflow starts: a context
menu item that appears after `ShowMenu`, a button in a dialog that a shortcut
just opened, or the Apple Intelligence writing tools. `SearchFor` and `WaitFor`
find those elements by describing them with a **`CustomTarget`**:

```toml
{ SearchFor = { role = "MenuItem", title = "Save" } }
{ WaitFor = [{ role = "MenuItem", title = "Rewrite" }, 1000] }
```

- `SearchFor` runs one traversal right away.
- `WaitFor` waits 100 ms, then polls every 300 ms until the target appears or
  the timeout (milliseconds, second tuple element) expires.

See [`SearchFor` / `WaitFor`](/workflows/actions#searchfor) for the queue
behaviour: one match is taken automatically, several are offered as hints, none
stops the workflow.

## CustomTarget fields

Every field except `role` is optional. All conditions that are present must
hold — they are ANDed together.

| Field | Type | Matching |
| :--- | :--- | :--- |
| `role` | string (required) | Case-insensitive **substring** of the AX role, with `\|` separating alternatives. Empty matches anything. |
| `subrole` | string | Same substring/alternatives match against the AX subrole. |
| `label` | string | Rust regex matched against the AX label/value description. |
| `value` | string | Rust regex matched against the AX string value. |
| `title` | string | Rust regex matched against the AX title. |
| `description` | string | Rust regex matched against the AX description. |
| `size` | `[width, height]` | Exact frame size equality, in points (floats). |
| `action` | string | Case-insensitive substring of any AX action name the element exposes, with `\|` alternatives. |

Notes on matching:

- **`role`, `subrole`, `action`** are not regexes. Each is split on `|`, trimmed,
  and compared case-insensitively as a substring against the actual value, so
  `role = "menu"` matches `AXMenuItem` and `role = "button|textfield"` matches
  either.
- **`label`, `value`, `title`, `description`** are compiled with Rust's `regex`
  crate and are **case-sensitive** by default. Use inline flags such as
  `"(?i)rewrite"` for case-insensitive matching. The attribute must exist on
  the element; a missing attribute fails the match. A regex that fails to
  compile is reported as `Invalid regex in SearchFor target: …` (or `WaitFor`)
  before traversal starts, and the workflow stops.
- **`size`** compares the element's clipped frame size exactly. Floating-point
  equality makes this brittle across zoom levels; prefer it only when you must
  distinguish same-named elements by geometry.
- **`action`** is handy for "anything pressable": `action = "AXPress"`.

All patterns are stored as plain strings in the config and compiled lazily when
the target is used, so an invalid regex does not stop Glyphlow from loading the
config — it only fails when that workflow runs.

## Where the search runs

`SearchFor` and `WaitFor` search the **whole focused application**, not just the
focused window:

- The traversal starts from the application element (the window's parent) and
  uses the `Loosest` visibility check over the full screen frame.
- This is what makes menu windows work: after `ShowMenu`, the open context menu
  is a separate window that may not belong to the same traversal as the main
  window. The app-wide search finds its `AXMenuItem`s reliably.
- Before each `WaitFor` poll the front window is refreshed, because opening a
  menu, popover, or dialog can change which window is focused.

Matched elements are tagged `CustomTarget`; the workflow's next actions act on
the matched element (for example `"Press"` presses it, `"Debug"` prints its
attributes). A `CustomTarget` match bypasses `element_min_width` /
`element_min_height` as long as its frame is non-zero-sized, so small menu
items and icon buttons are still found.

## Timing

| Phase | `WaitFor` behaviour |
| :--- | :--- |
| Before first poll | Sleep 100 ms, pumping the run loop |
| Poll interval | 300 ms between traversals |
| Each poll | Refresh front window silently, then traverse app-wide for the target |
| On first hit | Leave hints drawn and return; sole match is auto-picked |
| On timeout | Warn `WaitFor timed out after N ms.` and stop the workflow |

`SearchFor` does a single traversal immediately (the same app-wide search, no
initial delay) and behaves like a hit or a miss accordingly.

## Recipes

### Apple Intelligence: Rewrite and Proofread

The writing tools appear in the context menu of editable text fields. The menu
item titles differ per macOS version; `"Rewrite"` and `"Proofread"` match the
US English titles.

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

If the item is localized, change the regex or loosen it with an alternation:
`title = "^(Rewrite|Proofread)$"` or `title = "(?i)rewrite"`. To see the exact
title on your system, use the
[Debug recipe](/workflows/debugging#inspecting-a-menu-item).

### Copy an image and its link

In Safari and other WebKit views, an image's context menu contains "Copy Image"
and "Copy Image Address". The `$` anchors "Copy Image" so it does not also
match "Copy Image Address".

```toml
[[workflows]]
display = "Copy Image"
key = "C"
starting_role = "Image"
actions = [
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Copy Image$" }, 1000] },
  "Press",
]

[[workflows]]
display = "Copy Image Address"
key = "L"
starting_role = "Image"
actions = [
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Copy Image Address" }, 1000] },
  "Press",
]
```

### Pick from every item of a context menu

`title = ".+"` matches every menu item with a non-empty title. With several
matches, Glyphlow draws hints over them and pauses the workflow until you pick
one; the next action then acts on your pick.

```toml
actions = [
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = ".+" }, 1000] },
  "Press",
]
```

This is the basis of the default `]` Menu workflow, and a handy debugging step:
replace `"Press"` with `"Debug"` to inspect the menu item you pick.

### Confirm a dialog

Wait for a button labelled OK or Save, then press it. Works from `starting_role = "Any"`:

```toml
[[workflows]]
display = "Confirm Dialog"
key = "K"
starting_role = "Any"
actions = [
  { WaitFor = [{ role = "Button", title = "^(OK|Save)$" }, 3000] },
  "Press",
]
```

### A button by accessibility label

Some buttons have an empty title but a label (for example icon buttons):

```toml
{ WaitFor = [{ role = "button", label = "(?i)close|dismiss" }, 1500] }
```

### A menu item that is only enabled when text is selected

Match on role and title; `action = "AXPress"` filters out separators and
disabled decorations that expose no press action:

```toml
{ WaitFor = [{ role = "MenuItem", title = "Translate", action = "AXPress" }, 1500] }
```

### Open an app, then wait for its window

`OpenApp` returns before the app is frontmost. Follow it with `Sleep` or a
`WaitFor` for something in the new app:

```toml
actions = [
  { OpenApp = "com.apple.Safari" },
  { Sleep = 800 },
  { Activate = "Clickable" },
]
```

### SearchFor vs WaitFor

Use `SearchFor` when the element should already exist (for example, acting on
something found after a previous step that does not animate). Use `WaitFor` for
anything that appears asynchronously: context menus, popovers, dialogs, or
elements revealed after launching an app. `WaitFor` costs at most one extra
100 ms poll and never returns before the element exists, so it is the safer
default in interactive workflows.
