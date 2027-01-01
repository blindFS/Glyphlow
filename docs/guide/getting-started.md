---
title: Getting started
description: Install Glyphlow with Homebrew, Nix, or Cargo, grant permissions, and trigger it for the first time.
---

# Getting started

Glyphlow is a macOS app. It needs **Accessibility** permission to read and act on
UI elements. OCR and screenshots use ScreenCaptureKit, so macOS may also ask for
**Screen Recording** access the first time you use those features.

## Install

::: code-group

```bash [Homebrew]
brew tap blindfs/tools
brew install glyphlow
brew services start glyphlow
```

```nix [Nix / home-manager]
# flake.nix
inputs = {
  # ...
  glyphlow.url = "github:blindFS/Glyphlow";
  glyphlow.inputs.nixpkgs.follows = "nixpkgs";
};

# home-manager module
imports = [ inputs.glyphlow.homeManagerModules.glyphlow ];

programs.glyphlow = {
  enable = true;
  settings = {
    # Any config.toml options go here.
  };
  # Optional: also install glyphlow-cli
  cli.enable = true;
};
```

```bash [From source]
git clone https://github.com/blindFS/Glyphlow.git
cd Glyphlow
cargo build --release

# Binaries land in target/release/
./target/release/glyphlow
```

:::

The Homebrew one-liner `brew install blindfs/tools/glyphlow` does the tap and
install in one step. `glyphlow-cli` is packaged separately:

```bash
brew install glyphlow-cli
```

## Grant permissions

1. Start Glyphlow (`brew services start glyphlow` for Homebrew, or launch the
   binary / Nix-managed service).
2. macOS prompts for **Accessibility** access. Open **System Settings → Privacy &
   Security → Accessibility** and enable Glyphlow. Restart it if it was already
   running.
3. The first time you use **Image OCR** or **ScreenShot**, macOS may ask for
   **Screen Recording** access. Grant it and restart Glyphlow if captures fail.

If Accessibility is not granted, the server logs
`Accessibility permissions not granted.` and exits.

## First run

1. Press `Option + G` (`ALT + G`) to open the dashboard.
2. Press `T` to look for text, `P` for clickable elements, `I` for inputs, `M`
   for images, or `S` for scroll bars.
3. Hints appear over matching elements. Type the hint label — for example `A` or
   `XA` — to pick one. You can also press `/` and search by element text.
4. After picking, use the menu that appears. For text, `C` copies, `D` opens the
   dictionary, and `S` splits the text into word hints.

These are the default built-in keys; every built-in row's key and label can be
remapped under [`[menu]`](/configuration/keys#built-in-menu-entries) (see
[Default menu entries](/reference/default-menu)).

On first launch Glyphlow writes a complete default configuration file to:

```text
$XDG_CONFIG_HOME/glyphlow/config.toml
# or, when XDG_CONFIG_HOME is unset:
~/.config/glyphlow/config.toml
```

Open that file to customize Glyphlow. See [Configuration](/configuration/) for
every option.

## Try a workflow

The default configuration includes eight workflows. With nothing selected, open
the dashboard and press:

| Key | Workflow | What happens |
| :--- | :--- | :--- |
| `G` | Grid Click | A recursive grid opens over the focused window. Pick a cell with `U I O / J K L / N M /`, then press `Enter` to move the pointer there and click. |
| `R` | ScreenShot | Captures the focused window (or the current selection) to the clipboard. |
| `C` | Read Clipboard | Opens the clipboard text in the Text menu. |

Select an image with `M`, then press `C` for **Copy** or `L` for **Copy Link**.
Select an editable field with `I` or text with `T`; a `TextField` selection offers
the `PR` **ProofRead** workflow.

::: tip
Workflows are defined in the same `config.toml`. Defining any `[[workflows]]`
table replaces the entire built-in list — see [Workflows](/workflows/#replacing-the-defaults).
:::

## Verify your setup

```bash
# List the workflows Glyphlow sees (reads config locally, no server needed)
glyphlow-cli workflow list

# Ask the running server to list nothing but trigger a clickable pick
glyphlow-cli activate clickable
```

If `glyphlow-cli` reports that it cannot connect, the server is not running or
uses a different `XDG_CACHE_HOME`.

## Next steps

- [Using Glyphlow](/guide/using-glyphlow) — dashboard, hints, menus, grid, and
  text tools.
- [Configuration overview](/configuration/) — file format, live reload, and
  restart rules.
- [Workflow overview](/workflows/) — how workflows are gated and triggered.
