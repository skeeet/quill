# Quill priority UX fixes

This execution plan covers the four highest-priority findings in the [third desktop review](2026-12-05-quill-desktop-ux-third-pass.md). The [design system](../../design-system.md) governs shared behavior. Every task has an independent verification and commit to local main. Use synthetic data and GPUI Kit headless interactions for native UI. Use an isolated web fixture for the mini-app shell.

- [x] **18 · Attachment options and Retry.** In `composer/mod.rs`, `send_card/options.rs`, and the other Send Box option handlers, invalidate the current slot's media preparation and stale recovery when someone actually edits captured options. Keep the draft, tray, and unrelated slots. Test real Spoiler and caption control presses, a scripted late result, a stale Retry, and the same-value path.
- [x] **03 · Find viewport.** Give in-chat hits their own bounded scroll region in `search_ui/chat_search_bar.rs`. Pin query, filters, and recovery controls outside it. Type a broad query in Classic and Floating at 800 × 600, scroll to a late result, activate it, and verify the two Escape levels.
- [x] **04 · Foreground Search Escape.** Route Escape to narrow global Search before covered conversation layers in `esc_stack.rs`. Type and clear the global query at 500 and 785 points. Close Search and verify the underlying chat search and draft survive. Preserve visible docked workspace behavior.
- [x] **05 · Held drawer keyboard scope.** Trap Tab and Shift+Tab in the held Floating drawer, restore its trigger on dismissal, and reconcile focus at the one-column and docked breakpoints. Verify pointer and keyboard dismissal and passive peek.
- [x] **20 · Inspector placement and focus.** Reserve space for the inspector when a readable conversation still fits. Use foreground keyboard scope at overlay widths, with a visible return target. Measure Group Info and Shared Media across the breakpoint, and test focus, Escape, and retained draft.
- [x] **16 · Floating selection and pane edge.** Rebalance the shared semantic selection role in light, dark, and high-contrast themes. Preserve a visible selected state, text and unread-badge contrast, and the separate focus ring. Review both densities and a mixed-script 31K fixture offscreen.
- [x] **09 · Mini-app modal keyboard safety.** Give popup an accessible name even without a title. Focus Cancel or a neutral target when consent or destructive actions are present. Keep Tab inside, restore a surviving trigger or the shell fallback, and emit exactly one matching reply. Test real browser traversal across the iframe boundary where available.
- [x] **Integration.** Run the full application headless suite, strict Clippy, formatting, repository guards, and the shell checks. Record the evidence and the final local main revision.

## Verification record

| Task | Feature commit | Evidence |
| --- | --- | --- |
| 18 | `214e8c4cf` | All 145 send-related tests passed. GPUI Kit clicked Spoiler during preparation and Caption Above with Retry visible. The late result and stale Retry were discarded, and the draft and tray remained. |
| 03 | `328f5265a` | All ten focused Find and Search tests passed. At 800 × 600 with 40 hits, Classic and Floating retained at least 120 points of history. Scrolling held the history anchor steady, the last result was clickable, and Escape folded results before closing Find. |
| 04 | `5ecf8df40` | At 500 and 785 points, Escape cleared and closed global Search while retaining underlying Find or Pins and the draft. At 1200 points, Escape followed pane focus in Classic and Floating. All 34 Search, Escape, Settings Search, and profile modal tests passed. |
| 05 | `53c420c90` | Ten GPUI Kit drawer tests passed, including forward and reverse Tab, pointer dismissal, Escape, and resize focus handoff. |
| 20 | `c2ee6ab9a` | Seventy targeted tests passed on the integrated source. At 700 points the overlay kept Tab inside and restored focus. At 800 and 1200 points the inspector docked and long Shared Files titles left Close visible. Search and the drawer each took Escape when in front. |
| 16 | `bb84bd9fb` | Twenty chat-row tests passed. Six settled 1200 × 800 offscreen Metal captures at 2× covered dark, light, and high-contrast Standard and Compact. The fixture included a mixed-script chat list and a 31K unread count. |
| 09 | `c1e48880d` | Eight Chromium tests used the production shell with an offline cross-origin frame. Included safe defaults, both Tab directions, long content, Escape, stale and hidden triggers, focus recovery, and one reply. All 26 Rust webview helper unit tests passed. Native WebView behavior remains unverified. |

The integrated app tree on local main at `dad72af83` matched the checked-out source used for the full GPUI Kit run. The application suite passed 4,331 tests with three ignored and zero failures. Core and replay tests passed, including 8,971 core unit tests. The embedded shell passed eight offline Chromium tests and 26 Rust helper unit tests. Strict Clippy passed for the UI targets, core, and the webview helper. Formatting and repository guards passed. Native app windows were not used.
