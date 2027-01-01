---
title: Debugging workflows
description: Use Element Explorer, the Debug action, the CLI, and logs to inspect elements and fix workflows that do not fire.
---

# Debugging

When a workflow does not fire, does not find its target, or finds too many
things, there are four tools to reach for: the Element Explorer, the `Debug`
action, the CLI, and the server log.

## Element Explorer

Press the global trigger, then `E` (Element Explorer). Instead of the usual
filtered targets, it walks the **raw accessibility tree** of the focused window:

- Every child is shown, including duplicates and elements the normal targets
  skip because of size, role, or visibility rules.
- Pick a hint to drill into that element's children. When an element has only
  one child, Glyphlow follows it automatically (up to ten levels) to save
  keystrokes.
- `Backspace` with an empty hint prefix moves back to the parent.
- `Enter` returns to the dashboard.
- When the current element has no children, the normal element menu opens for
  its role.

Use it to answer "is this thing even in the accessibility tree, and what role
does it have?" If it is not there, no threshold or workflow will find it.

## The `Debug` action

`Debug` prints everything Glyphlow knows about the selected element as a
notification and leaves Glyphlow in the element-menu state, so menu keys keep
working. You can inspect, step to the parent with `GoParent` + `GlyphlowMenu`,
and `Debug` again; the notification clears after five seconds:

```text
App Bundle ID: com.apple.Safari
Role: AXButton
Subrole: AXCloseButton
Pos: x: 812.0, y: 48.0
Size: width: 14.0, height: 16.0
Children num: 0
Title: Close
Label: Close
Description: close button
Value: "..."
Mouse Pos: x: 900, y: 500
```

`App Bundle ID` is the value to use in `valid_app_ids`; `Role` and `Subrole`
are what a custom target's `role` / `subrole` match against; `Title`, `Label`,
and `Description` are what its regex fields match; `Size` is what `size`
compares against.

A minimal inspect workflow (key `K` is free in the dashboard and Text menu):

```toml
[[workflows]]
display = "Inspect"
key = "K"
starting_role = "Generic"
actions = ["Debug"]
```

Pick any element through a normal target, then press `K` in the menu.

### Inspecting a menu item

Context-menu items vanish as soon as the menu closes, so you cannot pick them
with the normal targets. Use a workflow that opens the menu, waits for every
menu item (several matches become hints), and then runs `Debug` on the one you
pick:

```toml
[[workflows]]
display = "Inspect Menu Item"
key = "J"
starting_role = "Generic"
actions = [
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = ".+" }, 2000] },
  "Debug",
]
```

Pick the element the menu belongs to, press `J`, then pick the menu item from
the hints. The debug notification shows its exact title, role, and available
actions. Change `"Debug"` to `"Press"` once the target is right.

::: tip Other ways to see a target
- `glyphlow-cli activate clickable` (and the other kinds) opens the normal
  picker without a workflow, which is handy for checking whether a target finds
  anything at all.
- Set `visibility_checking_level = "Loosest"` temporarily, or lower
  `element_min_width` / `element_min_height`, to see whether a missing element
  is being filtered out.
:::

## The CLI

`glyphlow-cli` is a quick way to test without touching menus:

```bash
# What workflows does the server's config actually define?
glyphlow-cli workflow list

# Run one by (a fragment of) its display name
glyphlow-cli workflow run inspect

# Open a picker directly
glyphlow-cli activate clickable
glyphlow-cli activate text
```

Remember that the CLI is fire-and-forget: exit code `0` means the request
reached the server, not that the workflow succeeded. A workflow that does not
match, or fails validation, shows its error as an on-screen notification. Also
note that `workflow list` reads `config.toml` from disk every time, so it shows
unsaved-to-runtime edits immediately.

See [Command-line interface](/cli) for all commands.

## Logs

The server logs through `SimpleLogger` at `Info` level by default and honours
`RUST_LOG` (env_logger-style filters). To watch logs, run the server in a
terminal:

```bash
RUST_LOG=debug glyphlow
```

Useful levels:

```bash
RUST_LOG=info glyphlow                              # default
RUST_LOG=debug glyphlow                             # traversal, menu shadowing, key handling
RUST_LOG=glyphlow::app_engine=trace glyphlow        # very chatty engine tracing
```

Logs go to stderr. When running under `brew services`, stderr is captured by
launchd; run the binary manually to see it live. A debug log line
`Menu key \`…\` of \`…\` is shadowed` tells you a workflow or text action key is
being hidden by an earlier row.

## Common problems

| Symptom | Likely cause and fix |
| :--- | :--- |
| Workflow does not appear in the menu | `starting_role` is not satisfied by the current selection (for example a workflow needing `TextField` while a static label is selected), or the focused app is not in `valid_app_ids`. Check the selection's role with the `Debug` action. |
| Key does nothing in the menu | The key is shadowed by a built-in (by default `T P S I M E O` in the dashboard, `C D S` in Text, `O` in Image; see [`menu`](/configuration/keys#built-in-menu-entries)), or starts with such a key (for example `CV`), or a letter is lowercase in the config. |
| `Wrong key sequence` appears | The key completed no row. This usually means a key prefix that only partially matches, or a workflow that failed validation when invoked programmatically. |
| Workflow ran but `WaitFor` timed out | The menu item title differs (localized or changed), the menu did not open (try `ShowMenu` on a different role), or 1000 ms is too short — raise it to 2000–3000. Inspect the real title with the menu-item recipe above. |
| `SearchFor` / `WaitFor` matches too many items | Narrow with `title`, `label`, or `action`; anchors like `$` or `^…$` help. Several matches become hints and pause the queue, which may look like "nothing happened". |
| `Invalid regex in … target` | One of `label`, `value`, `title`, `description` is not a valid Rust regex. Escape literal `(`, `[`, `.`, `+`, `*`, `?`, `|` unless intended. |
| `Running a workflow action with no element selected` | An element action (`Press`, `Focus`, `Select`, `ShowMenu`, `Debug`, …) ran when the selection was empty or pseudo (OCR, clipboard, grid point). Change `starting_role`, or put an `Activate` / `SearchFor` step before it. |
| Edits do not take effect | Adding/removing/reordering workflows (or changing any trigger, editor, or text-action key) needs a restart — look for the "Restart the app to apply full changes" notification. |
| Config edit seems ignored silently | Unknown keys are ignored on purpose. Compare spelling and nesting with the reference pages. Parse errors do show an error notification, but a misspelled key parses fine. |
| Nothing is found at all in one app | Try `visibility_checking_level = "Strict"` or `"Loosest"`, or smaller `element_min_width` / `element_min_height` via [per-app overrides](/configuration/app-overrides). Electron-like apps may need a larger `electron_initial_wait_ms`. |
| First OCR run warns about compiling models | Expected once; wait a few seconds and run OCR again. |

For install-level problems (permissions, service not running, socket missing),
see [Troubleshooting](/guide/troubleshooting).
