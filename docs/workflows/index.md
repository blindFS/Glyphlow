---
title: Workflows overview
description: What workflows are, how they are triggered, and how the default set behaves.
---

# Workflows

A workflow is a named, keyed sequence of primitive actions that runs against the
element you have selected (or the focused window). Workflows are how Glyphlow
turns one keystroke into a repeatable multi-step operation: open a context menu
and press an item, select text and focus a field, click through a grid, launch
an app, or loop a picker until you stop it.

A minimal workflow:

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
```

## How a workflow is triggered

There are three entry points:

1. **From a menu by key.** After a pick, or from the dashboard, Glyphlow lists
   every configured workflow that is valid for the current selection and app.
   Type its `key` to run it. Workflows appear after built-in rows, text actions,
   and the editor row, so built-in keys win by default (their keys are
   configurable under [`[menu]`](/configuration/keys#built-in-menu-entries)) —
   see [Menu keys and chords](/configuration/keys#menu-keys-and-chords).
2. **From `glyphlow-cli workflow run <name>`.** The name is matched
   case-insensitively as a substring of `display`; the first matching workflow
   runs. The server starts from the focused window. If only the starting role
   is unsatisfied, Glyphlow offers matching elements to pick from; if the app
   restriction is unsatisfied, it is an error.
3. **From another workflow** only indirectly: `GlyphlowMenu` opens the menu for
   the current selection, where you can pick a workflow, and a menu-picking
   `Activate` target can open a menu too.

A workflow is **valid** when both checks pass:

- **App:** `valid_app_ids` is omitted, empty, or contains the bundle id of the
  focused window.
- **Role:** the current selection satisfies `starting_role`. With no selection
  at all (the dashboard opened from the hotkey), only `Any` and `Window`
  workflows are offered.

## The default workflows

Glyphlow ships with eight workflows covering the common cases: ProofRead,
Copy, Copy Link, Press, Menu, Grid Click, ScreenShot, and Read Clipboard. They
are documented with their exact steps in
[Default workflows](/reference/default-workflows).

### Replacing the defaults

The configured list is **not merged** with the built-ins. As soon as your
`config.toml` contains at least one `[[workflows]]` table, that list is the
entire set. To keep a default while adding your own, copy its definition from
[Default workflows](/reference/default-workflows) into your config.

```toml
# With this file, only "Safari" exists — the eight defaults are gone.
[[workflows]]
display = "Safari"
key = "A"
starting_role = "Any"
actions = [{ OpenApp = "com.apple.Safari" }]
```

## Anatomy at a glance

| Field | Required | Default | Purpose |
| :--- | :--- | :--- | :--- |
| `display` | yes | — | Name shown in menus and matched by `glyphlow-cli workflow run` |
| `key` | yes | — | Menu key or chord that triggers the workflow |
| `starting_role` | no | `"Generic"` | What must be selected for the workflow to be offered |
| `valid_app_ids` | no | any app | Bundle ids the workflow is limited to |
| `actions` | yes | — | Ordered list of actions to run |

Continue with [Anatomy of a workflow](/workflows/anatomy), or jump to:

- [Starting roles](/workflows/starting-roles) — every `RoleOfInterest` value
- [Action reference](/workflows/actions) — all 26 actions with TOML syntax
- [Action combos](/workflows/combos) — proven combinations of actions and key layouts
- [Finding targets](/workflows/custom-targets) — `SearchFor` and `WaitFor`
- [Execution & flow](/workflows/execution) — queues, pauses, errors, keys
- [Cookbook](/workflows/examples) — ready-to-paste workflows
- [Debugging](/workflows/debugging) — explorer, `Debug`, CLI, logs
