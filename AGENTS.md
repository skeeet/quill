# Working on Quill

Rules every person and coding agent follows in this repository.

- **No implicit state machines.** When something moves through stages
  (a request, a box, a call, a send, a player), the stages are one enum
  value, never a set of bools and options kept in step by hand. Every
  stage has a way out (the answer, the error, a cancel, the owner going
  away), every answer is matched to what asked, and state lives with its
  owner: `OnScreen` per account, `ChatUi` per chat, the `WindowSlot` per
  window. Read docs/contributing/state-machines.md before you add state.
  CI (`scripts/check-implicit-state.py`) rejects new stage flags such as
  `loading: bool` or `pending: bool`. Three more guards hold the shapes
  the state sweeps kept finding: an in-flight variant that holds no
  request or task (`check-stage-enums.py`), an answer matched by purpose
  instead of its `RequestId` (`check-request-match.py`), and a detached
  timer or a timer in a loop (`check-owned-timers.py`).
- **Never crash.** docs/contributing/panic-safety.md: no new
  `unwrap`/`expect`/`panic!`, unchecked indexing or long-held borrows.
  CI (`scripts/check-refcell-borrows.py`) rejects a new `RefCell`
  `borrow()`/`borrow_mut()`.
- **Where code goes.** docs/contributing/structure.md: file size limit,
  hotspot files, and how to add features without editing shared files.
- **Tests are deterministic.** No sleeps, timeouts or wall-clock waits in
  tests; use the manual clocks and fakes.
- **Test UI interactions headlessly.** Use GPUI Kit headless tests to simulate
  typing, clicks, and keyboard shortcuts and to verify focus behavior.
- **Ask before opening app windows for screenshots.** Get user approval before
  opening a real Quill window for visual verification, including the offline
  screenshot demos in `.claude/skills/verify`.
- **Name branches for the work.** Use a descriptive feature or fix name.
  Keep authoring tool references out of source, documentation, and commits.
- **Delete branches after merge.** GitHub deletes a PR's head branch
  when the PR merges; delete closed-PR branches and local branches and
  worktrees for merged work yourself. Long-lived branches are `main`,
  `sweep/register` and `codex/dashboard-data` only.

Before pushing, run the CI checks locally:

```bash
python3 scripts/check-implicit-state.py
python3 scripts/check-stage-enums.py
python3 scripts/check-request-match.py
python3 scripts/check-owned-timers.py
python3 scripts/check-refcell-borrows.py
python3 scripts/check-screen-state.py
python3 scripts/check-window-scope.py
python3 scripts/check-layout-style.py
bash scripts/check-file-size.sh
```

## UI design system

Before designing, implementing, or reviewing Quill UI, read and apply the
[Quill design system](docs/design-system.md). Use its existing tokens,
components, and interaction patterns. Update the design system when adding
or changing a shared UI pattern.

## Globally installed UI/UX skills

For every UI/UX design, implementation, or review task, all agents and
subagents must read and use every design skill in the table below. The
assigning agent must include this requirement in every delegated UI/UX task
and verify the worker applied the skills before accepting the work.

Apply each skill's guidance to the actual surface and platform. Use Quill's
pinned GPUI APIs, repository GPUI Kit guides, and design system for the native
client. Apply the web skills' transferable review criteria to native UI and
their framework-specific implementation guidance to web surfaces.

| Skill | When to use it |
| --- | --- |
| `gpui-ui-design` | Native GPUI screens and components, including layout, focus, input, overlays, and accessibility. |
| `build-gpui-apps` | App-level GPUI implementation, window lifecycle, native integration, or framework debugging. |
| `desktop-app-design` | Keyboard-first workflows, multiple windows or panes, and dense desktop views. |
| `apple-design:apple-design` | macOS-specific conventions, native interactions, and Apple accessibility review. |
| `interface-design` | Product workflows, layout hierarchy, interaction states, and visual consistency. |
| `impeccable` | Focused UX audits and polish covering typography, motion, copy, and accessibility. Apply guidance that fits the target platform. |
| `use-design-system` | Shared tokens, reusable components and states, or design-system documentation. |
| `ui-design` | Web UI design, responsive layouts, and component stress testing for web surfaces. |
