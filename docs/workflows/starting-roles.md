---
title: Starting roles
description: Every RoleOfInterest value, what selection satisfies it, how AX roles map, and how the CLI recovers from a role mismatch.
---

# Starting roles

`starting_role` decides two things: when a workflow appears in a menu, and which
element the workflow's actions act on. The default is `Generic`.

```toml
[[workflows]]
display = "Grid Click"
key = "G"
starting_role = "Window"
actions = ["GridMove", "Click"]
```

## Role values

| Value | Satisfied when | Typical use |
| :--- | :--- | :--- |
| `Any` | Always, even with nothing selected | `OpenApp`, `OpenUrl`, `Move` + `Click`, screen-wide helpers |
| `Some` | Something is selected, including pseudo selections with no AX element (OCR, clipboard, word-picker pieces) | Workflows that only need the selected text |
| `Generic` | **Default.** A selection backed by an accessibility element of any role | `Press`, `ShowMenu`, element inspector, generic element actions |
| `Window` | A window is selected, **or nothing is selected** (the dashboard is already on the focused window). Not satisfied when any other element is selected | Grid workflows, screenshot, clipboard, window-scoped actions |
| `PseudoText` | The selection is text without an accessibility element: OCR result, clipboard text, external-action output, word-picker piece | Text tools that operate on a pseudo selection |
| `Button` | AX role `AXButton`, `AXPopUpButton`, or `AXRadioButton` | Workflows specific to buttons |
| `CheckBox` | AX role `AXCheckBox` | Toggle-specific workflows |
| `Image` | AX role `AXImage` | Copy image, OCR on an image |
| `MenuItem` | AX role `AXMenuItem` | Acting on a menu item picked from a custom target |
| `ScrollBar` | AX role `AXScrollBar` | Scroll helpers |
| `StaticText` | AX role `AXStaticText` or `AXHeading` | Reading labels and paragraphs |
| `TextField` | AX role `AXTextField`, `AXTextArea`, or `AXComboBox` | Writing tools, focus/select/copy, external editor |
| `Cell` | A cell picked through the Press target (`AXCell`, or a row without cells) | Table and list workflows |
| `CustomTarget` | The element was found by `SearchFor` or `WaitFor` | Chaining after a custom-target search |

### Strictness order

The four sentinel roles form a progression from loosest to strictest:

1. `Any` — no selection needed at all.
2. `Some` — something must be selected; it may be a pseudo element.
3. `Generic` — something must be selected **and** it must have an accessibility
   element.
4. A concrete role such as `TextField` — the element's role must match exactly.

`Window` sits outside that chain: it accepts no selection or a window selection,
and rejects everything else.

## How selections get their role

- **Picked elements** keep the role Glyphlow assigned during traversal. For
  example, picking a button through `T` Text yields a `Button` with its label as
  context; picking through `P` Press yields `Button`, `CheckBox`, `Cell`,
  `MenuItem`, `TextField`, or `StaticText` depending on the element.
- **Multi-selection across elements** and **OCR ranges** produce a pseudo
  selection (`PseudoText`).
- **Clipboard text** (`ReadClipboard`), **external action output**, and
  **word-picker pieces** are pseudo selections (`PseudoText`), or text pieces
  that keep the source element's role when the split happened in place.
- **The focused window** is selected as role `Window` when a workflow is started
  from the CLI with nothing picked.

### AX role mapping

When the accessibility tree is converted to a role of interest:

| AX role | RoleOfInterest |
| :--- | :--- |
| `AXPopUpButton`, `AXButton`, `AXRadioButton` | `Button` |
| `AXCheckBox` | `CheckBox` |
| `AXImage` | `Image` |
| `AXTextField`, `AXTextArea`, `AXComboBox` | `TextField` |
| `AXMenuItem` | `MenuItem` |
| `AXStaticText`, `AXHeading` | `StaticText` |
| `AXScrollBar` | `ScrollBar` |
| anything else | `Generic` |

`Cell` is not produced by this mapping; it is assigned during a `Clickable`
traversal to `AXCell` elements and to rows that contain no cells. `CustomTarget`
is assigned to elements matched by a `SearchFor` or `WaitFor` target.

## Role mismatch from the CLI

`glyphlow-cli workflow run <name>` starts from the focused window. If the
workflow's `starting_role` is not satisfied, Glyphlow checks whether the role
can be turned into a search:

| Role | Recovery when unsatisfied |
| :--- | :--- |
| `Button` | Offers matching elements to pick from |
| `CheckBox` | Offers matching elements to pick from |
| `Image` | Offers matching elements to pick from |
| `MenuItem` | Offers matching elements to pick from |
| `ScrollBar` | Offers matching elements to pick from |
| `StaticText` | Offers matching elements to pick from |
| `TextField` | Offers matching elements to pick from |
| `Cell` | Offers matching elements to pick from |
| `Window` | Offers windows to pick from |
| `Any`, `Some`, `Generic`, `PseudoText`, `CustomTarget` | Not recoverable — reports why it cannot run |

The offered elements come from the same app-wide search used by
[`SearchFor`](/workflows/custom-targets): if exactly one matches it is taken
automatically, otherwise hints are drawn and the workflow runs on whichever you
pick.

An app restriction (`valid_app_ids`) is always a hard failure from the CLI: the
workflow is not run and the notification says which app it does not apply to.

## Examples

**No selection required**

```toml
[[workflows]]
display = "Safari"
key = "A"
starting_role = "Any"
actions = [{ OpenApp = "com.apple.Safari" }]
```

**Whole-window actions**

```toml
[[workflows]]
display = "Read Clipboard"
key = "C"
starting_role = "Window"
actions = ["ReadClipboard"]
```

**Editable fields only**

```toml
[[workflows]]
display = "Select All and Copy"
key = "Y"
starting_role = "TextField"
actions = [
  "Focus",
  "Select",
  { KeyCombo = { keys = "META + C" } },
]
```

**Any element with an accessibility node**

```toml
[[workflows]]
display = "Inspect"
key = "I"
starting_role = "Generic"
actions = ["Debug"]
```
