<div align="center">
  <img src="assets/icon.svg" width="100" />

# Glyphlow

[![Build
Status](https://github.com/blindFS/Glyphlow/actions/workflows/test.yml/badge.svg)](https://github.com/blindFS/Glyphlow/actions/workflows/test.yml)
[![GitHub release (latest by date)](https://img.shields.io/github/v/release/blindFS/Glyphlow)](https://github.com/blindFS/Glyphlow/releases)
[![GitHub license](https://img.shields.io/github/license/blindFS/Glyphlow)](https://github.com/blindFS/Glyphlow/blob/main/LICENSE)
[![Website](https://img.shields.io/badge/website-2cb3ed)](https://www.farseer.fun/Glyphlow/)
</div>

## Towards a Mouse Free UX for Most APPs on macOS

This tiny tool aims to ease the pain of

1. Mouse selection (mainly text)
2. Selecting actions in the pop-up menu after right clicking
3. Recurring tasks given selected text

- You can think of it as a purely keyboard and open-source version of
[PopClip](https://www.popclip.app/) with some extra utility features.
- And it allows you to interact with some UI text that is not
even possible to select using a mouse.
Like those in a video game or in a button.

## Demo

### Text Manipulation

Text can be extracted from either UI elements or Apple VisionKit OCR results


[![demo](assets/recordings/cuno.gif)](https://github.com/user-attachments/assets/9ec1e79c-568f-4458-8b2f-9c95b6aaf541)

### Image Copying and Input Text Editing

For users who are not satisfied with the default text editing experiences of editable
text fields, this app allows you to edit them in your favorite editor,
and automatically sync the saved content back to the UI element.

[![demo](assets/recordings/prompt.gif)](https://github.com/user-attachments/assets/b271c339-9733-4caa-b339-24959884af8f)

### Multi-selection

1. Toggle multi-selection mode on (Shift key)
2. Select starting/ending piece of text
3. Select the other side, and the program will automatically guess the
paragraph of intention

Here's an example of how to select and translate the lyrics in Apple Music.

[![demo](assets/recordings/multi-selection.gif)](https://github.com/user-attachments/assets/1acdabeb-bafb-4195-a3f9-ff75cb52d148)

#### Precise selection

If you want to select a specific sub-piece of text in an identified element,
you can

1. Split the whole context into pieces, the interface of word picker will pop up
2. Toggle multi-selection mode on within the word picker
3. Select both sides according to the hint keys

<img src="./assets/recordings/word-picker.png" width="300">

### Sticky modifiers

While picking a hint or moving with the Grid, tapping `Shift`, `Ctrl`, `Alt` or
`Cmd` holds that modifier for the pick, so a button can be reached the way
`Shift + click`, `Ctrl + click` or `Ctrl + Alt + click` would. On a text target,
`Shift` keeps its multi-selection meaning instead.

Tapping `Tab` on a clickable target switches the pick to a right click.

### Workflow

Users can define their own workflows in terms of sequences
of primitive actions.

For instance, with the following configuration snippet,
we can swiftly execute the utilities of the apple intelligence writing tool.

[![demo](assets/recordings/workflow.gif)](https://github.com/user-attachments/assets/3f16cc2b-4963-4cad-956d-4d0c9da5a548)

```toml
[[workflows]]
display = " Rewrite"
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

For consecutive clicks without interacting with the main menu again and again.

```toml
[[workflows]]
actions = [{ Repeat = [99, ["GridMove", "Click"]] }]
display = "󰋁 Grid Click"
key = "G"
starting_role = "Window"

[[workflows]]
actions = [{ Repeat = [99, [{ Activate = "Clickable" }, { Sleep = 1000 }]] }]
display = " 99 Hint Press"
key = "9"
starting_role = "Window"
```

To jump to another app, by bundle id. `OpenApp` opens it when it is not running
and switches to it otherwise; it needs no selection, so pair it with
`starting_role = "Any"`.

```toml
[[workflows]]
actions = [{ OpenApp = "com.apple.Safari" }]
display = "󰖟 Safari"
key = "S"
starting_role = "Any"
```

The list is not merged with the defaults: defining `[[workflows]]` replaces the
built-in ones, so repeat any default you still want to keep.

### Other Features

- UI element tree exploring mode (E)
  - Useful for debugging and screenshot taking
- Apple Dictionary support in simple pop-up window
  - Avoids the hassle of opening the dictionary app, like what PopClip will do
  - Dictionary CSS is respected to make the text more readable

<img src="./assets/recordings/dict-view.png" width="300">

- Easily extensible text actions, please refer to the [Configuration](#configuration) section
  - Avoids the hassle of plugin management, easier to share across devices
- Act on text from clipboard
- Customizable theme

## Getting Started

### Homebrew

<details>

1. Install with brew tap and start the service

```bash
brew tap blindfs/tools
brew install glyphlow
brew services start glyphlow
```

2. Grant accessibility permission to it
3. Press the global trigger (defaults to "ALT + g") to start

</details>

### Nix

<details>

1. Add another input to your system flake file

```nix
  inputs = {
    # ...
    # glyphlow
    glyphlow.url = "github:blindFS/Glyphlow";
    glyphlow.inputs.nixpkgs.follows = "nixpkgs";
  };
```

2. Add the following to your home-manager configuration

```nix
imports = [
  inputs.glyphlow.homeManagerModules.glyphlow
];

programs.glyphlow = {
  enable = true;
  settings = {
    # ...
  };
  # Optional: also install glyphlow-cli, the command line client
  cli.enable = true;
};
```

Here's an [example](https://github.com/blindFS/modern-dot-files/blob/main/nix/modules/home/glyphlow.nix)
written in [dendritic pattern](https://github.com/mightyiam/dendritic).

3. Grant accessibility permission to it
4. Press the global trigger (defaults to "ALT + g") to start

</details>

## Purging

This app is designed to be lean and clean, it only generates 3 files:

1. A configuration file `$XDG_CONFIG_HOME/glyphlow/config.toml` or
`~/.config/glyphlow/config.toml` if the env-var is not set.
2. A cache file for temporary editing: `$XDG_CACHE_HOME/glyphlow/tempfile.md`
or `~/.cache/glyphlow/tempfile.md`.
3. A Unix socket used by `glyphlow-cli`:
`$XDG_CACHE_HOME/glyphlow/glyphlow.socket` or
`~/.cache/glyphlow/glyphlow.socket`. It is recreated every time the server
starts.

macOS also keeps one directory for it: `~/Library/Caches/glyphlow/`, where
CoreML compiles the OCR models on first use. Safe to delete, at the cost of
recompiling on the next OCR.

## Configuration

A comprehensive configuration file is generated when you run this app at the first time.

Unknown keys are ignored rather than rejected, so a misspelled option silently
keeps its default instead of failing to load.

<details>
<summary><b>Full List of Configuration Options</b></summary>

### General Options

| Name | Description | Default Value |
| :--- | :--- | :--- |
| `global_trigger_key` | Global hotkey to trigger the app | `ALT + G` |
| `keybindings` | Keys of the built-in menu rows, see [Keybinding Options](#keybinding-options) | `[Default Keybindings]` |
| `menu_labels` | Display text of the built-in menu rows, see [Menu Label Options](#menu-label-options) | `[Default Menu Labels]` |
| `editor` | External editor command for editing text fields | `None` |
| `text_actions` | Custom text actions (e.g., search, translate) | `[]` |
| `workflows` | Sequences of primitive actions for specific UI roles | `[Default Workflows]` |
| `scroll_distance` | Relative distance to scroll when using scroll actions | `0.05` |
| `hide_scrolling_menu` | Whether to hide the menu when scrolling | `false` |
| `hide_covered_elements` | Whether to hide invisible/covered elements when there's overlapping detected. (Press ⌫ to redraw false positives) | `true` |
| `element_min_width` | Minimum width for UI elements to be considered | `15` |
| `element_min_height` | Minimum height for UI elements to be considered | `15` |
| `image_min_size` | Minimum size (width/height) for images | `20` |
| `colored_frame_min_size` | Minimum size for frames to be colored differently | `200` |
| `ocr_languages` | Languages to use for OCR (Apple VisionKit) | `["en-US"]` |
| `dictionaries` | Dictionary names for the built-in dictionary lookup | `["New Oxford American Dictionary"]` |
| `visibility_checking_level` | Rigor level for checking if an element is visible (`Loosest`, `Loose`, `Medium`, `Strict`) | `Loose` |
| `electron_initial_wait_ms` | Delay for Electron-based apps to bootstrap | `100` |
| `hint_keys` | Keys used to label hints, in assignment order | `ABCDEFGHIJKLMNOPQRSTUVWXYZ` |
| `apps` | Per-app overrides keyed by bundle id, see [Per-App Overrides](#per-app-overrides) | `{}` |

### Theme Options

| Name | Description | Default Value |
| :--- | :--- | :--- |
| `theme.hint_font` | Font used for hint keys | `Andale Mono:12` |
| `theme.hint_margin_size` | Margin around the hint text | `3` |
| `theme.hint_bg_color` | Background color of hint box | $\color{#769ff0}{\blacksquare}$ |
| `theme.hint_fg_color` | Foreground (text) color of hint box | $\color{#111726}{\blacksquare}$ |
| `theme.hint_hl_color` | Faded color of matching prefixes | $\color{#111726}{\blacksquare}$ |
| `theme.menu_font` | Font used for the menu | `Andale Mono:20` |
| `theme.menu_margin_size` | Margin around the menu window | `10` |
| `theme.menu_bg_color` | Background color of the menu | $\color{#111726}{\blacksquare}$ |
| `theme.menu_fg_color` | Foreground (text) color of the menu | $\color{#a3aed2}{\blacksquare}$ |
| `theme.menu_hl_color` | Highlight color of the menu keys | $\color{#769ff0}{\blacksquare}$ |
| `theme.menu_text_hl_color` | Highlight color of the text a menu acts on | $\color{#9ece6a}{\blacksquare}$ |
| `theme.menu_header_hl_color` | Highlight color of menu headers and warnings | $\color{#e0af68}{\blacksquare}$ |
| `theme.menu_error_hl_color` | Highlight color of error messages | $\color{#f7768e}{\blacksquare}$ |
| `theme.frame_colors` | Colors used for large UI element frames | [ $\color{#e0af68}{\blacksquare}$, $\color{#9ece6a}{\blacksquare}$, $\color{#bb9af7}{\blacksquare}$, $\color{#f7768e}{\blacksquare}$ ] |
| `theme.shadow_color` | Color of the shadow behind hints, grid labels and menus | $\color{#414868}{\blacksquare}$ |
| `theme.enable_animation` | Animations for mouse events | `true` |

### Keybinding Options

Keys are plain strings matched as typed prefixes, like workflow keys: letters must be uppercase, and multi-character chords such as `GG` work. `image_ocr` is shared by the Dashboard and Image menus. Changing a key applies live, and a key that collides with an earlier row is shadowed.

| Name | Description | Default Value |
| :--- | :--- | :--- |
| `keybindings.text` | Dashboard: Text | `T` |
| `keybindings.press` | Dashboard: Press | `P` |
| `keybindings.scroll_bar` | Dashboard: ScrollBar | `S` |
| `keybindings.input` | Dashboard: Input | `I` |
| `keybindings.image` | Dashboard: Image | `M` |
| `keybindings.element_explorer` | Dashboard: Element Explorer | `E` |
| `keybindings.image_ocr` | Dashboard and Image: Image OCR | `O` |
| `keybindings.copy` | Text: Copy | `C` |
| `keybindings.dictionary` | Text: Dictionary | `D` |
| `keybindings.split` | Text: Split | `S` |
| `keybindings.scroll_down` | Scroll: Down/Right | `J` |
| `keybindings.scroll_up` | Scroll: Up/Left | `K` |
| `keybindings.scroll_increase` | Scroll: Distance Increase | `I` |
| `keybindings.scroll_decrease` | Scroll: Distance Decrease | `D` |
| `keybindings.scroll_top` | Scroll: Top | `GG` |
| `keybindings.scroll_bottom` | Scroll: Bottom | `󰘶G` |

### Menu Label Options

Display text of the built-in menu rows. Any string is accepted, including Nerd Font glyphs; the field names match `keybindings`, and `image_ocr` is shared by the Dashboard and Image menus. Changes apply live.

| Name | Description | Default Value |
| :--- | :--- | :--- |
| `menu_labels.text` | Dashboard: Text | `󰦨 Text` |
| `menu_labels.press` | Dashboard: Press | `󰳽 Press` |
| `menu_labels.scroll_bar` | Dashboard: ScrollBar | `󱕒 ScrollBar` |
| `menu_labels.input` | Dashboard: Input | `󰊄 Input` |
| `menu_labels.image` | Dashboard: Image | `󰋩 Image` |
| `menu_labels.element_explorer` | Dashboard: Element Explorer | `󰙅 Element Explorer` |
| `menu_labels.image_ocr` | Dashboard and Image: Image OCR | `󱄺 Image OCR` |
| `menu_labels.copy` | Text: Copy | `⮺ Copy` |
| `menu_labels.dictionary` | Text: Dictionary | `◫ Dictionary` |
| `menu_labels.split` | Text: Split | `󰃻 Split` |
| `menu_labels.scroll_down` | Scroll: Down/Right | `> Down/Right` |
| `menu_labels.scroll_up` | Scroll: Up/Left | `< Up/Left` |
| `menu_labels.scroll_increase` | Scroll: Distance Increase | `+ Distance Increase` |
| `menu_labels.scroll_decrease` | Scroll: Distance Decrease | `- Distance Decrease` |
| `menu_labels.scroll_top` | Scroll: Top | `󰢦 Top` |
| `menu_labels.scroll_bottom` | Scroll: Bottom | `󰢢 Bottom` |

### Grid Options

| Name | Description | Default Value |
| :--- | :--- | :--- |
| `grid.rows` | Number of rows per grid level | `3` |
| `grid.cols` | Number of columns per grid level | `3` |
| `grid.keys` | Keys labelling the cells, in reading order | `UIOJKLNM/` |
| `grid.font` | Font used for the grid badges | `Andale Mono:12` |
| `grid.grid_color` | Color of the grid lines | `#c0caf560` |
| `grid.badge_bg_color` | Background color of the cell badges | `#769ff0d0` |
| `grid.badge_fg_color` | Foreground (text) color of the cell badges | `#111726ff` |

</details>

### Per-App Overrides

Some settings can be overridden per app through the `apps` table, keyed by
the app's bundle id (quote the key, since it contains dots). Only the fields
listed in an app's table are overridden; everything else keeps its global
value. The overrides take effect while that app is focused and are reverted
when you switch to another app.

You can find an app's bundle id with
`osascript -e 'id of app "Safari"'`.

```toml
[apps."com.apple.Safari"]
visibility_checking_level = "Strict"
scroll_distance = 0.1

[apps."com.hnc.Discord"]
hide_covered_elements = false
element_min_width = 10
element_min_height = 10
```

Overridable fields: `scroll_distance`, `hide_covered_elements`,
`element_min_width`, `element_min_height`, `image_min_size`,
`colored_frame_min_size`, `visibility_checking_level`.

### Example

And here's how I configure it to perform those actions shown in the demo videos.

<details>
<summary>An example of TOML configuration file</summary>

```toml
colored_frame_min_size = 100
element_min_width = 15
element_min_height = 15
ocr_languages = [
  "zh-Hans",
  "ja-JP",
  "en-US",
]
dictionaries = [
  "牛津英汉汉英词典",
  "New Oxford American Dictionary",
]

[[text_actions]]
display = "󰊭 Google Search"
key = 'G'
command = "bash"
args = ["-c", """
open "https://google.com/search?q=$(cat << 'EOF' | jq -sRr @uri
{glyphlow_text}
EOF
)"
"""]

[[text_actions]]
display = "󰖬 Wikipedia Search"
key = 'W'
command = "bash"
args = ["-c", """
open "https://en.wikipedia.org/wiki/Special:Search/$(cat << 'EOF' | jq -sRr @uri
{glyphlow_text}
EOF
)"
"""]

[[text_actions]]
display = "󰊿 Goolge Translate -> zh_cn"
key = 'T'
command = "bash"
args = ["-c", """
open "https://translate.google.com/?sl=auto&tl=zh_cn&text=$(cat << 'EOF' | jq -sRr @uri
{glyphlow_text}
EOF
)&op=translate"
"""]

[editor]
display = " Editor"
key = 'V'
# command = "tmux"
# args = ["new-window", "-t", "dev", "^open -a Ghostty; ^nvim {glyphlow_temp_file}"]
command = "open"
args = ["-a", "Zed", "{glyphlow_temp_file}"]

[theme]
hint_font = "AndaleMono:16"
menu_font = "IosevkaTerm Nerd Font Mono:26"
```

</details>

## Command Line Interface

`glyphlow-cli` drives a running server, so Glyphlow can also be triggered
in alternative ways. It is packaged **separately** from the server, so
you can install it only when you want it:

- **Nix**: set `programs.glyphlow.cli.enable = true` (see the Nix section above),
  or install the `glyphlow-cli` flake package directly.
- **Homebrew**: `brew install glyphlow-cli`
- **Release archive**: `glyphlow-cli.tar.gz` from the
  [releases page](https://github.com/blindFS/Glyphlow/releases).

```bash
# Activate elements of a kind, then pick one from the overlay hints
glyphlow-cli activate clickable # buttons, menu items, ...
glyphlow-cli activate text      # static text
glyphlow-cli activate image     # images
...

# Inspect the configured workflows
glyphlow-cli workflow list

# Run one, matched by (a fragment of) its display name
glyphlow-cli workflow run proofread

# Emit a completion script for your shell
glyphlow-cli complete zsh
```

## Acknowledgements

This project is inspired by

1. [Neru](https://github.com/y3owk1n/neru)
2. [PopClip](https://www.popclip.app/)
3. [Smartisan Big Bang](https://github.com/SmartisanTech/android)
