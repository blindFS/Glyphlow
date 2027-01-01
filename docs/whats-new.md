---
title: What's new
description: Highlights of recent Glyphlow releases, with links to the full release notes.
---

# What's new

Curated highlights of recent releases. The latest release is **v0.6.1**. For the
complete list of pull requests in every release, see
[GitHub Releases](https://github.com/blindFS/Glyphlow/releases).

## v0.6.1

*December 31, 2026* · [Release notes](https://github.com/blindFS/Glyphlow/releases/tag/v0.6.1)

### New

- **Configurable built-in menu keys and labels.** The [`[menu]`](/configuration/keys#built-in-menu-entries)
  table now controls the key and label of all 16 built-in menu rows (Dashboard,
  Text, Image, and Scroll). Set an entry to move or rename it; omitted entries
  keep their defaults. `image_ocr` is shared by the Dashboard and Image menus,
  and changes apply live. See
  [Default menu entries](/reference/default-menu) for the full table.
- **`WaitFor` action.** Polls a `CustomTarget` until it appears or a timeout
  expires, then continues like `SearchFor` — a sole match is taken
  automatically, several matches become hints, and a timeout stops the workflow.
  The default ProofRead, Copy, Copy Link, and Menu workflows now use `WaitFor`
  instead of `Sleep` + `SearchFor`. See
  [Finding targets](/workflows/custom-targets#timing).
- **`OpenUrl` action.** Opens a URL with the system's default handler. Bare
  hosts such as `example.com/docs` get `https://` prepended; `mailto:`, `tel:`,
  `sms:`, and custom schemes are kept as written. See
  [Action reference](/workflows/actions#openurl).

### Changed

- **`Debug` keeps the element menu active.** It still shows the attribute
  notification (cleared after five seconds) and still ends the workflow, but
  keys now keep reaching the element menu, so you can step to the parent and
  inspect again without reopening the dashboard.
- **Electron bootstrap wait runs once per app process.**
  `electron_initial_wait_ms` now happens just before the first accessibility
  traversal of a launched Electron-like app (tracked by pid and launch date),
  instead of on every switch. Switching back to an app that was already
  traversed no longer waits.
- **`hide_scrolling_menu = true` still shows errors.** "Wrong key sequence" is
  drawn even while the Scroll menu itself is hidden.
- **Modifier keys in menus and search.** While a menu is open, bare modifiers
  type stand-in glyphs (`Shift` `󰘶`, `Ctrl` `⌃`, `Alt` `⌥`, `Cmd` `⌘`, `Tab`
  `⇥`, `Enter` `⏎`), which is how the default `scroll_bottom = "󰘶G"` works as
  `Shift` then `G`. While typing a search query, modifier keys are ignored so
  combos do not insert spaces.

### Upgrading

No config changes are required. If a workflow key of yours collided with a
default built-in key, you can now move the built-in key under `[menu]` instead
of working around it.

## v0.6.0

*December 20, 2026* · [Release notes](https://github.com/blindFS/Glyphlow/releases/tag/v0.6.0)

- **New `OpenApp` action** — open or switch to an app by bundle id. The call
  returns asynchronously; follow it with `Sleep` or `WaitFor` when the next step
  depends on the app being frontmost.
- **Clicks without a selection** — `Click`, `RightClick`, and `MiddleClick` fall
  back to the pointer's current position when nothing is selected, enabling
  `Move` + `Click` workflows from `starting_role = "Any"`.
- **Incremental editor write-back** — non-Electron apps receive minimal diffed
  edits through `AXSelectedText` / `AXReplaceRange` with readback and retry;
  Electron-like apps still get whole-value `AXValue` writes. Qt apps are now
  treated like Electron-like ones (bootstrap wait, synthetic `Press` and
  `ShowMenu`, whole-value editor writes).
- **Multi-selection marks the anchor** — the first picked frame stays outlined
  while you choose the second end.
- **`Select` unifies the aliases** — `SelectAll` and `SelectTextPiece` are now
  aliases of `Select`, which selects the whole element or the narrowed piece.
- **Fixes** — `GoParent` draws the correct frame; dictionary HTML renders with
  proper indentation and releases memory after closing.

## v0.5.6

*November 28, 2026* · [Release notes](https://github.com/blindFS/Glyphlow/releases/tag/v0.5.6)

- `ScreenShot` clears the overlay and waits 50 ms before capturing, so the menu
  no longer ends up in the image.

## v0.5.5

*November 26, 2026* · [Release notes](https://github.com/blindFS/Glyphlow/releases/tag/v0.5.5)

- **New `GridDrag` action** — drag from the pointer's current position to the
  accepted grid cell, with sticky modifiers and button.
- **Text-piece selection** — select a narrowed word-picker piece (now the
  `Select` action).
- **In-place word picker** — word hints are drawn over the words when the
  accessibility tree provides their positions.

## Older releases

Every earlier release, with its full changelog, is on
[GitHub Releases](https://github.com/blindFS/Glyphlow/releases).
