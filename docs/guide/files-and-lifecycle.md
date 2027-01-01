---
title: Files & live reload
description: The three files Glyphlow creates, what happens at startup, how live reload works, and how to purge everything.
---

# Files & live reload

Glyphlow is deliberately small on disk: one config file, one temp file for the
editor, and one Unix socket. macOS also keeps a CoreML cache for OCR.

## Files Glyphlow creates

| File | Path | Purpose |
| :--- | :--- | :--- |
| Config | `$XDG_CONFIG_HOME/glyphlow/config.toml` or `~/.config/glyphlow/config.toml` | All settings |
| Temp file | `$XDG_CACHE_HOME/glyphlow/tempfile.md` or `~/.cache/glyphlow/tempfile.md` | Editor buffer watched for write-back |
| Socket | `$XDG_CACHE_HOME/glyphlow/glyphlow.socket` or `~/.cache/glyphlow/glyphlow.socket` | `glyphlow-cli` requests |
| OCR model cache | `~/Library/Caches/glyphlow/` | CoreML compilation cache created by macOS on first OCR |

`XDG_CONFIG_HOME` and `XDG_CACHE_HOME` win over `~/.config` and `~/.cache` when
set. Glyphlow creates the `glyphlow` directories if they are missing.

The config file is only written **once**, when it does not exist yet: Glyphlow
generates a complete default file and loads it. After that, the file is yours —
Glyphlow never rewrites it on config changes.

## Startup sequence

When `glyphlow` starts:

1. Logging is initialized from `RUST_LOG`, defaulting to `Info`.
2. Accessibility permission is checked. If it is not granted, macOS is asked to
   show the prompt and the server **exits** (it does not keep running).
3. The config path is resolved and its directory created. The file is loaded, or
   a default one is written if it is missing. If the file exists but fails to
   parse, the error is logged and the server runs on the built-in defaults
   without touching your file.
4. The temp file is created (or truncated) in the cache directory.
5. The config file and temp file are watched with a 200 ms debounce.
6. Any old socket file is removed and the Unix socket is bound. Running a second
   server would replace the socket path and orphan the first one, so keep only
   one running.
7. The key listener starts grabbing keyboard events.

## Live reload

Edits to `config.toml` are picked up automatically. Because the global trigger,
editor key, text-action keys, and workflow keys are wired into the key listener
at startup, not every change can be applied live:

| What changed | Result |
| :--- | :--- |
| `global_trigger_key` keys | Kept at the old value; notification **"Restart the app to apply full changes"** |
| `[editor]` `key`, or adding/removing `[editor]` | Whole `[editor]` kept at the old value; restart notification |
| `[editor]` `command`, `args`, `display` (key unchanged) | Applied live |
| `[[text_actions]]` keys (any change to the sequence of keys, including count or order) | Whole `text_actions` list kept at the old value; restart notification |
| `[[text_actions]]` `command`, `args`, `display` (keys unchanged) | Applied live |
| `[[workflows]]` keys (any change to the sequence of keys, including count or order) | Whole `workflows` list kept at the old value; restart notification |
| `[[workflows]]` `display`, `starting_role`, `valid_app_ids`, `actions` (keys unchanged) | Applied live |
| Theme, grid, `menu`, general options, `hint_keys`, `apps`, `ocr_languages`, … | Applied live with **"Configuration reloaded"** |

Notes:

- Only the keys of a list are compared, not the contents: editing a workflow's
  actions or a text action's command keeps its key list identical and applies
  live.
- When a reload is rejected, the notification says so and the runtime keeps the
  old trigger, editor, text actions, or workflows. Other fields from the same
  edit still take effect. Restart the service to pick up the rest.
- If the edited file fails to parse, the notification shows
  `Failed to parse config file, using default config instead. Error: …` and the
  previous configuration remains active. Fix the TOML and save again.
- After a successful reload, per-app overrides for the focused app are
  re-applied on top of the new global values.
- `glyphlow-cli workflow list` always reads the file from disk, so it reflects
  edits even before the server has been restarted.

## Editor temp file

The temp file is created empty at startup and truncated every time the external
editor opens. While an editing session is active, each save (debounced 200 ms)
is read and written back to the original text field. See
[Text actions & editor](/configuration/text-actions#external-editor) for the
write-back rules.

## Socket

The socket is recreated on every server start. Any stale file left by a crash is
removed before binding. Clients that cannot connect report the socket path and
suggest checking that `glyphlow` is running.

## Purging

To remove everything Glyphlow created:

```bash
rm -f ~/.config/glyphlow/config.toml
rm -f ~/.cache/glyphlow/tempfile.md ~/.cache/glyphlow/glyphlow.socket
rm -rf ~/Library/Caches/glyphlow
```

Adjust the paths if `XDG_CONFIG_HOME` or `XDG_CACHE_HOME` is set. What comes
back next run:

- `config.toml` — regenerated with the full defaults.
- `tempfile.md` — recreated empty at startup.
- `glyphlow.socket` — recreated on the next server start.
- `~/Library/Caches/glyphlow/` — recreated by macOS, with a one-time model
  compilation on the next OCR.

## Logging

The server logs to stderr via `SimpleLogger` and honours `RUST_LOG`:

```bash
RUST_LOG=debug glyphlow
```

At the default `Info` level you get startup lines (config path, trigger key,
temp file), config reload results, and warnings such as dropped hint keys or
trimmed grids. `debug` adds traversals, menu shadowing, and action details.
