# Changelog

## 0.1.16 — 2026-12-30

- Generate heading IDs that match vertical and horizontal table-of-contents links, preserve underscores in slugs, and rebuild cached activity HTML from earlier renderer versions.
- Persist expanded and collapsed quest state in the Web task tree per repository.

## 0.1.15 — 2026-12-30

- Create the default `README.md` index when initializing an empty repository, without replacing an existing index.
- Accept same-origin HTTPS requests forwarded by Codespaces for the Web interface while continuing to reject external origins.

## 0.1.14 — 2026-12-30

- Resolve the built-in `@fup`, `@ed`, and `@poo` GitHub aliases in `rko repo source add` and `rko repo source set`, matching the Python TKO behavior.

## 0.1.13 — 2026-12-30

- Add a daily interactive release check with update, later, and skip-version choices. Accepted updates install the new version and ask the user to rerun the command.
- Add global `--offline` to skip update checks and remote cache refreshes.
- Organize source management under `rko repo source` and installation management under `rko app update|uninstall`.

## 0.1.12 — 2026-12-30

- Allow `rko init` to initialize the current directory when no folder is provided.
- Fix Windows checkpoint replacement so release binaries compile for Windows targets.

## 0.1.11 — 2026-12-30

- Add managed installation and removal for the RKO Bash and PowerShell installers, with checksum validation and release assets for Linux, macOS, and Windows.
- Port linked professor profiles, course reports, task builds, test conversion/output updates, and the `mdpp`, `newest`, `diff`, `rebase`, `filter`, `unpack`, `timeline`, and Markdown-to-HTML tools.
- Import legacy per-task `track.csv` execution records into unified history while preserving the original file and exact file-to-snapshot timestamps.
- Improve task index synchronization, history recovery, Git conflict handling, and Windows pseudoterminal support.
- Align `rko run` language discovery, solver precedence, private-file filtering, and test source ordering with the Python resolver.
- Document the CLI command matrix, legacy repository compatibility, rollback guidance, and professor GitHub setup.
- Expand CLI, audit, repository, index, Git, report, and run target resolution coverage.

## 0.1.10 — 2026-12-25

- Add guided `rko git sync` and `rko git reset-to-remote` workflows, including merge-state checks, conflict guidance, and a documented repository state map.
- Render Mermaid diagrams in activity Markdown as inline SVG, including class diagrams, without a browser runtime. Fall back to readable code when a diagram cannot be rendered.
- Expand Git synchronization and Markdown rendering coverage.

## 0.1.9 — 2026-12-25

- Add Markdown-to-HTML rendering for activity descriptions, including code tabs, inline and display math, syntax highlighting, and embedded local assets. Generate and refresh the cached HTML when downloading or viewing an activity in the Web interface.
- Add continuous file auditing for TUI and Web sessions, configured with `rko repo audit on|off|status` and an optional polling interval. Keep one-shot capture under `rko debug audit capture`.
- Store per-file checkpoints and JSONL snapshots with per-file locks, recovery of incomplete journal tails, and shared version ordering for the TUI and Web timelines.
- Show Git clone/update progress and allow cancelling an update to continue with the existing cache.
- Clarify the public CLI commands and move parsing and compatibility utilities under `rko debug`.
- Expand Markdown, audit, remote-cache, CLI, and Web coverage, including Windows file-operation support.

## 0.1.8 — 2026-12-24

- Count execution and audit versions from per-file JSONL snapshots, including legacy snapshots matched to their history events.
- Add task timeline support to the web catalog and expose execution/audit statistics beside each task.
- Record file snapshots for executions and audits in the unified history model, and add coverage for version counting and history edge cases.
- Add test case selection and locking commands, with matching workflows in the web Tester.

## 0.1.7 — 2026-12-21

- Fix macOS pseudoterminal compilation for free execution in the browser.

## 0.1.6 — 2026-12-21

- Add `rko web` to serve the task catalog on localhost, with a configurable port and standalone HTML export.
- Search tasks, expand or collapse all quests, and see XP, progress, time, download, and self-assessment status in the browser. Download activities and submit self-assessments from the catalog.
- Add a browser Tester with case selection and locking, configurable timeouts, and colored diffs in vertical or side-by-side layouts.
- Run solutions interactively in the browser through a Unix pseudoterminal and open solution files in the configured editor from the Tester.
- Share the repository's programming language setting between the web interface and the TUI.
- Install or update `rko` from GitHub Releases with a Bash installer for Linux and macOS.

## 0.1.5 — 2026-12-21

- Run Tester cases in a background thread and update the compact result header as cases finish.
- Match the Python Tester diff layout and colors, show the first differing line and column, and display runtime diagnostics once.
- Add case locking, persistent timeout and diff settings, interactive free execution, and opening files in the configured editor.
- Read legacy audit events in the Log and Graph views.
- Align shortcuts in the command palette and remove its redundant close-tab action.
- Port Python execution cases and Diff Builder fixtures into the Rust test suite.

## 0.1.4 — 2026-12-20

- Continue task activation after downloading an activity. Open the reading preview, create a missing draft, or launch the Tester in the same action.
- Look for a solution in the configured language and create new drafts under `src/<language>/` without overwriting existing files.
- Expose the selected task's activation in the command palette and keep task activation on the tree when using Enter.

## 0.1.3 — 2026-12-20

- Activate tasks with Enter to download an activity, create a draft, or open the interactive Tester for an available solution.
- Add a searchable command palette for opening or closing side tabs and expanding or collapsing all quests. Keep it open until Esc.
- Add independently focused side tabs with close buttons, bidirectional keyboard cycling, and a full-width tree when all tabs are closed.
- Add a self-assessment form with progress and study-time sliders, feedback fields, and Study and Evaluation modes.
- Show Read, Self, and Leet scoring labels and Pend, Farm, and Solo assessment statuses in the task tree.
- Expand the Log tab into an event inspector for current and legacy history, with source labels and recorded fields.
- Add scrollbars to the tree, Preview, and Log, hide YAML front matter in previews, and improve tab contrast and spacing.
- Use Serde 1.0.228 instead of the yanked 1.0.229 release.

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
