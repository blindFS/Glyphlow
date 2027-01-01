---
title: Text actions & editor
description: Run custom shell commands on selected text, chain their output, and edit fields in your own editor with live write-back.
---

# Text actions & editor

Two features extend what you can do with text after picking it:

- **`[[text_actions]]`** — shell commands that receive the selected text and
  can optionally replace it with their output.
- **`[editor]`** — open the selected text, or a whole input field, in your
  editor and have saves written back to the field.

Both appear in the **Text** menu (the editor also gets a row in the dashboard),
after the built-in `C` Copy, `D` Dictionary, and `S` Split rows (their default
keys; see [`[menu]`](/configuration/keys#built-in-menu-entries)). Their
keys are plain menu keys: uppercase letters, digits, or punctuation, and they
must not collide with a built-in key or start with one. See
[Menu keys and chords](/configuration/keys#menu-keys-and-chords).

## Text actions

Each action is a `[[text_actions]]` table with four required fields:

| Field | Type | Meaning |
| :--- | :--- | :--- |
| `display` | string | Label shown in the Text menu (Nerd Font glyphs allowed) |
| `key` | string | Menu key that triggers the action |
| `command` | string | Program to execute, looked up on `PATH` |
| `args` | array of strings | Arguments passed to the program |

```toml
[[text_actions]]
display = "Uppercase"
key = "U"
command = "tr"
args = ["a-z", "A-Z"]
```

### How an action runs

1. Every occurrence of `{glyphlow_text}` in each element of `args` is replaced
   with the selected text. The replacement is literal — no shell quoting is
   added.
2. `command` is spawned with the resulting arguments. Glyphlow waits for it to
   finish before doing anything else, so keep actions short-lived; for anything
   long-running, launch it in the background (`open`, `nohup`, a terminal, …).
3. Only **stdout** is captured. stderr is inherited by the Glyphlow process and
   ends up in its log.
4. What happens next depends on stdout:

| Result | Behaviour |
| :--- | :--- |
| stdout is non-empty | Trailing newlines are stripped; the output becomes the new selection (a pseudo-text piece) and the **Text menu reopens**, so you can chain another action or Copy it. |
| stdout is empty | The overlay closes, or the remaining workflow steps continue if the action was triggered from a workflow. |
| Command cannot be spawned | An error notification shows the command and arguments. |

The exit status itself is not checked: a failing command that prints nothing
just closes the menu. Use non-empty stdout to signal "replace the selection",
and empty stdout for side effects such as opening a URL.

### Passing text safely

Because `{glyphlow_text}` is substituted verbatim, putting it inside a
double-quoted shell string breaks on quotes, `$`, backticks, and backslashes.
The robust pattern is to pass the text as a **positional argument** to `bash -c`
and reference it as `$1`:

```toml
[[text_actions]]
display = "Search Google"
key = "G"
command = "bash"
args = [
  "-c",
  "open \"https://google.com/search?q=$(printf %s \"$1\" | jq -sRr @uri)\"",
  "_",
  "{glyphlow_text}",
]
```

Here `_` becomes `$0`, the selected text becomes `$1`, `printf %s` passes it
through untouched, and `jq -sRr @uri` percent-encodes it. Nothing in the
selection is ever parsed by the shell.

::: tip Why not embed the text in the script?
The common shortcut is a heredoc inside `args`:

```toml
args = ["-c", """
open "https://google.com/search?q=$(cat << 'EOF' | jq -sRr @uri
{glyphlow_text}
EOF
)"
"""]
```

It works for ordinary prose, but a selection containing a line that is exactly
`EOF` terminates the heredoc early. Prefer the positional-argument form.
:::

### Examples

**Open Wikipedia**

```toml
[[text_actions]]
display = "Wikipedia"
key = "W"
command = "bash"
args = [
  "-c",
  "open \"https://en.wikipedia.org/wiki/Special:Search/$(printf %s \"$1\" | jq -sRr @uri)\"",
  "_",
  "{glyphlow_text}",
]
```

**Translate with Google Translate**

```toml
[[text_actions]]
display = "Translate to Chinese"
key = "T"
command = "bash"
args = [
  "-c",
  "open \"https://translate.google.com/?sl=auto&tl=zh-CN&op=translate&text=$(printf %s \"$1\" | jq -sRr @uri)\"",
  "_",
  "{glyphlow_text}",
]
```

**Transform and replace the selection**

Any command that reads stdin and writes stdout can skip `{glyphlow_text}`
entirely — the selection is not piped automatically, so use `printf` or pass it
as `$1`:

```toml
# Lowercase the selection: output replaces it
[[text_actions]]
display = "Lowercase"
key = "L"
command = "bash"
args = ["-c", "printf %s \"$1\" | tr '[:upper:]' '[:lower:]'", "_", "{glyphlow_text}"]

# URL-encode the selection, leaving the encoded text selected for Copy
[[text_actions]]
display = "URL Encode"
key = "E"
command = "bash"
args = ["-c", "printf %s \"$1\" | jq -sRr @uri", "_", "{glyphlow_text}"]
```

**Speak the selection (no replacement)**

`say` reads from stdin when given no message argument, and prints nothing, so
the overlay simply closes when it is done:

```toml
[[text_actions]]
display = "Speak"
key = "P"
command = "bash"
args = ["-c", "printf %s \"$1\" | say", "_", "{glyphlow_text}"]
```

**Chaining**

Because non-empty stdout reopens the Text menu, actions compose:

1. Select `hello world` in any app, open the dashboard, pick it as text.
2. Press `E` (URL Encode) → the selection becomes `hello%20world` and the Text
   menu stays open.
3. Press `C` (Copy) → the encoded text is on the clipboard.

## External editor

The `[editor]` table configures one editor command. It adds a row to the
dashboard (pick an input field to edit) and to the Text menu (edit the selected
text).

```toml
[editor]
display = "Editor"
key = "V"
command = "open"
args = ["-a", "Zed", "{glyphlow_temp_file}"]
```

| Field | Type | Meaning |
| :--- | :--- | :--- |
| `display` | string | Label shown in the menus |
| `key` | string | Menu key (Dashboard and Text menus) |
| `command` | string | Program to run |
| `args` | array of strings | Arguments; `{glyphlow_temp_file}` is replaced with the temp file path |

All four fields are required. Without an `[editor]` table no editor row is shown
and `V` is unused unless you assign it elsewhere.

### How editing works

1. Glyphlow writes the text into the temporary file
   `$XDG_CACHE_HOME/glyphlow/tempfile.md` (or `~/.cache/glyphlow/tempfile.md`),
   truncating whatever was there.
2. It spawns `command` with each `{glyphlow_temp_file}` in `args` replaced by
   that path. For example, `open -a Zed /Users/you/.cache/glyphlow/tempfile.md`.
3. A file watcher (200 ms debounce) watches the temp file. Every save in your
   editor is read back and applied to the original input field.
4. When the editor process exits, the overlay deactivates.

### What gets written back

Write-back is deliberately conservative. Glyphlow only writes into an
accessibility element when the editing session is tied to a **whole text field**:

| Opened from | Target | Write-back |
| :--- | :--- | :--- |
| Dashboard editor row, field picked | That `AXTextField`/`AXTextArea`/`AXComboBox` | Yes — the field's entire value is replaced with the file contents |
| Text menu editor row on a text field whose selected text is the whole field value | That field | Yes |
| Text menu editor row on static text, OCR/clipboard text, a partial selection, or a word-picker piece | None | No — the editor is a scratch buffer |

The file is seeded with the text plus the editor's usual trailing newline;
Glyphlow trims trailing newlines before comparing and writing back.

For Electron-like apps (Electron, Chrome, Chromium, Edge, Brave, Avalonia, Qt),
Glyphlow writes the whole value through `AXValue` and verifies it by reading the
field back. For other apps it computes a minimal diff and applies ranged edits
through the `AXSelectedText` and `AXReplaceRange` channels, preferring the one
the element supports, reading back after each attempt and retrying with the
other channel if needed. Failures are logged as warnings and do not crash
anything; the next save simply tries again.

Saves happen on every file change, so a save in the editor updates the field
while the editor is still open. The write-back target is kept while other
Glyphlow actions run, and a new editor launch retires the previous target before
touching the temp file.

### Editor examples

**Zed**

```toml
[editor]
display = "Zed"
key = "V"
command = "open"
args = ["-a", "Zed", "{glyphlow_temp_file}"]
```

**Zed with `--wait`** — the `zed` CLI blocks until the window closes, so the
overlay stays up for the whole editing session. With `open -a`, the spawned
process exits immediately and the overlay deactivates right away (writes still
land in the field as you save):

```toml
[editor]
display = "Zed"
key = "V"
command = "/opt/homebrew/bin/zed"
args = ["--wait", "{glyphlow_temp_file}"]
```

**Visual Studio Code**

```toml
[editor]
display = "VS Code"
key = "V"
command = "code"
args = ["--wait", "{glyphlow_temp_file}"]
```

**Neovim in a new Ghostty window**

```toml
[editor]
display = "Neovim"
key = "V"
command = "open"
args = ["-na", "Ghostty", "--args", "-e", "nvim", "{glyphlow_temp_file}"]
```

**tmux window**

```toml
[editor]
display = "Neovim (tmux)"
key = "V"
command = "tmux"
args = ["new-window", "-t", "dev", "nvim {glyphlow_temp_file}"]
```

::: tip Choosing a key
By default, in the Text menu `C`, `D`, and `S` are taken by Copy, Dictionary,
and Split, and in the dashboard `T`, `P`, `S`, `I`, `M`, `E`, and `O` are built
in (you can remap any of them under [`[menu]`](/configuration/keys#built-in-menu-entries)).
`V` is the conventional choice for the editor and does not collide with either.
:::
