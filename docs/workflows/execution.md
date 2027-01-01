---
title: Execution & flow
description: How the action queue runs, which steps pause for the user, how the workflow ends, and how keys and notifications behave.
---

# Execution & flow

A workflow is not a script that blocks the app. Its actions are pushed onto a
queue and run one at a time. Most actions finish immediately and the queue moves
on; a few need you to pick an element or accept a grid, and those **pause** the
queue until the interaction resolves. Understanding that model explains almost
all workflow behaviour.

## The queue

When a workflow starts, its `actions` are placed in a queue in order. Each
action reports one of four outcomes:

| Outcome | Meaning | What happens next |
| :--- | :--- | :--- |
| `Next` | Finished immediately | Run the next queued action |
| `Wait` | Needs the user (a hint pick or the grid) | Pause; the rest stays queued until the interaction finishes |
| `Finish(text)` | Finished and wants to announce something | Run the next action; announce `text` only if the queue ends here |
| `Stop` | End the run | Discard the remaining queue, release held keys, end the workflow |

When the queue empties with no pending announcement, Glyphlow shows the
notification **"Done"** (trace level, one second) and deactivates.

If you close the overlay (`Esc` or `Space`), or Glyphlow deactivates for any
other reason, the queue is discarded and any keys held by `KeyDown` are
released.

## Steps that pause

| Step | Pauses until |
| :--- | :--- |
| `SearchFor` / `WaitFor` with several matches | You pick a hint |
| `Activate` | You pick a hint |
| `GridMove` / `GridDrag` | You accept a cell with `Enter` (or cancel with `Esc`) |

Steps that change what happens next on their own:

- **Sole match auto-pick:** `SearchFor` and `WaitFor` select the only match
  themselves and continue without showing a hint. `Activate` does not — it
  always shows its hints, even for a single element.
- **Picking resolves the pause:** a picked hint runs the next queued action with
  the picked element as the selection. For `GridMove` / `GridDrag`, accepting a
  cell places a pseudo selection at the grid point and continues.
- **Menus take over:** picking a text or image hint from `Activate` opens the
  Text or Image menu. The rest of the workflow stays queued and resumes when
  that menu interaction finishes (for example after Copy, or after another
  workflow picked from that menu replaces the queue).
- **Terminal steps:** `Debug`, `GlyphlowMenu`, and `ReadClipboard` stop the
  workflow immediately; nothing after them runs. `Debug` and `GlyphlowMenu`
  leave Glyphlow in the element-menu state; `Debug` also shows its
  notification. `ScreenShot` continues, and its message is shown only if
  nothing else runs after it.

## Selection requirements

| Requirement | Actions |
| :--- | :--- |
| No selection needed | `Move`, `KeyCombo`, `KeyDown`, `KeyUp`, `Sleep`, `Repeat`, `GridMove`, `GridDrag`, `Activate`, `SearchFor`, `WaitFor`, `OpenApp`, `OpenUrl`, `ReadClipboard`, `ScreenShot`, `GlyphlowMenu`, `Click`, `RightClick`, `MiddleClick` |
| Selection with a frame (pseudo selection is fine) | `Hover` |
| Selection backed by an accessibility element | `Focus`, `Press`, `Select`, `ShowMenu`, `GoParent`, `Debug` |

`Click`, `RightClick`, and `MiddleClick` fall back to the pointer's current
position when nothing is selected. The element-backed actions fail with an
error notification ("Running a workflow action with no element selected…" or
"…with no accessibility element…") and stop the workflow.

A `GridMove` or `GridDrag` creates a pseudo selection with a 2×2-point frame at
the grid point, which is enough for `Click`, `RightClick`, `MiddleClick`, and
`Hover`, but not for element actions like `Press`.

## Notifications and deactivation

Workflow notifications use the same overlay as everything else:

| Level | Used for | Stays on screen |
| :--- | :--- | :--- |
| Trace / Info | "Done", "Screenshot copied to clipboard.", "Copied to clipboard." | 1 s |
| Warn | "WaitFor timed out after N ms.", "No relevant UI elements found.", "No text found in clipboard." | 2 s |
| Error | Invalid regex, spawn failures, invalid URL, role/app mismatch from the CLI | 2 s |
| Debug | `Debug` action output | 5 s |

After a workflow-ending error or warning notification, Glyphlow enters a "wait
and deactivate" state: **any key** dismisses the overlay at once, otherwise it
closes when the notification times out. During that time other keys do not
reach the app. `Debug` and `GlyphlowMenu` are the exceptions: they leave the
element menu active, so keys keep reaching the menu instead of dismissing the
overlay. A `Debug` notification still clears after five seconds.

## Held keys and `Repeat`

- `KeyDown` presses keys and records them; `KeyUp` releases the listed keys and
  forgets them. When the workflow ends for any reason, all keys still recorded
  are released newest first, so a stopped workflow never leaves a modifier
  stuck.
- `Repeat` runs its inner list `count` times. When an inner action pauses, the
  remaining inner actions and a `Repeat` with the rounds left are queued right
  after whatever the paused action will resume with. A `Stop` anywhere ends the
  loop; a `Finish` inside the loop is treated as `Next`.

Example: `{ Repeat = [99, [{ Activate = "Clickable" }, { Sleep = 1000 }]] }`
picks a clickable element, presses it, waits one second, then opens the picker
again — ninety-nine times, or until you press `Esc`.

## Asynchronous actions

`OpenApp` and `OpenUrl` hand the request to the system and continue
immediately. The target app may still be activating when the next step runs, so
follow them with `Sleep` (which pumps the run loop while waiting) or a `WaitFor`
for something in the new app:

```toml
actions = [
  { OpenApp = "com.apple.Safari" },
  { Sleep = 800 },
  { Activate = "Clickable" },
]
```

## Errors

Errors are reported as error notifications and stop the workflow:

| Error | Cause |
| :--- | :--- |
| `Invalid regex in SearchFor target: …` / `Invalid regex in WaitFor target: …` | A `label`, `value`, `title`, or `description` pattern does not compile |
| `WaitFor timed out after N ms.` | No match before the deadline |
| `No relevant UI elements found.` | A `SearchFor` or `Activate` traversal found nothing |
| `Running a workflow action with no element selected. …` | An element action ran against nothing |
| `Running a workflow action with no accessibility element. …` | An element action ran against a pseudo selection |
| `Cannot read the pointer position for …` | A click action ran with no selection and the pointer position could not be read |
| `No app with bundle id \`…\`` | `OpenApp` with an unknown bundle id |
| `Not a URL \`…\`` / `Invalid URL …` / `No app can open …` | `OpenUrl` normalization or opening failed |
| `Workflow \`…\` does not apply to \`…\`` | CLI run in an app excluded by `valid_app_ids` |
| `Workflow \`…\` needs a … selection, current selection is …` | CLI run with an unrecoverable role mismatch |

## Starting from the CLI vs a menu

- **Menu:** only workflows valid for the current selection and app are listed.
  If the key reaches nothing, nothing happens; a key that is shadowed simply
  belongs to the earlier row.
- **CLI:** the name is matched against `display` (trimmed, case-insensitive
  substring, first match). The server uses the focused window as the selection.
  A role mismatch that can be expressed as a search opens a picker; an app
  restriction or an unrecoverable role is an error notification. The CLI itself
  only reports that the request was delivered.

## Live reload

A running server picks up config edits. Changing the sequence of workflow keys
(adding, removing, or reordering workflows) is rejected at runtime with
**"Restart the app to apply full changes"**; edits to `display`,
`starting_role`, `valid_app_ids`, or `actions` apply immediately. See
[Reload rules](/configuration/#reload-rules).
