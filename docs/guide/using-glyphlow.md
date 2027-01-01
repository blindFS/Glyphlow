---
title: Using Glyphlow
description: The dashboard, target picking, hint filtering, menus, multi-selection, sticky modifiers, the grid, and text tools.
---

# Using Glyphlow

This page walks through everything you can do from the keyboard once Glyphlow is
running.

## The dashboard

Press the global trigger (`Option + G` by default) to open the dashboard. It
lists built-in targets first, then text actions (only in the Text menu), your
configured editor, and workflows that are valid for the current selection and
app. The built-in keys and labels below are the defaults; every one can be
changed under [`[menu]`](/configuration/keys#built-in-menu-entries).

| Key | Row | What it does |
| :--- | :--- | :--- |
| `T` | Text | Finds readable text: static text, headings, links, text fields with content, and labels on buttons and menu items. Picking opens the Text menu. |
| `P` | Press | Finds clickable elements: buttons, links, menu items, check boxes, cells, clickable images, and any element exposing `AXPress`. Picking presses it. |
| `S` | ScrollBar | Finds scroll bars. Picking opens the Scroll menu. If none are found, Glyphlow scrolls the focused window with synthetic wheel events and opens the Scroll menu anyway. |
| `I` | Input | Finds editable fields (`AXTextField`, `AXTextArea`, `AXComboBox`). Picking focuses the field. A sole match is picked automatically. |
| `M` | Image | Finds images. Picking opens the Image menu. |
| `E` | Element Explorer | Walks the raw accessibility tree, including elements normal targets skip. Picking a hint drills into that element's children. `Backspace` moves back up; `Enter` returns to the dashboard. Useful for debugging. |
| `O` | Image OCR | Runs VisionKit OCR on the selected image, or on the focused window when nothing is selected. OCR results become text hints. |
| `V` | Editor | Only shown when `[editor]` is configured; `V` is the key set in `[editor].key`. Picks an input field, reads its full value, and opens it in your external editor. |

Below those rows you may also see `[` Press, `]` Menu, `G` Grid Click, `R`
ScreenShot, `C` Read Clipboard, and any workflows you configured.

### How a keyed menu resolves

- Typing a key appends it to the menu prefix. Rows whose key starts with the
  prefix remain visible.
- An **exact match wins immediately**, even when a longer key shares the prefix.
  This is why a workflow key cannot start with a built-in key that exists in the
  same menu.
- `Backspace` removes one typed character. When the prefix is empty it goes back
  a menu level where possible.
- `Esc` or `Space` closes the overlay.
- Keys that reach no row are ignored, so a typo does not close the menu.

::: warning
Built-in rows are resolved before text actions, the editor, and workflows. With
the default keybindings in the **Text** menu, for example, `C`, `D`, and `S`
always mean Copy, Dictionary, and Split. A workflow or text action whose key is
`C`, or starts with `C` (such as `CV`), can never be reached in that menu unless
you move the built-in key. See
[Keys & hint labels](/configuration/keys#menu-keys-and-chords).
:::

## Picking targets and filtering hints

When a target is activated, Glyphlow traverses the focused window and draws a
hint box over every matching element. Type the label to filter:

- Labels use `hint_keys` in order. The default alphabet is `A`–`Z`, so the first
  26 hints are single letters and further hints use two letters.
- Labels are padded to a fixed width once a traversal needs multi-character
  labels, so no label is a prefix of another.
- When the visible hint count becomes one and the full label width has been
  typed, the hint is picked automatically.
- `Backspace` deletes one character. With an empty prefix it cancels a
  multi-selection anchor, then restores hints that were hidden as covered.
- `Space` or `Esc` closes the overlay and clears the workflow queue.

### Search by text

Press `/` while filtering hints to search the text of the candidate elements.
Terms are matched **literally** (not as a regex), case-folded, and must appear
in order: typing `save file` matches any hint whose text contains "save"
followed later by "file". The search runs live as you type (debounced 150 ms)
against each candidate's title, label, description, and string value — or the
OCR text when picking from a screen capture, and the current word while picking
a word in place.

- `Enter` finishes the search and returns to hint filtering with the search
  still applied.
- `Backspace` deletes one character; with an empty query it leaves search mode.
- `Esc` closes the overlay. Modifier keys are ignored while typing a query, so
  `Cmd` or `Ctrl` combos do not insert stray characters or spaces.
- Search and hint prefixes combine, so you can search for "save" and then type
  a hint letter to narrow further. Once a search is finished and the hint prefix
  is empty, a single remaining hint is picked automatically.

### Multi-selection

While picking text (the Text target, OCR, or the word picker), tap `Shift` to
toggle multi-selection on. The first pick anchors a range and stays outlined
while you choose the second; the second pick selects the text between both ends.
Glyphlow assembles the passage across elements, so you can grab lyrics, logs, or
a paragraph spread over several static-text nodes.

With multi-selection on and an anchor set, `Backspace` with an empty hint prefix
cancels the anchor before closing anything else.

### Sticky modifiers

Sticky modifiers let a hint pick behave like a modified click.

- **Clickable targets and the grid:** tap `Shift`, `Ctrl`, `Alt`, or `Cmd` to
  toggle that modifier for the next click. Tap `Tab` to switch the click from
  left to right. A notification shows the current state, for example
  `Left click modifiers: Shift+Alt` or `Right click modifiers: None`.
- **Text targets:** a modifier tap toggles multi-selection (use `Shift` as in
  the demos).
- Modifiers are consumed by the click or press and reset when the overlay
  closes.

This is how you reach `Shift + click`, `Ctrl + click`, or `Ctrl + Alt + click`
actions with a single hint pick.

## Menus after a pick

The menu depends on what you selected:

| Selection | Menu | Rows |
| :--- | :--- | :--- |
| Text field, static text, OCR/clipboard text, word-picker piece | Text | `C` Copy, `D` Dictionary, `S` Split, your text actions, the editor (if configured), and valid workflows |
| Image | Image | `O` Image OCR and valid Image workflows such as Copy and Copy Link |
| Scroll bar | Scroll | `J` Down/Right, `K` Up/Left, `I` Distance Increase, `D` Distance Decrease, `GG` Top, `Shift+G` Bottom |
| Button, check box, cell, menu item, or other generic element | Dashboard | Built-in targets and valid workflows for that selection |

The Scroll menu never includes workflows or text actions. Set
`hide_scrolling_menu = true` if you want the menu hidden while scrolling; the
scroll keys still work.

### Text menu

- **Copy (`C`)** puts the selected text on the clipboard.
- **Dictionary (`D`)** looks the selection up in Apple Dictionary and shows a
  pop-up. Scroll it with `J` / `K`, increase or decrease the step with `I` / `D`,
  jump with `GG` or `Shift+G`, and press `Esc` or `Space` to close. `Backspace`
  returns to the Text menu.
- **Split (`S`)** turns the selection into word-sized hints. Pick one word for a
  single word, or turn multi-selection on and pick both ends of a phrase.
  `Backspace` with an empty prefix returns to the Text menu.
- **Text actions** are your configured commands. They run with the selected text
  injected into their arguments. If a command writes to stdout, that output
  becomes the new selection and the Text menu reopens so you can chain another
  action. See [Text actions & editor](/configuration/text-actions).
- **Editor** (the key you set in `[editor]`, `V` in the examples) opens the
  selected text in your configured editor. See
  [External editor](/configuration/text-actions#external-editor).

## The recursive grid

`Grid Click` (`G` in the default dashboard) and the `GridMove` / `GridDrag`
workflow actions open a recursive grid over the selected window, or the focused
window when nothing is selected.

With the default 3×3 layout, the cells are labelled in reading order on the home
row:

```text
U  I  O
J  K  L
N  M  /
```

- Type a cell key to narrow the region to that cell and redraw the grid inside
  it. Repeat as many levels as you need.
- `Enter` accepts the current cell. At depth zero, the pointer's current
  position is used; otherwise the pointer moves to the cell's centre. For
  `GridDrag`, Glyphlow drags from the current pointer position to that target.
- `Backspace` widens back to the previous level.
- `Esc` cancels the grid and ends the workflow.
- Sticky modifiers work here too: tap `Shift`/`Ctrl`/`Alt`/`Cmd` to hold them for
  the click or drag, and `Tab` to use the right mouse button.

After `Enter`, the rest of the workflow runs with a temporary selection at the
grid point, so a following `Click`, `RightClick`, or `Hover` acts there.

## External editor workflow

When `[editor]` is configured:

1. Pick `V` in the Text menu to edit the selected text, or `V` in the dashboard
   to edit a whole input field.
2. Glyphlow writes the text to the temporary file and launches your editor
   command with `{glyphlow_temp_file}` replaced.
3. Save in the editor. Glyphlow watches the file and writes changes back to the
   original field.
4. Close the editor to let Glyphlow deactivate.

The write-back only applies to an input field. Editing a partial selection of a
static text block, or text from OCR/clipboard, opens a standalone buffer in the
editor with nothing to write back to.

## Overlay keys at a glance

| Context | Keys |
| :--- | :--- |
| Dashboard / menus | Type a key prefix, `Backspace` to undo, `Esc` or `Space` to close |
| Filtering hints | Type hint prefix, `/` to search, `Backspace` to undo, `Space`/`Esc` to close, `Enter` to re-traverse (or return to dashboard from Element Explorer) |
| Searching | Type to filter, `Enter` to apply, `Esc` to close, `Backspace` on empty search to leave search |
| Multi-selection | Tap `Shift` to toggle; pick first and last item; `Backspace` on empty prefix cancels the anchor |
| Grid | Cell key to narrow, `Enter` to accept, `Backspace` to widen, `Esc` to cancel, modifiers for the click |
| Notifications | Any key dismisses workflow-ending notifications; the `Debug` notification clears after 5 s and leaves the element menu active |
