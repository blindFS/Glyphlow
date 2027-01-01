---
title: Troubleshooting
description: Fixes for common install, permission, config, CLI, OCR, editor, and text action problems.
---

# Troubleshooting

Start with the obvious checks: the server is running, Accessibility permission
is granted, and `config.toml` parses. Then find the symptom below.

## The server does not start or exits immediately

- **Accessibility permission.** On startup Glyphlow asks macOS for permission
  and exits if it is not granted. Open **System Settings → Privacy & Security →
  Accessibility** and enable `glyphlow` (or the terminal/launcher that starts
  it). Restart the service afterwards:

  ```bash
  brew services restart glyphlow
  ```

- **Two servers running.** Each start removes and recreates the socket file, so
  a second `glyphlow` takes over the socket path and the first keeps running
  invisibly (double overlays, duplicate hotkeys). Make sure only one is running;
  stop stray processes or the old service before starting another.
- **Run it in the foreground** to see the error:

  ```bash
  RUST_LOG=debug glyphlow
  ```

## The global trigger does nothing

- Confirm the service is running (`brew services list`).
- Check that the trigger in `config.toml` is valid. Key bindings only accept
  `A`–`Z` and `ALT`, `CTRL`, `META`, `SHIFT`, `SPACE` joined with ` + `. A
  malformed binding makes the whole config fail to parse, and the server falls
  back to defaults (or keeps the old config on reload).
- Another app may already own the shortcut. Try the default `ALT + G` or a
  different letter.
- Test the pipeline with `glyphlow-cli activate clickable`; if the picker opens,
  the problem is the trigger key, not the server.

## Config edits do not seem to apply

- **Need a restart?** Changing the trigger key, editor key, text action keys, or
  workflow keys (including adding/removing workflows) triggers the notification
  "Restart the app to apply full changes". Run `brew services restart glyphlow`.
  Built-in menu keys and labels under `[menu]` apply live.
- **Parse error?** A notification beginning `Failed to parse config file, using
  default config instead. Error: …` names the TOML problem, and the previous
  config stays active. Run `glyphlow-cli workflow list` to see the parse error in
  the terminal without involving the server.
- **Silent no-op?** Unknown keys are ignored on purpose, so a typo keeps the
  default. Compare against the reference pages.
- **TOML ordering:** top-level keys placed after a `[table]` header become part
  of that table. Keep all top-level scalars at the top of the file.

Common parse errors and what they mean:

| Message | Fix |
| :--- | :--- |
| `Invalid key: …` | A key binding contains something other than `A`–`Z`, `ALT`, `CTRL`, `META`, `SHIFT`, `SPACE` (for example `CTRL + 1`). |
| `Invalid color: …` | Use `#rrggbb` or `#rrggbbaa`. |
| `Failed to find font with name …` | Use an installed macOS font name. |
| `missing field \`command\`` / `\`args\`` / `\`display\`` / `\`key\`` | `[[text_actions]]` and `[editor]` require all four fields. |
| `missing field \`actions\`` / `\`display\`` / `\`key\`` | Every `[[workflows]]` requires these. |
| `missing field \`key\`` / `\`label\`` | Each `[menu.<entry>]` table requires both `key` and `label`; omit the table to keep its default. |
| `unknown variant …` | Check the spelling of `starting_role`, an action name, or `Activate` target. |

## A workflow or key does not fire

See [Debugging workflows](/workflows/debugging#common-problems). The usual
causes are a `starting_role` mismatch, an app restriction in `valid_app_ids`, a
key shadowed by a built-in, a lowercase letter key, or a workflow that has not
been loaded because a restart is pending.

## Nothing is found on screen

- The app may not expose its elements to accessibility at all. Check with
  Element Explorer (`E`).
- Tune `visibility_checking_level` and the minimum sizes, globally or in
  [`[apps."bundle.id"]`](/configuration/app-overrides).
- The first traversal of a newly launched Electron-like app may come up empty;
  raise `electron_initial_wait_ms` (for example `300`). The wait runs once per
  app process, just before the first accessibility traversal.
- Some content is a rendered canvas or image with no text nodes; use Image OCR
  (`O`) or the `ocr` CLI kind instead.

## OCR or screenshot problems

- **"Compiling OCR models for the first time, try again in a few seconds."**
  Normal on the first OCR run. Run it again.
- **"OCR failed" / screenshot failure.** ScreenCaptureKit needs **Screen
  Recording** permission for Glyphlow in System Settings → Privacy & Security.
- **Wrong language.** Set `ocr_languages`, for example
  `["zh-Hans", "ja-JP", "en-US"]`. The order is a preference order.
- **Empty OCR result.** Try a larger region or a clearer image.

## Dictionary lookup

- "No definition found." means none of the dictionaries in `dictionaries` has
  an entry for the selected text. Add the dictionary you expect, for example
  `dictionaries = ["牛津英汉汉英词典", "New Oxford American Dictionary"]`.
  Dictionary names must match the ones installed in the Dictionary app.

## `glyphlow-cli` cannot connect

```text
glyphlow-cli: could not connect to the Glyphlow server at /Users/you/.cache/glyphlow/glyphlow.socket: … (is `glyphlow` running?)
```

- The server is not running, or runs under a different user/HOME.
- The service and your shell disagree on `HOME` or `XDG_CACHE_HOME`, so they
  resolve different socket paths. Run both with the same environment, or check
  where the socket actually is:

  ```bash
  ls -l "${XDG_CACHE_HOME:-$HOME/.cache}/glyphlow/glyphlow.socket"
  ```

- Exit code `0` does not mean the action succeeded — watch the on-screen
  notification for server-side errors such as an unknown workflow name or an app
  restriction.

## Text actions do nothing or fail to spawn

- **`command` not found.** Apps launched by `brew services` / launchd get a
  minimal `PATH` (often just `/usr/bin:/bin:/usr/sbin:/sbin`). Use absolute
  paths in `args` and in `command` (for example `/opt/homebrew/bin/jq`), or call
  `/bin/bash -c` and set `PATH` yourself.
- **The command blocks the overlay.** Text actions run synchronously. Anything
  long-running should be launched in the background (`open`, `&`, a terminal).
- **The selection is mangled.** Do not paste `{glyphlow_text}` into a
  double-quoted shell string; pass it as a positional argument (`$1`) as shown
  in [Passing text safely](/configuration/text-actions#passing-text-safely).
- **Nothing replaced.** Replacement only happens when the command writes
  **non-empty stdout**. Empty stdout just closes the menu (or resumes the
  workflow). stderr is not captured; check the server log for command errors.

## The editor does not write back

- Write-back only happens when editing a **whole input field**: the dashboard
  editor row on a picked `AXTextField`/`AXTextArea`/`AXComboBox`, or the Text
  menu editor on a text field whose selected text is its entire value. Editing
  static text, OCR/clipboard text, or a partial selection opens a scratch buffer
  with no write-back.
- The file watcher fires 200 ms after a save; give the editor a moment and make
  sure it actually writes the same file (`{glyphlow_temp_file}` was replaced in
  `args`).
- Some apps reject accessibility writes. With `RUST_LOG=debug glyphlow` you can
  see messages like "The app rejected the editor save." or "The app did not
  apply the editor save in full." Try focusing the field first (the dashboard
  flow already does) or use a different app flow.

## Everything else: get the logs

```bash
RUST_LOG=debug glyphlow
```

Run the server manually in a terminal, reproduce the problem, and read the
debug lines: traversals log their target, menus log shadowed keys, and workflow
failures are logged at the level they are shown on screen.
