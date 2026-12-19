# Changelog

## 0.1.2 — 2026-12-19

- Open the interactive task tree with `rko open` or `rko play`. Match the metrics and colors of `rko repo list` and the arrow navigation of TKO.
- Search the tree without accents, highlight matches, and restore the previous selection when canceling.
- Switch between Preview, Graph, and Log using clickable tabs. Render Markdown previews with terminal styles and omit images.
- Scroll the details pane with the mouse, drag the divider to resize the panes, and copy a selection confined to one pane. Highlight the active pane.
- Read legacy Python execution records without rewriting them. Continue recording new executions in the current format.
- Plot task progress, source line counts, and active time. Switch between execution and time axes with clickable controls. Export chart data with `rko task show --graph-only --json`.
- Show daily activity and cumulative time, or switch to the weekly matrix with a visible grid.
- Restore the selected task, expanded quests, pane widths, active tab, and chart modes when reopening the repository.

## 0.1.1 — 2026-12-18

- Renamed the Rust CLI executable to `rko` and updated its compatibility tests and documentation.
- Infer GitHub sources from their URI when the source type is omitted.
- Include legacy `.tko/log` records in repository listings so task time and progress are shown without an explicit migration.
- Added regression coverage for source inference and legacy history display.
