# Pinned messages and search implementation microplans

> **For agentic workers:** Use `superpowers:executing-plans` or, when delegation is authorized, `superpowers:subagent-driven-development`.

**Goal** — Keep the conversation visible while making pinned messages and scoped search easy to reach.

**Architecture** — Retain the pinned message identity, existing request handling, scroll anchoring and per-window overlay ownership. Fit both features into the shared conversation frame. Change shared controls using the design-system contracts.

**Tech stack** — Rust, GPUI Kit, existing overlay and request state. **Spec** — [Master plan](2026-12-04-quill-desktop-ux.md), including global constraints and verification.

### CONV-01 · Replace the pinned banner with one readable line · P1

**Depends on** — DS-01. **Code** — [pinned banner renderer](../../../src/ui/message_actions/unpin_from_banner.rs), [chrome geometry](../../../src/ui/chrome/bars.rs), [density metrics](../../../src/density.rs), and [history viewport](../../../src/ui/conversation/history_viewport.rs). Extend [landing tests](../../../src/ui/conversation/landing_tests.rs).

- [x] Add `pinned_banner_stays_one_line_and_jumps_clear_of_header`. Seed a long mixed-script preview, one pin and eight pins. Assert a bounded single-line preview, reachable jump/list/dismiss controls, and a jump landing with the target below header insets. Cover Classic, Floating, Compact and 150% scale. Verify the previous history anchor survives changes to the banner height.
- [x] Run `cargo test --features demo-capture --locked --bin quill pinned_banner_stays_one_line`. Record baseline bounds and where they diverge from the target.
- [x] Render pin glyph + one-line preview + one trailing control. Give an untruncated accessible name to the jump action; put the pin count in the multi-pin list control. Preserve current jump/cycle behavior and the permission-specific action for a single pin. Target a 32-point compact and 36-point standard row before interface scaling, including its own padding. Use the same metrics for initial inset estimates and measurement. Keep Classic subdued, and let Floating reuse its parent header material. Any translucent treatment follows existing Glass preferences; use a legible solid treatment for increased contrast or reduced transparency.
- [x] Re-run the focused case and `conversation::landing_tests`. At QA-03, use approved captures to check the visual reading edge, one/two contrast modes, busy wallpapers and long preview truncation. Keep full text available on jump or equivalent existing interaction.

**Result** — Classic Standard measured 55 logical points at baseline. The bar now measures 36 in Standard and 32 in Compact. The headless cases verify one and eight pins, the retained history anchor, full accessible text for the long preview, and a visible jump landing in Classic and Floating, including 150% scale. All 9 landing tests passed. Visual comparison remains in QA-03.

### CONV-02 · Bound the pin list and separate bulk removal · P1

**Depends on** — CONV-01. **Code** — `pinned_list_panel(&self, chat_id: ChatId, cx: &mut Context<Self>) -> Option<AnyElement>` and `set_pinned_list_open(&mut self, chat_id: ChatId, open: bool)` in [unpin_from_banner.rs](../../../src/ui/message_actions/unpin_from_banner.rs); [top bar composition](../../../src/ui/conversation/top_bars.rs); [Escape handling](../../../src/ui/esc_stack.rs). Extend [menu target tests](../../../src/ui/message_actions/menu_targets_tests.rs).

- [x] Add `pinned_list_is_bounded_and_keeps_bulk_unpin_outside_primary_actions`. Seed eight pins and a narrow conversation. Assert the list scrolls independently, has a visible Close, and keeps all eight pins reachable. Cap the panel height, including its controls, at 40% of the unobstructed history viewport measured before the panel opens. Assert the bulk action is reachable from the secondary menu only when allowed. Check Cancel and Confirm in the offline fixture and verify the confirmed action sends one request for the shown chat with a recording transport.
- [x] Run `cargo test --features demo-capture --locked --bin quill pinned_list_is_bounded`. Also verify an eight-pin fixture reaches the last row by scrolling and the single-pin fixture does not open an empty list.
- [x] Use a compact anchored panel with a header, close action and scrollable body. Keep each pinned message once in the expanded list and remove the duplicate expanded-state preview from the surrounding chrome, while retaining the disclosure control. Keep the selected pin and existing jump handler. Move the bulk action into panel overflow and retain the existing confirmation, permission checks and reader hide behavior. Escape, choosing a pin, switching chat/account, closing the window and loss of the last relevant pin close the surface.
- [x] Run the focused case, `menu_targets_tests`, and `esc_stack`. Verify close restores focus to the pin trigger, and choosing a pin restores a useful conversation focus target and keeps Jump to latest usable.

**Result** — The eight-pin baseline used 344.5 points of a 276-point history viewport. The panel now stays within 40% of that viewport and scrolls independently. Headless checks cover the last row, close and Escape, focus restoration, reader permissions, and the bulk confirmation. The offline fixture verifies that Cancel preserves the pins and Confirm removes them. The recording transport verifies one request scoped to the shown chat. Six menu target tests, sixteen Escape tests, and nine history landing tests passed. Repeat Escape from the overflow menu in the native comparison if permissions change while the panel is open.

### CONV-03 · Give in-chat search precedence over expanded pins · P1

**Depends on** — CONV-02. **Code** — [search open/close actions](../../../src/ui/search_ui/chat_search_actions.rs), [conversation header buttons](../../../src/ui/conversation/header_view.rs), [in-chat search bar](../../../src/ui/search_ui/chat_search_bar.rs). Extend [chat_search_list_tests.rs](../../../src/ui/search_ui/chat_search_list_tests.rs).

- [x] Add `opening_chat_search_dismisses_pin_list_and_focuses_input`. From a live-shaped synthetic fixture, click the pin list and then click search. Repeat using the Find shortcut. Assert the extended pin list closes, the selected pin and reading anchor survive, the search receives focus, typed text reaches the search, and Escape first dismisses a nested scope/picker, then search. Assert the next focus target is the composer or triggering control according to entry path.
- [x] Run `cargo test --features demo-capture --locked --bin quill opening_chat_search_dismisses_pin_list`. Check that the baseline failure is the stacked controls or wrong focus, not missing fixture data.
- [x] In `open_chat_search_ui(&mut self, window: &mut Window, cx: &mut Context<Self>)`, close the pin list for the active chat only after search successfully opens. Do not reopen the list when search closes. Make the header control accurately announce its expanded/open state and the action it performs, and use one visible Close in the search surface. Preserve pending request matching and the existing focus on typed input.
- [x] Run the focused case, `chat_search_list_tests`, `member_field_tests`, and `esc_stack`. Test with a second chat window and account change so opening search in one context never edits another context's pin state.

**Result** — The headless fixture reproduced both panels stacking. Clicking Find or using its shortcut now closes expanded pins and focuses search. The history anchor and pin cursor survive opening and closing. Escape closes the sender picker first, then returns focus to Find after its activation or to the composer after the shortcut. A second chat window keeps its own panel state, and account teardown closes both surfaces. All 24 targeted search, sender-field, and Escape checks passed.

### CONV-04 · Clarify global versus in-chat search and reduce filter clutter · P2

**Depends on** — CONV-03 and DS-01. **Code** — [title-bar search](../../../src/ui/main_title_bar.rs), [search controls](../../../src/ui/search_ui/chat_search_bar.rs), and [global results](../../../src/ui/search_ui/search_results.rs). Extend [chat list keyboard tests](../../../src/ui/chat_list_keys_tests.rs).

- [x] Add `global_search_scope_and_overflow_are_reachable_by_keyboard`. Verify the title/fallback and sidebar routes lead to the same global search, Find in chat stays local, and every category and community scope remains keyboard reachable at a narrow list width. Exercise empty query, no matches, and returning to chats with a selected conversation.
- [x] Run `cargo test --features demo-capture --locked --bin quill global_search_scope_and_overflow`. Confirm clipped or ambiguous baseline controls independently of any network result.
- [x] Name the persistent sidebar field `Search chats and messages`. Keep the title-bar global affordance as the fallback when that field is unavailable. Name the local action `Find in chat`, keep existing shortcuts, and use one close affordance per open surface. Keep common search categories in view and put the remainder in accessible overflow. Put community scope in a labeled selector. Show the active scope next to the query and one helpful empty-state instruction per view.
- [x] Re-run the focused case, `chat_list_keys_tests`, `search_ui::top_people::tests`, and `chat_search_list_tests`. Verify no category or result type disappears under width or scale constraints and results keep their existing activation behavior.

**Result** — The title-bar search could focus an invisible field when the list was hidden. It now reveals the global field without leaving the conversation. Chats and Channels stay visible alongside the keyboard-accessible category menu. The community selector names the active scope. Both search entry paths, no matches, result activation, and closing back to the conversation passed. Verified the fallback in Compact Classic at 500 points and Floating at 785. All 39 targeted keyboard and search checks passed.
