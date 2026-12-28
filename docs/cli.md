---
title: Command-line interface
description: "Drive a running Glyphlow server with glyphlow-cli — activate targets, list and run workflows, and generate shell completions."
---

# Command-line interface

`glyphlow-cli` is a small client for a running Glyphlow server. It lets you
trigger Glyphlow from scripts, launchers, and keyboard remappers without adding
more global hotkeys.

```bash
glyphlow-cli activate clickable
glyphlow-cli workflow list
glyphlow-cli workflow run proofread
glyphlow-cli complete zsh
```

## Installation

The CLI is packaged separately from the server:

- **Homebrew:** `brew install glyphlow-cli`
- **Nix:** set `programs.glyphlow.cli.enable = true`, or install the
  `glyphlow-cli` flake package
- **Release archive:** `glyphlow-cli.tar.gz` from the releases page

## How it talks to the server

- Requests are sent as a single JSON line over the Unix socket at
  `$XDG_CACHE_HOME/glyphlow/glyphlow.socket`, or
  `~/.cache/glyphlow/glyphlow.socket` when `XDG_CACHE_HOME` is unset. The server
  removes and recreates the socket file every time it starts.
- The server must be running. If the socket cannot be reached the CLI prints
  `glyphlow-cli: could not connect to the Glyphlow server at … (is glyphlow
  running?)` to stderr and exits non-zero.
- Delivery is **fire-and-forget**: the server never acknowledges a request. A
  zero exit status means the request reached the socket, not that the action
  succeeded. The server reports failures (unknown workflow name, unsuitable
  element, app restriction) as on-screen notifications.
- `workflow list` and `complete` are exceptions: they answer locally and never
  contact the server.
- `HOME` or `XDG_CACHE_HOME` must be set so the socket path can be resolved.

## `glyphlow-cli activate <kind>`

Opens a target picker in the running server, exactly as if you had chosen the
target from the dashboard. The server starts from the focused window.

| Kind | Wire target | Finds / does |
| :--- | :--- | :--- |
| `clickable` | `Clickable` | Buttons, links, menu items, check boxes, cells, clickable images and groups, text fields |
| `text` | `Text` | Static text, headings, link text, non-empty text fields, labels of buttons and menu items |
| `image` | `Image` | Images |
| `ocr` | `ImageOCR` | Images and leaf groups; runs OCR on the picked region (whole window fallback) |
| `input` | `Editable` | Text fields, text areas, combo boxes; picking focuses the field |
| `editor` | `Edit` | Text fields; picking opens the field's text in your external editor |
| `child` | `ChildElement` | Raw accessibility tree (Element Explorer) |
| `scrollable` | `Scrollable` | Scroll bars; falls back to synthetic scrolling on the window |

`ocr` is the one name that differs from its target: it maps to `ImageOCR`.

```bash
# Pick a button with the keyboard
glyphlow-cli activate clickable

# Pick a scroll bar to scroll with J/K
glyphlow-cli activate scrollable
```

When the target has exactly one match and is `Scrollable`, `Editable`, or
`Edit`, the server auto-advances instead of waiting for you to type the hint.

## `glyphlow-cli workflow list`

Prints the workflows from `config.toml` as a markdown table:

```text
|NAME       |KEY  |ROLE      |APPS   |STEPS  |
|-----------|-----|----------|-------|-------|
|ProofRead  |PR   |TextField |any    |5      |
|Copy       |C    |Image     |any    |3      |
|Copy Link  |L    |Image     |any    |3      |
```

Columns: `NAME` (`display`), `KEY`, `ROLE` (`starting_role`), `APPS` (the bundle
ids, or `any`), and `STEPS` (number of actions). If the workflow list is empty
it prints `No workflows configured.`

This command reads the config file **read-only** — it never creates a missing
`config.toml` (it falls back to the built-in defaults) and it never talks to the
server, so it always reflects the file on disk even if the running server still
has old keys. A missing file yields the default workflows; a parse error prints
`glyphlow-cli: …` to stderr and exits non-zero.

## `glyphlow-cli workflow run <name>`

Asks the server to run a workflow by name. The argument is passed through
verbatim; matching happens on the server:

- The name is trimmed, lower-cased, and matched as a substring of each
  workflow's `display`; the first workflow in config order that matches wins.
- An empty name or no match shows an error notification suggesting
  `glyphlow-cli workflow list`.
- The server selects the focused window as the starting selection.
- If the starting role is not satisfied but can be expressed as a search
  (`Button`, `CheckBox`, `Image`, `MenuItem`, `ScrollBar`, `StaticText`,
  `TextField`, `Cell`, `Window`), Glyphlow opens a picker for matching elements
  and runs the workflow on your pick. A sole match is taken automatically.
- If `valid_app_ids` excludes the focused app, the request fails with a
  notification saying the workflow does not apply to that app.

```bash
glyphlow-cli workflow run proofread   # matches "ProofRead"
glyphlow-cli workflow run grid        # matches "Grid Click"
```

Because the CLI runs against the focused window, it is useful from launchers
and keybindings in tools like skhd, Karabiner, Raycast, or Hammerspoon.

## `glyphlow-cli complete <shell>`

Prints a completion script to stdout for `bash`, `zsh`, `fish`, `elvish`, or
`powershell`. It works without a server.

```bash
# zsh: write to a directory on your fpath
glyphlow-cli complete zsh > ~/.zfunc/_glyphlow-cli

# bash: load for the current session
source <(glyphlow-cli complete bash)
```

## Exit status

| Code | Meaning |
| :--- | :--- |
| `0` | Request delivered, or local command succeeded |
| `1` | Could not connect to the server, encode/send failed, or local config read failed |
| `2` | Usage error (unknown subcommand, unknown kind or shell, missing argument) |

## Examples

```bash
# Open the dashboard's clickable picker from a launcher
glyphlow-cli activate clickable

# Run a workflow that needs a text field; pick the field from the hints
glyphlow-cli workflow run "select all"

# Check what the server will see after editing config.toml
glyphlow-cli workflow list
```
