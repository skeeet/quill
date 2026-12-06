# Quill desktop UI and UX second pass

Review baseline: `65d6a6e45`. This pass covers the signed-in desktop workspace, search, reading, sending, settings, inspectors, media, calls, and feedback. The [design system](../../design-system.md) governs shared treatment. Use seeded data and GPUI Kit headless tests. Leave onboarding and VoiceOver to their separate passes.

## Assessment

| Surface | What works | What needs attention |
| --- | --- | --- |
| Window and navigation | Classic has clear adjoining panes. Floating keeps a predictable drawer breakpoint, and its labeled fallback now distinguishes global Search from Find in Chat. Dense rows protect title and unread count, and filter changes preserve the conversation and draft. | Global Search can activate a chat from another category. A held drawer blocks the pointer while underlying controls remain reachable by Tab. The docked resize handle is offset from the pointer by the Floating gutter. |
| Conversation and composer | The pin preview is one line, the expanded pin list has a height cap, and Escape unwinds Find before returning to the header. Drafts and partial-send recovery have clear owners. | Cancel can discard the tray while a preparation job still owns the files. A popular Find query can expand enough rows to cover the history. Bulk selection visually replaces the header while its controls still contribute keyboard stops. |
| Settings, profiles, and media | Settings search offers breadcrumbs and arrival highlights. Inspector actions use measured labels and overflow. Media grids preserve scroll position, and first-page loading, empty, and error states are distinct. | Settings can hide an explicitly chosen destination behind results and select offscreen hits. Playback shortcuts can consume focused toolbar activation. The photo grid gives older-page failures the same presentation as an idle Load more action. |
| Feedback and shared patterns | Status distinguishes temporary notices from errors, and partial-send recovery sits with the affected draft. Theme tokens, compact metrics, accessible names, and reduced-transparency fallbacks already exist. | Toast recovery actions depend on clicking the whole card. Saving and undoing need visible, named actions with keyboard access and an unambiguous click target. |

The current code and existing headless coverage support the strengths above. The work items below identify source-level defects and require a failing headless reproduction before changing behavior. Apply the smallest change that clears each reproduction.

### Observed visual hierarchy

GPUI's offscreen Metal renderer drew the current synthetic workspace at 2×. At 1200 × 800 logical points, all four dark combinations retained a clear list-to-history boundary, readable timestamps, one muted 31K indicator, and a single-line pin. The dark and light Floating Compact captures both put the docked sidebar fill about 1.19:1 from the plain canvas. The gutter and frame carry the separation in this sample. These ratios describe the difference between surfaces. Measure text and controls against their own backgrounds. In Classic the fixed column edge and row alignment organize the list. Floating depends on the gutter, which is easier to lose against a quiet wallpaper.

The open row drew much more attention in Floating. In the dark Compact sample its fill was RGB 19/96/216, about 2.93:1 against the sidebar. Classic's corresponding fill was RGB 30/50/81, about 1.29:1 against the same sidebar. In light Floating it was 4.70:1 against the sidebar. The selected row, outgoing bubbles, and Send control all compete for the same blue emphasis. Tune the shared selection role and preserve a distinct selected state, readable count, and separate keyboard focus. The subdued unread badge is useful in a busy list. The current chat rows keep routine channel and mute status in their accessible descriptions and omit both glyphs. The secret-chat lock and unread count have separate visual roles.

At 800 logical points Floating had a clean entry from the chat header into the drawer and the labeled global Search stayed distinct in the title area. At 500 it switched to a one-column conversation with Back and a separate search fallback. The compact labeled Search control has clearer purpose and alignment than the round icon in the earlier reference. Its return-focus route still needs N3. A Settings capture showed the window-level Search button at the same time as Search settings, although the window-level path opens a chat results pane behind Settings. S1 removes this duplicate entry point.

Keep the one-line pin beside its navigation actions. Its thin edge and shared Floating header surface already return vertical space to history. Judge translucent material on a busy wallpaper and in reduced transparency before changing the opacity. Keep the expanded pin list separate and bounded.

The Appearance screen uses compact labeled sections and puts layout and scale up front. Search results retain their breadcrumbs. The inspector benefits from named actions and a single More action. First-page calls and media lists retain clear type and date information. The confirmed focus and recovery gaps below are higher priority than changing these layouts.

### Review lenses

| Skill | Applied check |
| --- | --- |
| GPUI UI Design | Bound results inside the available pane, preserve scoped focus, and compare resolved geometry at both densities. |
| Build GPUI Apps | Trace actual key and pointer dispatch through pinned components, use retained handles for scrolling and focus, and keep lifecycle state with the send or surface owner. |
| Desktop App Design | Keep dense workflows keyboard-first and preserve document, chat, or selection context during pane changes. |
| Apple Design | Check familiar toolbar groups, visible focus, menu and shortcut access, and predictable transitions between controls and content. |
| Interface Design | Keep reading and composing dominant, reduce competing surface weight, and put feedback next to its affected action. |
| Impeccable | Apply Operate-mode restraint, evaluate failure and recovery paths, and use rendered evidence for visual claims. |
| Use Design System | Reuse existing control, scroll, color, density, and feedback patterns; update a shared contract where behavior changes. |
| UI Design | Stress narrow and enlarged windows, long labels, and empty/loading/error states. Apply the transferable checks to desktop GPUI. |

## Execution order

Start each section with its first item. Land and verify independent changes on local `main` as they become ready. P0 can send content after an explicit cancellation. P1 interrupts normal interaction or changes its destination. P2 affects clarity or uncommon geometry. Other items in each section follow the first slice in priority order.

### 1. Conversation and sending

- [x] **C1 · P0 · Cancel attachment preparation.** In [send_prep.rs](../../../src/ui/send_prep.rs), remove only the current slot’s preparing request when Send Box explicitly cancels through its footer, close control, or Escape. Keep the caption as a draft and ignore a late result for that request. Window closure or chat switches that leave the send running keep their current behavior. In [send_card/tests.rs](../../../src/ui/send_card/tests.rs), stage a deterministic preparation, drive the real Cancel control, deliver the old result, and prove there is no submit or recovery note. Also start a second request in the same slot and prove the old completion cannot clear it.
- [ ] **C2 · P1 · Bound expanded Find results.** Replace the unbounded hits column in [chat_search_bar.rs](../../../src/ui/search_ui/chat_search_bar.rs) with a clipped, scrollable viewport. Keep the field, count, dismissal, and retry controls available and preserve the history area in Classic and Floating. Drive a query with 50 hits in [chat_search_list_tests.rs](../../../src/ui/search_ui/chat_search_list_tests.rs) at 800 × 600, scroll to a late result, and verify click, result jump, and both Escape levels.
- [ ] **C3 · P1 · Keep bulk-selection focus on visible actions.** Review the overlaid header in [selection_mode.rs](../../../src/ui/selection_mode.rs). Exclude covered header controls from keyboard navigation while keeping bar geometry and the original post-cancel focus path. Extend [album_select_tests.rs](../../../src/ui/album_select_tests.rs) to Tab forward and backward through selection and check Escape in both layout styles.

- [ ] **C4 · P2 · Retry a failed first Find request.** Give the error state in [chat_search_bar.rs](../../../src/ui/search_ui/chat_search_bar.rs) an inline Retry that reissues the same query with its sender and media scope. Inject a matching first-page failure and assert that retry gets a fresh request identity.

### 2. Navigation and global search

- [x] **N1 · P1 · Activate a visible result on Enter.** Replace the unfiltered chat fallback in [chat_search_bar.rs](../../../src/ui/search_ui/chat_search_bar.rs) with the displayed search order already owned by [chat_list_keys.rs](../../../src/ui/chat_list_keys.rs) and [search_results.rs](../../../src/ui/search_ui/search_results.rs). Exercise mixed private and channel matches, a public-only match, and a category with zero visible matches. Preserve explicit highlighted activation and ordinary chat title lookup.
- [ ] **N2 · P1 · Scope Tab to the held drawer.** Use the existing dismiss-layer focus group in [sidebar_view.rs](../../../src/ui/shell_layout/sidebar_view.rs) for modal drawer and overlaid search. At 800 points, test forward and reverse traversal, dismissal, and return focus to Chats. Repeat with a peeking sidebar and while crossing the 600- and 925-point boundaries with focus in the drawer. Keep focus in the docked list only while it remains visible.
- [ ] **N3 · P1 · Restore focus after title-bar search.** Give the visible fallback in [main_title_bar.rs](../../../src/ui/main_title_bar.rs) stable focus ownership and restore it when the title button opened search. Preserve shortcut-driven return to the conversation. Test a read-only channel at 500 and 785 points, where the composer cannot accept focus.
- [ ] **N4 · P2 · Align the docked resize handle with the pointer.** Derive the list width from the same rail and gutter geometry used by the laid-out handle in [view.rs](../../../src/ui/shell_layout/view.rs). Drag the real hit target at a wide width in Classic and Floating, keeping the current clamp and double-click reset.

- [ ] **N5 · P2 · Quiet Floating chat selection.** Adjust the semantic selection role in [row_ink.rs](../../../src/ui/chat_row/row_ink.rs) and its theme mapping. Compare settled light and dark panes with mixed-script titles, a muted 31K row, and visible keyboard focus. Check the selected label and count against their composited fill and keep an identifying cue distinct from keyboard focus. Validate both densities and contrast modes.

### 3. Settings and utility views

- [x] **S1 · P1 · Honor explicit Settings navigation during search.** Route page and profile-card clicks in [sidebar.rs](../../../src/ui/settings_window/sidebar.rs) through the existing search exit and page activation. At a wide width, search for `proxy`, click Appearance, and assert that the requested page is visible with the query cleared. Give narrow search a pointer dismissal using the same exit path, and surface only Search settings while this workspace is active.
- [x] **S1a · P1 · Keep keyboard shortcuts in the visible Settings workspace.** When a toast owns focus, Cmd/Ctrl+K and Cmd/Ctrl+F still open Settings search. Escape closes a visible dialog or Settings layer before clearing its query. Preserve a global chat search stored underneath the Settings workspace. Regression coverage uses a real Tab-focused toast, a Privacy layer, and a kit dialog.
- [x] **S2 · P1 · Let a focused video control handle its own keys.** Scope the playback interceptor in [window_keys.rs](../../../src/ui/window_keys.rs) and [playback.rs](../../../src/ui/media_viewer/playback.rs) to the viewer canvas behavior. Tab to Close and the toast action, and test Enter and Space separately. Verify that a picture click returns focus to playback and closing restores its invoking focus.
- [ ] **S5 · P1 · Keep video controls available during keyboard use.** In [actions.rs](../../../src/ui/media_viewer/actions.rs) and [chrome.rs](../../../src/ui/media_viewer/chrome.rs), suspend auto-hide while a viewer control holds keyboard focus. Re-arm the timer when focus leaves the toolbar. With the pointer outside the chrome, Tab to Close, advance the manual clock past the hide delay and fade, and activate the still-visible control. Starting from a hidden toolbar, make Tab reveal it and keep traversal off covered workspace controls.
- [ ] **S3 · P2 · Keep the selected Settings result in view.** Use measured row geometry and the existing scroll mechanism from [arrival.rs](../../../src/ui/settings_window/arrival.rs) to reveal the selected result in [search.rs](../../../src/ui/settings_window/search.rs). At 600 × 480 with a broad query, check Down past the bottom, Up wrap, and activation.
- [ ] **S4 · P2 · Report shared-media pagination progress and failure.** Reuse the loading and retry treatment in [shared_media_list.rs](../../../src/ui/shared_media_list.rs) for photos in [shared_media_grid.rs](../../../src/ui/shared_media_grid.rs). Inject an older-page failure and verify that retry keeps the loaded tiles and anchor.

### 4. Shared feedback and integration

- [x] **F1 · P1 · Name actionable toast controls.** In [status_toast.rs](../../../src/ui/app_render/status_toast.rs), separate status copy from explicit Show in folder and Undo buttons. Use the existing localized action names and note ownership. Exercise real pointer and keyboard activation with the scripted OS request in [os_open_tests.rs](../../../src/ui/os_open_tests.rs). Verify that clicking notification text does not trigger the recovery action, and ordinary notifications still dismiss without passing the click through.
- [x] **F1a · P1 · Resume the toast timer in an inactive window.** Keep the pointer-hover pause independent of the keyboard pause. Release the latter as the host deactivates, including when it skips a frame. Verify retained focus, inactive redraw, reactivation, and queue progress with a headless window.
- [x] **F2 · P2 · Record verification by mode.** Check Classic and Floating in Standard and Compact, with drawer and single-column widths, and the existing 200% fixture. Review rendered appearance against the current design system when an offscreen renderer is available. Keep pixel evidence and native platform observations distinct from GPUI geometry and event evidence.
- [x] **F3 · Integration.** Run the complete headless app test binary, strict Clippy, formatting, and repository guards on the integrated revision. Record the cases covered and any remaining constraints here.

- [ ] **F4 · P2 · Restore focus in the mini-app shell.** The embedded shell gives its popup initial focus, but [closing it](../../../crates/webview-host/src/shell/page.js) does not restore the invoking control and the modal does not bound Tab. Exercise the shell’s own buttons and the iframe boundary with an isolated web fixture. Confirm Escape closes the topmost layer and returns focus before it can close the mini app.

## Evidence and execution log

- Baseline `65d6a6e45` passed 4,301 headless app tests, with three ignored. The offscreen matrix captured Classic and Floating in Standard and Compact at 1200 × 800, light Floating at 1200 × 800 and 800 × 800, and the one-column configuration at 500 × 800. The synthetic settings and utility captures support the observations above. Screenshots stay outside source control.
- Native window decorations, live calls and hardware capture, and the separate VoiceOver pass require their own evidence.
- C1 landed in `f8ab4b27d`. The Send Box footer, close button, and Escape release the owned preparation request. The 33 send-card and preparation tests cover a delayed completion, a second request in the same slot, the caption draft, and focus.
- N1 landed in `ea38311bf`. The 37 search and navigation tests cover filtered and public results, empty tabs, quick filter changes, and preserved keyboard navigation.
- F1 landed in `7b7c0f989`. The 79 targeted tests cover recovery actions, safe body clicks, a scripted system failure, keyboard focus, and paused expiry.
- S1 landed in `e21343962`. The two new tests first reproduced the retained query and missing narrow Cancel. The fix passed all 95 focused Settings, window shortcuts, and chat navigation tests.
- S1a landed in `9a66a906c`. All 77 targeted tests passed, covering visible Settings shortcuts from the toast and Escape ordering across the main and secondary windows.
- S2 landed in `a8185d3b3`. All 14 targeted viewer tests passed. They cover real focused-button presses with release, restoring workspace focus, clicking the picture to regain playback focus, and preserving Space hold behavior. The remaining auto-hide problem has its own task in S5.
- F1a landed in `db374b4f9`. All 80 targeted tests passed, including retained host focus, deactivation between draws, reactivation, and independent hover and keyboard pauses.
- F2 includes settled offscreen draws of the profile, shared media, preparing send box, and video viewer. The existing 200% integrated keyboard and layout fixture passed with S1. The initial menu and surface animations were settled with the deterministic display clock for these additional captures.
- The integrated application at `d4f1d9229` passed 4,318 headless tests, with three ignored and zero failures. The suite includes typed input, pointer and keyboard activation, focus, scripted playback, and window activation changes. Formatting, repository guards, and strict all-target Clippy passed. The final verification commit adjusts only test references and this record.
- The separate CoreText conformance check still fails for two mixed Hebrew and Latin strings containing U+2028, matching the pre-sync result. The conformance sources and dependency lock were unchanged. The GPUI headless application suite is a different gate.
