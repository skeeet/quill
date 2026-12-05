# Navigation and chat list implementation microplans

> **For agentic workers:** Use `superpowers:executing-plans` or, when delegation is authorized, `superpowers:subagent-driven-development`.

**Goal** — Preserve conversation context while browsing, and improve the list's hierarchy at both densities.

**Architecture** — Separate the list's filter and keyboard cursor from the open conversation and checked rows. Keep the native folder, archive, row, and drawer owners. Share geometry and state styling with the design system.

**Tech stack** — Rust and GPUI Kit. **Spec** — [Master plan](2026-12-04-quill-desktop-ux.md), including global constraints and verification.

### NAV-01 · Preserve the active conversation across list filters · P1

**Depends on** — None. **Code** — [listed.rs](../../../src/ui/chat_list/listed.rs), [folder_tabs.rs](../../../src/ui/folder_tabs.rs), [archive_row.rs](../../../src/ui/archive_row.rs), [chat_list_keys.rs](../../../src/ui/chat_list_keys.rs). Extend [chat_list_keys_tests.rs](../../../src/ui/chat_list_keys_tests.rs).

- [x] Build a synthetic list containing a read open chat with a draft, unread chats, an archived chat, and a folder that excludes the open chat. Start with the conversation visible. Click Unread, custom folder, Archived, and All through the UI. Assert the same open chat and draft after every click, no new conversation action, and the same history anchor when returning to All.
- [x] Run `cargo test --features demo-capture --locked --bin quill folder_filter_preserves`. Use new tests named `folder_filter_preserves_open_chat_and_draft` and `folder_filter_preserves_open_chat_with_menu_escape`. In the second case open the chat menu, navigate with an arrow, dismiss it, and assert the active conversation **before** clicking a folder. Record which action actually clears it. The current `set_chat_list_view` already updates list state without directly closing the chat.
- [x] Fix only the transition that fails. Keep id ownership with the existing chat and window. Leave checked-row and pinned-drag reset behavior scoped to the list. When the selected chat is outside the filter, leave it in the reading pane without highlighting an unrelated row. In a one-column window, selecting a folder while the list is visible keeps the list visible. Returning to a chat follows the normal chat-open path.
- [x] Re-run the focused cases, `chat_list_keys_tests` and `pin_drag_tests`. Also assert that opening a different row, losing access to the open chat, and switching accounts retain their existing behavior. If current behavior already passes, keep the tests and record the stable/current difference.

**Result** — The current checkout preserved the chat, typed draft, and history position in both headless sequences. Arrow navigation stayed in the row menu, and Escape dismissed it before any folder click. No production change was required. The earlier stable-build symptom remains unexplained. All 33 targeted tests passed.

### NAV-02 · Distinguish Unread filter and user folder · P1

**Depends on** — NAV-01 for final interaction checks. **Code** — [folder_tabs.rs](../../../src/ui/folder_tabs.rs) and the existing localization catalog.

- [x] Add `unread_filter_and_named_folder_remain_distinct` with a folder named `Unread`. Give the custom folder deliberately different membership from the built-in filter. Assert distinct view keys, selected states and accessible names in horizontal tabs and the rail, even if both temporarily contain the same chats. Include the filter while scoped to a named folder.
- [x] Run `cargo test --features demo-capture --locked --bin quill unread_filter_and_named_folder_remain_distinct`. Confirm the failing assertion identifies label or scope.
- [x] Keep `FolderSlotKind` and its IDs. Give the built-in action the localized visible label `Unread filter` where it fits and an accessible name of `Unread in All chats` or `Unread in {folder}` on both presentations. In icon-only rails, use the same scoped tooltip and accessible name. Keep the custom title and expose it accessibly as `Folder: {name}`. Add spacing or a group boundary for built-in categories while preserving Premium folder ordering and drag behavior.
- [x] Re-run the focused test and `folder_tabs_drag_tests`. Verify words fit or have a tooltip at the rail width, with long names and translations. Check that two identically named destinations remain independently keyboard reachable.

**Result** — The baseline exposed the custom folder as plain Unread. The updated top strip, rail, and icon-only rail expose distinct names and selection. The filter names its scope, and the rail supplies tooltips for its constrained labels. Pointer and keyboard navigation passed with differing and overlapping memberships. English and Russian strings are in the catalogs. Native rendering of longer translations remains part of QA-03. All 13 folder-tab tests passed.

### NAV-03 · Rebuild chat-row hierarchy and metadata lanes · P1

**Depends on** — DS-01. **Code** — [chat row renderer](../../../src/ui/chat_row/mod.rs), [row ink](../../../src/ui/chat_row/row_ink.rs), [row badges](../../../src/ui/chat_row/row_badges.rs), and [density metrics](../../../src/density.rs). Use the appearance density and row ink test modules.

- [x] Add `dense_chat_rows_reserve_title_and_metadata_lanes` to [density_tests.rs](../../../src/ui/appearance/density_tests.rs). Use long Latin/Cyrillic titles, type and mute icons, status emoji, sent/read marks, a large unread count, and media previews. Check title alignment and title lane width, aligned trailing metadata, no bounds overlap, and stable row height in Standard and Compact. Cover at least one reduced sidebar width.
- [x] Run `cargo test --features demo-capture --locked --bin quill dense_chat_rows_reserve_title_and_metadata_lanes`. Record the first geometry that fails.
- [x] Give the title a shared leading alignment and first claim on remaining width. Align time and counts in a stable trailing lane. Keep secondary icons in compact slots and preserve their meanings through row accessible names, tooltips, or existing context actions when space is constrained. Use existing row and variable-height measurement paths. Keep main title and preview styles distinct across densities.
- [x] Add assertions for independent selected, hover, focused, muted, and unread treatments through the existing row roles. Run the focused case, `ui::appearance::density::tests`, `row_ink`, and the headless dense-row fixture. Verify the composed workspace under QA-03.

**Result** — The baseline shifted a channel title 18 logical points beyond a private chat title. Titles now align and type, mute and routine receipt marks sit with preview metadata. The dense fixture verifies title space, trailing alignment and stable height at 240 and 300 logical points in Classic and Floating, both Standard and Compact. All 31 targeted tests passed.

### NAV-04 · Give Archive a clear navigation role · P1

**Depends on** — NAV-01 and DS-01. **Code** — [archive row](../../../src/ui/archive_row.rs), [archive list insertion](../../../src/ui/chat_list/sidebar.rs), [folder rail](../../../src/ui/folder_tabs.rs), and `src/chatlist_archive.rs` for existing preference behavior.

- [x] Add `archive_entry_is_reachable_with_and_without_the_folder_rail` to [chat_list_keys_tests.rs](../../../src/ui/chat_list_keys_tests.rs). Assert the app exposes one visible primary Archive entry in the rail configuration and a reachable fallback in the list configuration. Cover an empty archive, unread count, keyboard activation, and resizing while Archive is selected.
- [x] Run `cargo test --features demo-capture --locked --bin quill archive_entry_is_reachable_with_and_without_the_folder_rail`. Confirm the baseline's duplicate or missing entry.
- [x] Use the persistent Archive item in the visible folder rail as the primary route and suppress only the duplicate list entry in that configuration. Otherwise use an archive navigation row or the existing collapsed control where the list entry is enabled. Use the archive glyph, label, badge and disclosure treatment. Keep explicit move-to-menu/collapse preferences readable and honor the existing menu routes. All entries call the same archive navigation behavior.
- [x] Re-run the focused test, `context_menu_focus_tests` and the navigation cases. Verify keyboard order and selected Archive state in icon, text and combined rail modes and at widths where the rail becomes unavailable.

**Result** — A visible rail now supplies the only primary Archive entry, with unread count and the existing Archive menu. The list falls back to the row or collapsed control when enabled. The selected rail item uses an inset fill and shared focus ring. Tests covered keyboard activation, all three rail appearances, an empty archive, and the active Archive view when switching to the Floating drawer. All 47 distinct targeted tests passed.

### NAV-05 · Expose the Floating drawer at medium widths · P2

**Depends on** — NAV-01, NAV-02, DS-01, and SHELL-01 for toolbar grouping. **Code** — [sidebar_view.rs](../../../src/ui/shell_layout/sidebar_view.rs), [sidebar_reveal.rs](../../../src/ui/sidebar_reveal.rs), [cards_tests.rs](../../../src/ui/chrome/cards_tests.rs), and [layout tests](../../../src/ui/shell_layout/tests.rs).

- [x] Add `floating_drawer_exposes_chats_and_returns_focus`. At 601, 800 and 925 logical points check the labeled Chats trigger and Close in the drawer. At 600 check the existing single-column Back path. At 926 check the docked list. Exercise pointer open, macOS sidebar shortcut, Escape, click outside, and row selection with a draft present.
- [x] Run `cargo test --features demo-capture --locked --bin quill floating_drawer_exposes_chats_and_returns_focus`. Keep the existing breakpoint contract.
- [x] Label the medium-width trigger `Chats` and give the open drawer its own visible close affordance. Keep `ToggleSidebar` and the existing drawer state owner. Restore focus to the trigger or chat when dismissed. Opening another chat follows the normal path. A width change preserves the draft and keeps the right view visible without rewriting the stored dock preference.
- [x] Run the focused case, `ui::chrome::cards_tests` and `ui::shell_layout::tests`. Check the layout with and without interface scaling to confirm the breakpoints use logical content width.

**Result** — The medium-width header exposed an icon named Show Sidebar. It now has a visible Chats label and expanded state. The drawer has Close, receives keyboard focus on open, and returns it to Chats on dismissal. A row click opens its conversation and focuses the composer. The draft and stored dock preference survived button, shortcut, Escape, backdrop and resize interactions. At 600 points the header has Back, at 601–925 it has Chats, and at 926 the list docks. The headless test also checked the logical breakpoints at 150% interface scale. All 41 targeted checks passed.
