# Earlier fixture findings and verification microplans

> **For agentic workers:** Use `superpowers:executing-plans` or, when delegation is authorized, `superpowers:subagent-driven-development`.

**Goal** — Keep earlier offline findings traceable and verify the corrected build against the same daily workflows.

**Architecture** — Use the existing selection and send owners for follow-up work. Headless integration tests exercise behavior on realistic synthetic data. Approved native captures establish visual evidence from a known build.

**Tech stack** — Rust, GPUI Kit test platform, existing offline screenshot demos. **Spec** — [Master plan](2026-12-04-quill-desktop-ux.md), including global constraints and verification.

### QA-01 · Give bulk message selection a clear action hierarchy · P3 fixture follow-up

**Depends on** — DS-01 and SHELL-03. **Code** — [selection bar](../../../src/ui/selection_bar.rs) and [derived-state tests](../../../src/ui/derived_state_tests.rs). **Fixture** — `ready-selection`.

- [x] Add `message_selection_shows_count_once_and_separates_delete`. Select two messages using the headless UI. Assert the count appears once as state, Forward and Delete are distinct controls, Delete opens confirmation, and dismissal leaves both messages intact. Include a fixture with restricted permissions.
- [x] Run `cargo test --features demo-capture --locked --bin quill message_selection_shows_count_once` to confirm the count or hierarchy gap.
- [x] Show `2 selected` as state, keep Forward and Copy as text easy to reach, and style Delete as a separate secondary action with explicit danger in the confirmation. Preserve current command scopes, permissions, and keyboard bindings.
- [x] Re-run the focused case and `derived_state_tests`. Inspect selection and confirmation through the approved capture path if visual evidence is still needed.

**Result** — The selection bar repeated its count in Forward and Delete. It now exposes one count as status, with concise Forward and Copy actions and a secondary Delete button. The Delete confirmation uses the danger style. A headless test selected two real demo album items, opened Delete, and dismissed it with both messages and the selection intact. Secret-chat permissions and 20 targeted selection and derived-state tests passed.

### QA-02 · Put send recovery with the failed message or draft · P3 fixture follow-up

**Depends on** — DS-01. **Code** — [send preparation and completion](../../../src/ui/send_prep.rs), [existing retry action](../../../src/ui/composer/toggle_composer_silent.rs), and the conversation/composer renderer that owns the failing item. **Fixtures** — `ready-status-toast-long-error` and `ready-status-toast-partly-sent`.

- [x] Reproduce separately: a pre-submit preparation failure, a confirmed send failure, and a partial send. Establish which cases already have an adequate retry on the message. Add `partial_send_retry_uses_only_unsent_items` using a fake sender where two of five items were accepted. Assert the failed content remains identifiable, Retry receives only the three still-unsent items, and a second activation while retry is in flight sends zero additional requests.
- [x] Run `cargo test --features demo-capture --locked --bin quill partial_send_retry_uses_only_unsent_items`. Keep the existing partial-send preservation test and matching of answers with their request and origin.
- [x] For confirmed gaps, place a persistent short status and the appropriate Retry next to the affected draft, attachment or failed message. Reuse the existing retry path for server-reported failed messages. A partial retry uses only unsent items whose state permits repeating. When acceptance is uncertain, show a state that resolves the uncertainty rather than offering a blind repeat. Keep error state with the originating chat/window and preserve the original payload until the existing rules allow clearing it.
- [x] Re-run the focused case and `send_prep`. Test success, repeat failure, account/window change and dismissal. Compare the reading location of the error and its recovery action in an approved fixture.

**Result** — Preparation errors previously appeared only as a status note. Recovery now stays by the originating draft or attachment tray while it is open, with Retry and a separate dismissal. Retry disappears while the captured draft differs and returns when it matches. In the fake handoff, two of five items passed, the next attempt handed off one, and the final attempt handed off only the remaining two. A duplicate action, another slot and a stale retry could not repeat earlier requests. The original topic and thread remain fixed. Confirmed retryable message failures keep their existing Resend action, and unconfirmed sends have no Resend action. All 90 targeted preparation, composer, tray, window and message-failure checks passed. Native captures remain part of QA-03.

### QA-03 · Reproduce, verify and compare the corrected build · Integration gate

**Depends on** — Each completed slice for its targeted pass. The final comparison includes all completed implementation slices. **Sources** — [CI UI command](../../../.github/workflows/ci.yml), [project rules](../../../AGENTS.md), and the [native demo verify skill](../../../.claude/skills/verify/SKILL.md).

- [x] Reuse the offline fixture infrastructure. Extend a fixture, or register a reusable dense workspace beside its feature setup, using synthetic long mixed-script names, small and large unread counts, muted channels, a custom Unread folder, at least eight pins, an admin group, and a compose draft. Use separate fake data for failure and scope cases. Keep real account content out of fixtures and logs. Store screenshot evidence outside versioned source as directed by the verify skill.
- [x] At each slice, run its named tests and inspect that the command selected the intended tests. At the final integration gate, run `cargo test --features demo-capture --locked --bin quill`, the headless command used by CI, and the applicable project guards from `AGENTS.md`. Record failed, ignored, and platform-dependent tests separately from design findings. Run formatting and project checks for changed source before pushing.
- [x] Build the corrected worktree with `cargo build --profile debugging --features demo-capture --locked --bin quill`. Record source revision, build command, platform, executable path, mode, fixture and theme. Use the build output from that worktree for captures. Keep `/Applications/Quill.app` at the installed baseline unless a later request explicitly changes it.
- [x] Ask for approval before opening the corrected app's actual window for screenshots, including demos. After approval, use an isolated demo data root and capture the same paths. Capture before/after action pairs where state changes. Base screenshots on synthetic data. Real-account reproduction, if separately requested, stays within that approval and uses the corrected build's agreed profile setup.
- [x] Compare the cases below and link the actual evidence from the implementation review. Mark checks pending when permission, platform, or display conditions prevent measurement. Preserve the user's visible app state when an agreed live check uses their existing window or account.


The [dense offline workspace](../../../src/ui/demos/design_review.rs) uses the same data in both layouts and densities. Use `ready-design-review` with `QUILL_DEMO_LAYOUT=classic|floating`, optionally `QUILL_DEMO_DENSITY=compact`, and `QUILL_DEMO_THEME=light|dark`. The [headless interaction](../../../src/ui/app_shortcuts_tests.rs) expands eight pins, opens Find in chat, types a matching query, and exercises Escape twice. The first Escape folds the result list. The second closes Find and returns focus to the header button. The chat and draft survive in all four configurations.

| Case | Settings and actions | Observable success |
| --- | --- | --- |
| Dense workspace | Classic and Floating, Standard and Compact, 1200 × 800, light and dark | Scan title, status, unread and time. Active chat, Archive, and the two Unread roles are recognizable at a glance. |
| Filter and search | Switch away from the active chat and back. Expand eight pins, type in Find in chat, then Escape. Use global search with a narrow list. | Active chat/draft persist, panels do not stack, scope is visible, categories and close actions are reachable. |
| Breakpoints and scaling | Floating at 600/601 and 925/926 logical points, one-column 380 × 480, and 150% interface scale. Exercise Group Info. | Drawer trigger and close remain useful, no action label clips, and a chat can be read and composed at the minimum. |
| Theme and real content growth | Light, dark, high contrast, one busy wallpaper, a custom accent, longer translated labels, and reduced transparency/motion where supported. | Foreground contrast, focus, clipping, dismissal and scroll behavior match the design system's recorded checks. |
| Wide workspace and command safety | Wide Classic with and without Adaptive, docked inspector, chat/context menus, pinned jump, selected messages, and send failure fixtures. | Reading and composer stay aligned, jumps land clear, active content stays in view, and confirmed/destructive paths keep their scope. |


### Integration result

- Source revision `101da71c8e5a`, macOS 26.7.3, Apple silicon. The complete GPUI Kit suite passed with **4,297 passed, zero failed, three ignored**. The ignored cases are the tree-frame benchmark, the audio export helper, and the widget refusal child executed by its parent test. The state, layout, localization, file-size and formatting checks passed, as did the CI Clippy command with `demo-capture`, all targets and `-D warnings`. The paragraph-cache test warms the measured 1000-point window before revisiting it under the capped Classic reading column. The no-relayout expectation remains in force.
- The Debug app uses the repository's `debugging` profile with `demo-capture`. The bundled executable lives at `dist/macos/101da71c8e5a/Debug/Quill.app/Contents/MacOS/quill`. The offline fixture is registered in the bundled executable and has headless coverage in Classic and Floating, each in Standard and Compact.
- Release was compiled with `cargo build --offline --locked --release --features ui --bin quill`. Release and Debug are Apple silicon bundles in `dist/macos/101da71c8e5a/`. Both passed strict deep signature verification, Mach-O dependency and minimum deployment checks, plist validation, the QR self-test and loading the bundled TDLib and calls libraries. The Debug dSYM UUID matches its signed executable. Both signatures are local ad hoc. The signing keychains reported zero valid certificate identities.
- After approval, the signed Debug revision produced four dark 1200 × 800 point captures (Classic/Floating × Standard/Compact) with the same isolated fixture. The images are under the ignored key `dist/macos/101da71c8e5a/visual-review/`. All four PNGs were written by the time the session stopped. The compact pin, visible folder scopes, and separate archive entry are visible. The subtle Floating docked edge and competing secondary metadata are carried into the [follow-up microplans](2026-12-05-quill-release-and-desktop-polish.md). Remaining platform observations are listed there. Further validation in the follow-up is headless by request.

Record the design-system changes and exact build compared in the final review. Keep UI weaknesses observed only in the installed stable build distinguishable from confirmed current regressions and from proposed visual refinements.
