## Unreleased

### Data loss and crashes

- Excel formulas saved without values are calculated on opening. Reading, CSV and PDF used to get empty cells. The source file is not changed.
- A PDF with huge character numbers in a font no longer takes all the memory or crashes the MCP server.
- Circular references are listed in warnings and stay visible after the workbook is opened again.
- CLI and MCP refuse text with control characters instead of dropping them silently.
- An empty file with an Office or PDF extension reports an error. It used to open as Markdown.

### For agents

- `capabilities` takes `ops` and returns schemas of the operations you need. The CLI has the `--ops` option.
- `replace_text` with `all: true` replaces every occurrence and reports how many there were.
- `formula_language` sets the language of formulas apart from the language of answers. A decimal comma inside an English function in Russian notation gives a warning.
- Address examples in descriptions can be passed as they are. `kind` also takes `docx`, `xlsx`, `pptx` and `md`.
- **Changed answer.** `before_mode` and `after_mode` are no longer returned when they are `inherit`.

### Window

- The Pages and Bookmarks tabs in the PDF sidebar stay on one row with a wide system font, for example on Linux.

### Speed

- Large Markdown files with tens of thousands of headings open in a fraction of a second.

## 0.1.2
<!-- summary: Review toolbar, PDF image drops and corner resizing -->

### Review

- Open **Review** at the top of the window. Click **Author** and save a name once for future tracked changes, comments and PDF annotations.
- In Writer, track edits, move between changes, accept or reject them with the inspector closed. Counting and finding changes takes less time in heavily revised documents.
- Start a discussion in Writer, Sheets or Slides. Annotate a selection in PDF. In Markdown, check edits since opening or browse version history.

### Images and interface

- Drop PNG or JPEG files into an open PDF without a UTF-8 error. Drag a corner handle to shrink or enlarge pictures proportionally in PDF, Writer, Sheets and Slides.
- The zoom slider stays in place as the percentage changes. Screen readers now receive both the value and the limits as percentages.
- The command palette switches to a keyboard icon to make room for more tabs. On Windows, the installer, app, CLI and MCP executables all have the Ink octopus icon.

[Installation and rollback](https://github.com/dubr1k/rustoffice/blob/v0.1.2/docs/install.md#updates-and-rollback)

## 0.1.1
<!-- summary: Animation and transition previews, menus and GitHub updates -->

### Presentations

- **Slide animations.** Instant entrance and exit effects stay visible long enough to preview. Click-triggered steps play without advancing the slide.
- **Transitions.** Previews start on the preceding slide. Quick effects and the animation pane are available on the ribbon.

### Across all editors

- Checkboxes and input borders are easier to see. Picking a color or a value from a nested list keeps its parent panel open.
- **RustOffice Updates** shows release notes, downloads releases from GitHub and can install them on exit. Checks are manual by default.

[Installation and rollback](https://github.com/dubr1k/rustoffice/blob/v0.1.1/docs/install.md#updates-and-rollback)

## 0.1.0
<!-- summary: First test release for macOS, Windows and Linux -->

First public test release for macOS, Windows and Linux. **Writer**, **Sheets**, **Slides**, **Markdown** and **PDF** share one window. Each package includes the `rustoffice` CLI and `rustoffice-mcp` server.
