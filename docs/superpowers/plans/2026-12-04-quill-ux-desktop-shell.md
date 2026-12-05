# Desktop shell and chat actions implementation microplans

> **For agentic workers:** Use `superpowers:executing-plans` or, when delegation is authorized, `superpowers:subagent-driven-development`.

**Goal** — Make conversation controls legible and predictable, keep Group Info usable as it narrows, and reduce eye travel in wide Classic chats.

**Architecture** — The conversation header owns primary disclosure. Menus organize the same scoped commands. Profile action facts and the conversation frame continue to own capability and geometry decisions.

**Tech stack** — Rust, GPUI Kit, Quill chrome, profile panels, and scoped chat actions. **Spec** — [Master plan](2026-12-04-quill-desktop-ux.md), including global constraints and verification.

### SHELL-01 · Clarify the conversation header actions · P2

**Depends on** — DS-01 and CONV-03; coordinate the fallback with CONV-04. **Code** — [conversation header](../../../src/ui/conversation/header_view.rs) and [window title bar](../../../src/ui/main_title_bar.rs).

- [x] Add `conversation_header_exposes_one_primary_info_disclosure` in an adjacent headless test module. In a group chat, check Info opens/closes the matching inspector, has a stateful accessible name, and preserves the open conversation. At a narrow width assert every necessary command has a visible or overflow route, with a named trigger and no overlapping bounds.
- [x] Run `cargo test --features demo-capture --locked --bin quill conversation_header_exposes_one_primary_info_disclosure`. Record which entry points open the same inspector and which open a distinct view before consolidating them.
- [x] Use the existing Info toggle as the primary inspector control. Retain title-click as a shortcut where it serves the same disclosure. Route a duplicate menu action to the fallback when the toolbar control cannot be shown. Keep chat identity and navigation together at leading edge, and Find in chat, call if applicable, Info, and More in a consistent trailing action group. Preserve permissions and call state naming.
- [x] Re-run the focused case and `app_shortcuts_tests`. Use a synthetic group and private chat to verify scope, Escape behavior, visible focus, and accessible names. Confirm no call starts through the Info or search paths.

**Result** — More offered the same Group Info inspector as the toolbar. The header keeps Find, applicable call actions, Info, and More in that order. Info announces Show or Hide and its expanded state. The title still opens the inspector, and More keeps the equivalent action in a separate chat window where the toolbar omits Info. Headless group and private fixtures verified the inspector, Escape focus return, an unchanged conversation, and non-overlapping actions at 540 points. All 20 shortcut and Escape checks passed.

### SHELL-02 · Fit Group Info actions at real panel widths · P2

**Depends on** — DS-01. **Code** — [profile action row](../../../src/ui/profile_panels/action_row.rs), [profile menu](../../../src/ui/profile_panels/more_menu.rs), [group panel](../../../src/ui/group_panels/user_info_panel.rs). Extend [action_row_tests.rs](../../../src/ui/profile_panels/action_row_tests.rs).

- [x] Add `group_info_actions_fit_or_move_to_more`. Render an admin group with the same four actions that clipped in stable, then a regular member and long localized labels at the normal inspector width and 150% scale. Assert visible label bounds stay inside their controls and moved actions remain available by keyboard. Check that a member cannot see unauthorized management actions.
- [x] Run `cargo test --features demo-capture --locked --bin quill group_info_actions_fit_or_move_to_more`. Verify the failure is text clipping or missing reachability.
- [x] Replace the equal-width grid in `profile_action_row` with content-aware sizing and a More fallback. Preserve the `profile_tiles` capability decisions and scoped callbacks. Keep a single visible Manage entry when the top action is present. Place media and members in separate labeled sections; let member identity take precedence over long role chips on a narrow row.
- [x] Re-run the focused case and `profile_panels::action_row_tests`. Check private chats and channels sharing the row. Inspect `ready-info-group` only under the approved capture gate. Confirm that opening and closing the inspector preserves the conversation and a useful focus target.

**Result** — The 72-point Video chat label overhung its 62-point control in the default inspector. Actions now fit by measured label width or remain reachable in More. The 150% run included a long Russian video chat label and reached the moved command with arrow keys. The group member fixture could not reach Manage, while an administrator had exactly one Manage entry. Media and member headings are exposed to assistive technology, and role badges leave room for names. All 21 targeted profile, inspector, and member checks passed. Native captures remain part of QA-03.

### SHELL-03 · Group the chat action menu by intent · P2

**Depends on** — DS-01 and SHELL-01's choice of primary controls. **Code** — [chat menu assembly](../../../src/ui/message_actions/close_chat_preview.rs), [submenu behavior](../../../src/ui/message_actions/chat_menu_submenus.rs), [menu shell](../../../src/ui/message_actions/top_person_menu.rs). Extend [context_menu_focus_tests.rs](../../../src/ui/context_menu_focus_tests.rs).

- [x] Add `chat_actions_menu_is_grouped_and_preserves_keyboard_order`. Open a group menu with notifications, poll, archive, report and export. Assert section boundaries and action order, Down skips separators, Escape restores the More button and keeps the chat open, and permission-gated entries are correct for admin/member and secret-chat fixtures.
- [x] Run `cargo test --features demo-capture --locked --bin quill chat_actions_menu_is_grouped`. Confirm the failure is the flat or inconsistent presentation. In the header menu, also reproduce the Escape event reaching the conversation shortcut while More is open.
- [x] Put common chat/content actions first, organization and window actions next, and management/reporting last. Separate groups with existing menu primitives. Keep actions and shortcuts wired to their existing targets. Use an ellipsis for commands that require additional input. Keep existing confirmation paths for destructive actions.
- [x] Re-run the focused case, `context_menu_focus_tests` and `menu_targets_tests`. Check mouse, arrow and Escape behavior with a clipped menu label and when the active chat disappears.

**Result** — Boost preceded Create poll in a flat header list. Escape went to the window shortcut and closed the conversation. Header More and the chat-row menu now group actions in drawing and keyboard order. A long localized command keeps its accessible name, and Escape dismisses More, keeps the chat open, and returns to the button. Enter reopens it. The offline UI covers the member-visible actions. The header facts suite covers export, reporting, management eligibility, and secret-chat exclusions. Native captures remain part of QA-03.

### SHELL-04 · Limit eye travel in a wide Classic conversation · P2

**Depends on** — DS-01 and CONV-01 for bar geometry. **Code** — [conversation frame](../../../src/ui/chrome/frame.rs), [frame selection](../../../src/ui/chrome/mod.rs), [wide-history measurement](../../../src/ui/chat_wide_ui.rs), [conversation layout](../../../src/ui/conversation/conversation_part1.rs), and [existing Adaptive layout policy](../../../src/chat_wide.rs).

- [x] Add `classic_wide_chat_uses_one_reading_column_without_losing_anchor` in the history layout or landing tests. Feed the same messages into Standard and Compact views, resize through pane widths below and above 760 logical points, and open an inspector. Assert the message and composer column edges track, message selection and reply jumps stay correct, and the visible history anchor and draft survive.
- [x] Add a case for the existing opt-in `adaptive_for_wide` behavior at its 880-point pane threshold and for Floating's existing 696-point column. Run `cargo test --features demo-capture --locked --bin quill classic_wide_chat_uses_one_reading_column` and the related existing wide tests. Keep opt-in sender positioning and Floating behavior as distinct cases.
- [x] Center a column capped at 760 logical points in a wider Classic conversation pane during normal chat layout. Use the available pane width below that cap. Align the composer content to the column while keeping the window chrome as a whole. Preserve Adaptive layout's existing semantics and evaluate its width threshold against the actual pane, before clamping the normal column. Reuse the frame and measurement owners for painting, scrolling and hit testing. Put the cap and material roles in the design system.
- [x] Re-run the focused filter, `pull_next_ui_tests`, `conversation::landing_tests` and `album_select_tests`. Check service/date rows, selection controls, long content, narrow Classic and large-window Floating. Use approved captures to check that the hierarchy reads clearly and less prominent separators still show where controls begin.

**Result** — Classic previously used the entire 1320-point conversation pane in the wide fixture. Normal messages now use a centered column up to 760 points and the composer controls align to its inset. Standard and Compact tests kept the same reading anchor and draft across width and inspector changes. Adaptive still begins at a measured 880-point Classic pane when enabled, and Floating retains its 696-point column. Native captures remain part of QA-03.
