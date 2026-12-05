# Quill desktop UX improvement plan

> **For agentic workers:** Use `superpowers:executing-plans` or, when delegation is authorized, `superpowers:subagent-driven-development`. The linked microplans use checkboxes to track implementation. Read [AGENTS.md](../../../AGENTS.md) before starting.

**Goal** — Make the desktop client easier to scan, preserve conversation context, and give future UI work a project-owned design system.

**Architecture** — Keep folder navigation, the conversation, and window-local overlays with their existing owners. Share design decisions through GPUI Kit components and Quill's theme, density, and chrome layers. Document their contracts and prove them against a realistic synthetic workspace.

**Tech stack** — Rust, Quill's pinned GPUI Kit, headless GPUI integration tests, local Markdown design system.

## Baseline

- Inspected the installed macOS stable build **2026.1202.7130** on December 4, 2026. Appearance showed Classic with Compact and Glass effects off. Findings from that session are the live baseline. The supplied screenshot also shows the user's ordinary signed-in UI. Compact and Floating comparisons came from separate offline current-checkout fixtures.
- In stable, both Unread entries showed the same four visible chats. Switching filters and returning to All left the conversation empty. Treat that sequence as an observed symptom until the folder transition and Escape paths are reproduced independently.
- The pinned list and in-chat search could stack. The group info action label clipped. The long chat action menu, ambiguous search affordances, duplicate Archive entry, and busy chat rows were visible in stable.
- Keep the observed behavior that worked: keyboard navigation within the menu, pinned jump and return to latest, and finding Compact via Settings search. Measure the corrected build from its own revision and executable. Use synthetic evidence without real chat data.

## Priorities and delivery order

| Order | Priority | Work | Done when |
| --- | --- | --- | --- |
| 1 | P1 | [Navigation and chat list](2026-12-04-quill-ux-navigation.md), NAV-01 and NAV-02 | Filtering keeps the active conversation and distinguishes the built-in Unread filter from a named folder. |
| 2 | Foundation | [Design system and Appearance](2026-12-04-quill-ux-design-system.md), DS-01 | The versioned `docs/design-system.md` exists, `AGENTS.md` requires reading and applying it, and the first UI changes have defined component contracts. Can proceed alongside NAV-01 and NAV-02. |
| 3 | P1 | [Navigation and chat list](2026-12-04-quill-ux-navigation.md), NAV-03 and NAV-04 | Dense real-world rows preserve title width. Archive is clearly a destination with a usable fallback. |
| 4 | P1 | [Pinned messages and search](2026-12-04-quill-ux-pins-search.md), CONV-01, CONV-02, CONV-03 | A one-line pin replaces the heavy banner. Expanded pins are bounded. Search opens without stacking the pin list. |
| 5 | P1 | [Design system and Appearance](2026-12-04-quill-ux-design-system.md), DS-02 | Critical unread counts, sender names, and applicable focus treatments meet the documented contrast targets. |
| 6 | P2 | [Pinned messages and search](2026-12-04-quill-ux-pins-search.md), CONV-04. [Desktop shell and actions](2026-12-04-quill-ux-desktop-shell.md), SHELL-01, SHELL-02, SHELL-03 | Search scope reads clearly. Group Info fits. Chat commands have a clear order and remain reachable. |
| 7 | P2 | [Navigation and chat list](2026-12-04-quill-ux-navigation.md), NAV-05; [Desktop shell and actions](2026-12-04-quill-ux-desktop-shell.md), SHELL-04; [Design system and Appearance](2026-12-04-quill-ux-design-system.md), DS-03 and DS-04 | Floating keeps Chats discoverable. Wide Classic reads comfortably. Appearance surfaces everyday choices. The design system documents the shipped patterns. |
| 8 | P3 follow-up | [Earlier fixture findings and verification](2026-12-04-quill-ux-verification.md), QA-01 and QA-02 | Bulk selection gives Delete distinct treatment. Send failures have contextual recovery where fixture reproduction confirms a gap. |
| 9 | Verification | [Earlier fixture findings and verification](2026-12-04-quill-ux-verification.md), QA-03 | Headless checks pass and the corrected build is identified and compared against the baseline using approved captures. |

P1 covers lost context, readability, and obstruction of the main workflow. P2 covers discoverability and broader interface refinement. P3 records issues from the earlier offline review with separate evidence. QA-03 applies after each delivery group and again at the end. DS-04 closes documentation alongside the implementation groups it describes.

## Global constraints

- Use [Quill's project instructions](../../../AGENTS.md), [UI structure rules](../../contributing/structure.md), [state ownership rules](../../contributing/state-machines.md), and the pinned GPUI APIs. Follow the project instructions on worktree location for implementation.
- Run GPUI Kit headless tests for typing, clicks, shortcuts, focus, and layout bounds. Use seeded data, fake request answers, and manual clocks. Check keyboard paths through normal UI entry points.
- Ask for approval before opening any real window for screenshots, including offline capture. Use the corrected revision's build for verification. Keep the installed stable app and the user's settings and data intact.
- Use project-owned semantic roles for theme colors, spacing, density, focus, and layout. Route Classic and Floating differences through existing chrome/metrics helpers. Preserve existing stored preferences, permission checks, chat/window/account ownership, and command behavior unless a microplan explicitly changes it.
- Keep plans and the design system in the repository. The future design-system file is `docs/design-system.md`. Update it with changes to shared patterns and document exceptions at their owner.

## Review focus

| Edge case | Required result | Owner |
| --- | --- | --- |
| A folder excludes the active chat, then the user returns to All | Same conversation, draft, and scroll anchor. No chat is opened automatically. | NAV-01 |
| Built-in filter and user folder share a displayed name | Distinct visual and accessible names. Saved folder name and membership remain intact. | NAV-02 |
| Eight pins, a long mixed-script preview, and an in-chat search | The header stays compact. Opening search closes the pin list, keeps focus, and preserves the chosen message. | CONV-01 through CONV-03 |
| Group Info narrows with long action labels and admin/member roles | Labels fit or move to an accessible More menu. Permissions still determine available actions. | SHELL-02 |
| A bright wallpaper or a custom palette changes the effective background | Essential text and focus cues remain readable with accessibility settings applied. | CONV-01, DS-02 |
| Width crosses the Floating drawer boundary with a draft in progress | Chat, draft, and focus remain coherent. The way to reopen Chats is visible. | NAV-05, SHELL-04 |

## Shared execution checks

For each implementation slice, run the focused tests linked from its microplan, then applicable formatting and project guards. A new regression test should fail for the claimed reason before a production fix, or document that the baseline already passes. When a stable symptom is absent from the current checkout, preserve the passing regression and record the difference. At the integration gate, run the full UI suite and the checks required by `AGENTS.md`. Follow the project commit/PR workflow during implementation.
