---
title: Introduction
description: What Glyphlow is, how it works, and where to go next.
---

# A keyboard layer for macOS

Glyphlow is a small native macOS app that turns the focused window into a
keyboard-addressable surface. It reads the macOS accessibility tree — and uses
Apple VisionKit OCR for pixels the tree does not expose — overlays hint labels,
and runs actions on whatever you pick.

Think of it as a keyboard-first, open-source take on PopClip, with workflows and
a few extras that a mouse cannot do at all.

## What you can do

- **Pick anything on screen.** Text, buttons, menu items, images, scroll bars,
  check boxes, and cells get hint labels. OCR covers text inside games, canvas,
  and images.
- **Select text with two picks.** Anchor a range with `Shift`, pick both ends,
  and let Glyphlow assemble the passage between them.
- **Act without the mouse.** Copy, look up in Apple Dictionary, split into word
  hints, run your own commands, or open the selection in an external editor that
  writes changes back on save.
- **Click with sticky modifiers.** Tap `Shift`, `Ctrl`, `Alt`, or `Cmd` while
  picking a clickable target to hold it for the click. Tap `Tab` to switch the
  pick to a right click.
- **Move and drag with a recursive grid.** A 3×3 grid subdivides the focused
  window again and again until the cell is small enough.
- **Compose workflows in TOML.** Chain 26 primitive actions, gate them by
  accessibility role or app bundle id, wait for menus, and repeat as needed.
- **Drive it from the shell.** The optional `glyphlow-cli` triggers picks and
  workflows through a local Unix socket.

## How it works

1. Press the global trigger, `Option + G` by default.
2. The **dashboard** opens with targets and workflows that apply right now.
3. Pick a target — or type the key of a workflow.
4. Glyphlow traverses the focused window and draws **hint labels** over matching
   elements, or runs the workflow directly.
5. Type a hint prefix (or `/` to search by text) to pick. Glyphlow acts on the
   selection and closes the overlay.

After an element is picked, Glyphlow opens the menu for that selection: the
**Text** menu for text, the **Image** menu for images, the **Scroll** menu for
scroll bars, and the **Dashboard** menu for everything else.

## The building blocks

| Piece | What it does | Start here |
| :--- | :--- | :--- |
| Targets | Decide what kind of element to look for: text, clickable elements, inputs, images, scroll bars, raw tree, OCR. | [Using Glyphlow](/guide/using-glyphlow) |
| Hints and menus | Filter hints, search by text, multi-select, and trigger keyed menu rows. | [Using Glyphlow](/guide/using-glyphlow) |
| Configuration | One `config.toml` controls theme, keys, grid, text actions, editor, and per-app overrides. | [Configuration](/configuration/) |
| Workflows | Named key sequences made of primitive actions, optionally gated by role and app. | [Workflows](/workflows/) |
| CLI | Optional client for activating targets and running workflows from scripts. | [CLI reference](/cli) |

## Design philosophy

Glyphlow is deliberately small. It does one thing — putting keys on what you
can see and acting on it — and tries to stay out of the way the rest of the
time.

- **Lightweight by construction.** One native binary, no runtime to install, no
  helper daemon beyond the single process that waits for the trigger, and no
  dependency tree to maintain. It leaves exactly three things on disk — a config
  file, a temp file, a Unix socket — and reads your apps through the
  accessibility APIs macOS already ships.
- **Responsive, not busy.** Nothing reads the accessibility tree until you
  trigger Glyphlow, the overlay is drawn natively rather than in a web view, and
  most configuration edits apply live. A workflow pauses only when it genuinely
  needs you — a hint to pick, a grid cell to accept — and runs straight through
  otherwise.
- **Memory-lean.** Rust, no embedded browser, no per-app instrumentation, no
  plugin processes. The focused window's tree is read on demand and released
  afterwards, so Glyphlow stays small between triggers.
- **No plugin runtime.** There is no plugin API to learn, sandbox, or keep up to
  date. A text action is any command your shell can run; a workflow is a list
  of primitive actions in the same TOML file; the CLI is a separate optional
  binary that talks to the server over a Unix socket.
- **Local and native.** Glyphlow talks to macOS Accessibility and VisionKit
  directly. Nothing leaves your machine.
- **Transparent configuration.** One readable TOML file is generated on first
  run. Unknown keys are ignored, and most changes reload live.
- **Keyboard first, not keyboard only.** Everything is designed to avoid the
  trackpad, but it layers on top of the apps you already use.

## Next steps

- [Install Glyphlow and grant Accessibility access](/guide/getting-started)
- [Learn the dashboard, hints, menus, and grid](/guide/using-glyphlow)
- [Write your first workflow](/workflows/anatomy)
- [Browse the workflow cookbook](/workflows/examples)
