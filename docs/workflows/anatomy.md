---
title: Anatomy of a workflow
description: Every field of a [[workflows]] table, key rules, and a complete annotated example.
---

# Anatomy of a workflow

Each workflow is a `[[workflows]]` table in `config.toml`:

```toml
[[workflows]]
display = "Rewrite"
key = "R"
starting_role = "TextField"
valid_app_ids = ["com.apple.TextEdit", "com.apple.Notes"]
actions = [
  "Focus",
  "Select",
  "ShowMenu",
  { WaitFor = [{ role = "MenuItem", title = "Rewrite" }, 1000] },
  "Press",
]
```

## Fields

| Field | Type | Required | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `display` | string | yes | — | Menu label. May contain Nerd Font glyphs and spaces. |
| `key` | string | yes | — | Key or chord typed in a menu to run the workflow. |
| `starting_role` | string | no | `"Generic"` | Selection role the workflow needs. See [Starting roles](/workflows/starting-roles). |
| `valid_app_ids` | array of strings | no | any app | Bundle ids the workflow is restricted to. Omitted or `[]` means every app. |
| `actions` | array | yes | — | Steps to run, in order. May be empty. |

::: warning Order matters for TOML
`[[workflows]]` starts a new array element, so all five fields must come before
anything that belongs to a nested table. Table-shaped actions are normally
written inline inside the `actions` array (for example `{ WaitFor = [ … ] }`).
If you prefer not to inline them, `[[workflows.actions]]` appends one action to
the `actions` array of the workflow above it — but the next `[[workflows]]`
header starts a new workflow, so every field of that workflow must come before
its first `[[workflows.actions]]`.
:::

### `display`

Shown in the menu row and printed by `glyphlow-cli workflow list` in the `NAME`
column. It is also what `glyphlow-cli workflow run <name>` matches against: the
argument is trimmed and lower-cased, then checked with a substring test against
the lower-cased `display`. The first workflow in config order that matches wins.

```toml
display = "󰊭 ProofRead"   # glyph + name; `workflow run proof` still matches
```

### `key`

A plain string matched against characters typed while a menu is open:

- Letters must be uppercase (`"R"`, not `"r"`).
- Digits and punctuation work (`"9"`, `"]"`, `"["`, `"-"`, `"."`).
- Multi-character chords work by prefix: `"PR"`, `"GG"`, `"XQ"`.
- `Space` is not usable (it closes the menu); avoid bare modifiers.
- An exact match on an earlier row wins immediately. Built-in rows come first
  (their keys are configurable under
  [`[menu]`](/configuration/keys#built-in-menu-entries)), then text
  actions, then the editor, then workflows in config order. If two workflows
  share a key, the first one in the file wins.

```toml
key = "PR"   # typing P then R runs it; P alone waits for more input
```

See [Menu keys and chords](/configuration/keys#menu-keys-and-chords) for the
complete resolution rules and the default built-in keys to avoid.

### `starting_role`

Determines when the workflow is offered and which element the actions act on.
The default is `"Generic"`: any selection that has an accessibility element
behind it. Use `"Window"` for workflows that only need a window (including when
nothing is selected), `"Any"` for workflows that need no selection at all, and
an accessibility role such as `"TextField"` or `"Image"` to limit the workflow
to that kind of element.

```toml
starting_role = "TextField"   # only listed after picking a text field
```

### `valid_app_ids`

An optional allowlist of bundle ids. Omit it, or set it to `[]`, to allow the
workflow in every app. When set, the workflow is hidden in other apps and
`glyphlow-cli workflow run` refuses it with a "does not apply to" error.

```toml
valid_app_ids = ["com.apple.Safari", "com.google.Chrome"]
```

Look up bundle ids with `osascript -e 'id of app "Safari"'`.

### `actions`

An ordered list of actions. Each entry is either:

- a unit action written as a string: `"Focus"`, `"Press"`, `"GridMove"`, …;
- a single-key table whose value is the action's argument:

```toml
actions = [
  "Focus",                                          # unit action
  { Move = [400, 300] },                            # tuple variant: two numbers
  { KeyCombo = { keys = "META + C" } },             # table argument
  { Sleep = 500 },                                  # number argument
  { Activate = "Clickable" },                       # enum string argument
  { OpenApp = "com.apple.Safari" },                 # string argument
  { OpenUrl = "https://github.com" },               # string argument
  { SearchFor = { role = "Button", title = "OK" } },# CustomTarget table
  { WaitFor = [{ role = "MenuItem", title = "Rewrite" }, 1000] }, # [target, timeout_ms]
  { Repeat = [3, ["GridMove", "Click"]] },          # [count, [inner actions]]
]
```

The complete list, with the exact TOML shape of each, is in the
[Action reference](/workflows/actions).

For actions that take a table argument, TOML's array-of-tables form is
equivalent to the inline array and keeps long workflows readable:

```toml
[[workflows]]
display = "99 Hint Press"
key = "9"
starting_role = "Window"

[[workflows.actions]]
Repeat = [99, [{ Activate = "Clickable" }, { Sleep = 1000 }]]
```

The two forms cannot be mixed inside one workflow: either write the whole
`actions` array inline, or use `[[workflows.actions]]` for every step. The
array-of-tables form only works for table-shaped actions, so unit actions such
as `"Focus"` need the inline form.

## A fully commented example

```toml
[[workflows]]
# Shown in the menu and matched by `glyphlow-cli workflow run rewrite`
display = "Rewrite"
# Uppercase letter; must not collide with a built-in menu key
key = "R"
# Only offered when the selection is a text field (AXTextField,
# AXTextArea, or AXComboBox) — the Apple Intelligence writing tools
# appear on editable text, not on static labels.
starting_role = "TextField"
# Optional: limit to the apps where the menu item exists
valid_app_ids = ["com.apple.TextEdit", "com.apple.Notes"]

actions = [
  # 1. Give the field keyboard focus
  "Focus",
  # 2. Select its whole value so the writing tools apply to all of it
  "Select",
  # 3. Open the context menu (synthetic right click for Electron apps)
  "ShowMenu",
  # 4. Poll up to 1000 ms for the menu item whose title is "Rewrite".
  #    A single match is picked automatically and the queue continues.
  { WaitFor = [{ role = "MenuItem", title = "Rewrite" }, 1000] },
  # 5. Press the matched menu item
  "Press",
]
```

## Validation and ordering

- Workflows are listed in the order they appear in `config.toml`. Rows are only
  shown when the workflow is valid for the current selection and focused app.
- The menu displays the first workflow for a given key; later duplicates are
  shadowed and a debug message is logged.
- Editing `display`, `starting_role`, `valid_app_ids`, or `actions` applies on
  live reload. Changing the sequence of `key` values — adding, removing, or
  reordering workflows — requires a restart. See
  [Reload rules](/configuration/#reload-rules).
