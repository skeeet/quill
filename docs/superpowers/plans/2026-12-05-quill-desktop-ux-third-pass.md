# Quill desktop UI and UX third pass

This implementation plan starts from local main `89b3fa548` and the [Quill desktop design system](../../design-system.md). It covers the signed-in workspace, navigation, search, reading, composition, utilities, windows, feedback, and the embedded mini-app shell. Use seeded data and GPUI Kit headless events for native interactions. Onboarding and VoiceOver have their own passes.

## Assessment

Observations describe the starting revision. The checklist and execution log record completed follow-ups.

| Surface | What to preserve | What obstructs the task |
| --- | --- | --- |
| Classic, Floating, and Compact | Classic's fixed edge, Floating's gutter, and the shared row anatomy make a busy list scannable. Compact keeps the time and unread badge in stable lanes. The one-line pin and narrow Search label conserve room. | Floating's selected row carries the same strong blue as Send and outgoing messages. Drawer keyboard traversal can reach covered controls. Docked resize drops the gutter and pointer's grab offset. |
| Search | Global categories are visible and the previous visible-result Enter fix respects them. Find has explicit older/newer, sender, media, list, and close controls. | Narrow global Search lets Escape dismiss an underlying Find or pin layer first. A typed channel query can show a blank results body. A long conversation search can push history out of its viewport. |
| Reading and sending | Pin jump, pin list, and bulk-send controls use separate surfaces. Named Cancel closes the preparation job and preserves the caption. Retrying partial sends already works from the affected draft. | Removing a tile can send a batch that still contains it. Cleanup by path can clear a fresh attachment when the same file was attached again during preparation. Bulk-selection focus can reach the covered header. A failed initial Find lacks an actionable recovery state. |
| Settings, people, calls, and media | Settings search gives breadcrumb context. Inspectors preserve their measured overflow. Playback has separate keyboard focus for its canvas and controls. Media file lists distinguish several request states. | The Settings cursor can move below its scrollport. The player can hide a focused control. Photo pagination gives failure no clear retry. The Calls conversation row lacks a keyboard stop. |
| Feedback, dialogs, and mini apps | Toasts have separate named actions and release keyboard pause when their window deactivates. Native dialogs have explicit dismissal paths. | The mini-app popup leaves the covered shell and iframe reachable by keyboard. Closing a popup can strand focus. |

## Issue list and execution order

P0 can send content contrary to a direct edit or discard unsent material. P1 interrupts a frequent task or makes a visible command unreachable. P2 adds avoidable friction or weak hierarchy. Earlier items are carry-forward only where the current source still has the defect. Each task below has a single verified merge. Headless test inputs use production control paths and manual clocks or scripted answers.

| ID | Priority | Trigger and effect | Evidence |
| --- | --- | --- | --- |
| 01 | P0 | Remove a tile while Preparing. The pending result still owns the old file list and can submit the removed attachment. | [Tile action](../../../src/ui/send_card/tiles.rs:449), [tray removal](../../../src/ui/composer/mod.rs:734), [completion](../../../src/ui/send_prep.rs:341). |
| 02 | P0 | Reattach the same path while an earlier send is preparing. Cleanup matches paths and can clear the unsent copy. | [Attachment identity lookup](../../../src/ui/composer_sends.rs:429), [cleanup](../../../src/ui/send_prep.rs:497). |
| 03 | P1 | Query many in-chat matches in a short window. The expanded hits column takes vertical room from history. | [Results column](../../../src/ui/search_ui/chat_search_bar.rs:270). |
| 04 | P1 | Open narrow, overlaid global Search on top of Find or Pins. Escape touches the covered conversation state first. | [Narrow search placement](../../../src/ui/shell_layout/view.rs:27), [Escape order](../../../src/ui/esc_stack.rs:296). |
| 05 | P1 | Hold the Floating chat-list drawer open and Tab beyond its controls, or resize through the drawer breakpoint. Focus can enter the covered chat or remain associated with a hidden control. | [Drawer](../../../src/ui/shell_layout/sidebar_view.rs:305), [resize synchronization](../../../src/ui/shell_layout/sidebar_view.rs:140). |
| 06 | P1 | Use title-bar Search over a read-only chat at a narrow width. The fallback cannot restore focus to a composer, and the invoking Search button has no return route. | [Title search](../../../src/ui/main_title_bar.rs:81), [search exit](../../../src/ui/search_ui/mod.rs:386). |
| 07 | P1 | Enter bulk message selection, then Tab into the covered conversation toolbar. | [Selection overlay](../../../src/ui/selection_mode.rs). |
| 08 | P1 | Tab to a video control and wait for idle. Auto-hide can remove that focused control. | [Idle behavior](../../../src/ui/media_viewer/actions.rs:617), [toolbar removal](../../../src/ui/media_viewer/chrome.rs:415). |
| 09 | P1 | Open a mini-app popup and press Shift+Tab. The modal leaves the shell and iframe reachable and closes without a focus return. | [Dialog markup](../../../crates/webview-host/src/shell/index.html:35), [popup lifecycle](../../../crates/webview-host/src/shell/page.js:373). |
| 10 | P2 | The first Find request fails or cannot be sent. The bar offers no first-page Retry. The From picker presents a failed lookup as no members or leaves earlier results unexplained. | [Search caption](../../../src/ui/search_ui/chat_search_bar.rs:90), [dispatch](../../../src/connect/search/chat_search.rs:571). |
| 11 | P2 | A typed Channels query finds only a private chat. The filtered UI is blank although the raw response marks it ready. | [Type filtering](../../../src/ui/search_ui/search_results.rs:98), [empty hint](../../../src/ui/search_ui/search_results.rs:143). |
| 12 | P2 | Arrow through a long Settings result list. The selection keeps moving while the viewport stays still. | [Keyboard search](../../../src/ui/settings_window/search.rs), [existing scroll path](../../../src/ui/settings_window/arrival.rs). |
| 13 | P2 | Load another page of photos and inject a failure. The grid presents the same affordance as idle pagination. | [Photo grid](../../../src/ui/shared_media_grid.rs), [file list](../../../src/ui/shared_media_list.rs). |
| 14 | P2 | Navigate Call history by keyboard. Callback is focusable, while opening the chat from the row takes a click. | [Call row](../../../src/ui/calls/call_again.rs:292), [callback](../../../src/ui/calls/call_again.rs:352). |
| 15 | P2 | Grab a docked resize grip off-center. The list moves away from the grab point, with a larger jump in Floating. | [Pointer-to-width calculation](../../../src/ui/shell_layout/view.rs:237), [grip placement](../../../src/ui/shell_layout/sidebar_view.rs:205). |
| 16 | P2 | Compare the open chat with Send and outgoing bubbles in Floating. All carry strong blue emphasis, while the pane edge reads mostly through the gap. | [Row roles](../../../src/ui/chat_row/row_ink.rs), [chrome roles](../../../src/ui/app_theme/kit_colors.rs). |

| 18 | P1 | Toggle spoiler during preparation. The active preview accepts the edit but the outbound result carries the old spoiler flag. | [Spoiler control](../../../src/ui/send_card/tiles.rs:407), [prep snapshot](../../../src/ui/send_prep.rs). |
| 19 | P1 | Open a result inside the held Floating drawer. The new conversation opens behind the still-open drawer. | [Search result handoffs](../../../src/ui/search_ui/chat_search_bar.rs:423), [normal list activation](../../../src/ui/chat_list/mod.rs:192). |
| 20 | P1 | Open the Floating group inspector or file panel at an overlay width. It covers message text and trailing conversation controls while focus can still enter them. | [Panel placement](../../../src/ui/shell_layout/view.rs:289). |
| 21 | P2 | Cancel global Search from Calls or Contacts. The previous destination becomes Chats. Closing conversation Find by shortcut in a read-only channel can strand keyboard focus. | [Global search opening and exit](../../../src/ui/search_ui/mod.rs:348), [chat focus](../../../src/ui/chat_list_keys.rs:517). |
| 22 | P2 | Show the archive in the list without its rail. The outline/count pair bypasses the shared contrast resolver, and the accessible value can be abbreviated. Media-list controls expose generic message IDs in their accessible names. | [Archive badge](../../../src/ui/archive_row.rs:31), [Shared Media rows](../../../src/ui/shared_media_list.rs:78). |

| 23 | P1 | Focus the viewer's saved-folder action and wait. It expires on its own timer even while focused. | [Viewer-specific notification](../../../src/ui/media_viewer/overlay_controls.rs:101), [timer](../../../src/ui/media_viewer/actions.rs:205). |
| 24 | P2 | Dock the Classic photo panel at 970 points with a 300-point sidebar. The grid arranges 320-point rows in a 290-point pane. | [Fixed grid width](../../../src/ui/shared_media_grid.rs:26), [shell geometry test](../../../src/ui/shell_layout/tests.rs:31). |
| 25 | P2 | With left-side folders and global Search open, click an explicit folder. The hidden filter changes behind Search. | [Rail placement](../../../src/ui/chat_list/sidebar.rs:48), [search branch](../../../src/ui/chat_list/sidebar.rs:148). |
| 26 | P2 | Browse Calls with another page available. It can show a spinner while the page is idle. Common call-kind labels can truncate their duration. | [Pagination](../../../src/ui/calls/call_again.rs:201), [status line](../../../src/ui/calls/call_again.rs:342). |

## Action plan and tasks

Sequence across sections: 01, 02, 18, 03, 04, 05, 19, 06, 07, 20, 08, 09, 23, 10, 11, 12, 13, 24, 14, 26, 21, 25, 22, 15, 16, 17.

### A. Protect sending

- [x] **01 · Invalidate preparation on attachment removal.** In [composer/mod.rs](../../../src/ui/composer/mod.rs), invalidate the current slot's preparing request after a successful remove and before clearing the empty tray. Keep another slot's job and the caption. In [send_card/tests.rs](../../../src/ui/send_card/tests.rs), reuse the held preparation fixture, click the real Remove control for a single item and for one item in a batch, then deliver the old answer and inspect the send or recovery state. Verify a stale click leaves preparation alone and a second send can start.
- [x] **02 · Clean up the sent attachment identities.** Use the tray item identities already owned by [composer_sends.rs](../../../src/ui/composer_sends.rs) in the [send origin](../../../src/ui/send_prep.rs) through preparation and handoff. Change successful and partial cleanup to use those IDs. Attach the same path twice in sequence, remove only the originally handed-off entry, and assert the newer entry survives. Verify a partial retry does not resurrect an already handed-off item.

- [x] **18 · Keep preparation options honest.** Treat a change to spoilering or another send setting shown as part of the active batch as an edit that needs a fresh prepare. Audit the actual handlers in the tile and footer. Exercise a fake success response after toggling Spoiler and verify it cannot send with the old modifier. Confirm retry cannot silently replay a stale setting.

### B. Keep the active workspace operable

- [x] **03 · Bound the Find hits viewport.** Give [chat_search_bar.rs](../../../src/ui/search_ui/chat_search_bar.rs) a list-height budget from the conversation pane. Pin query, scope, count, close, and recovery controls outside the list's scroll area. Type a seeded broad query at 800 × 600 in Classic and Floating. Measure the results and history bounds, scroll to a late hit, select it, and check the two Escape levels.
- [x] **04 · Give narrow global Search first use of Escape.** In [esc_stack.rs](../../../src/ui/esc_stack.rs), honor the surface drawn over narrow conversation before dispatching to hidden Find or Pins. At 500 and 785 logical points, open each underlying layer, open global Search, type, then clear and close it with Escape. Assert the underlying query, pinned state, and draft survive. Test docked Escape with focus in each pane.
- [x] **05 · Bound Tab to the held drawer.** Use the existing DismissLayer focus group in [sidebar_view.rs](../../../src/ui/shell_layout/sidebar_view.rs). At 800 logical points, cycle Tab and Shift+Tab, dismiss by Escape and click, then resize across 600 and 925 while focused. Test passive peek and docked variants independently.
- [x] **06 · Restore title-bar Search focus.** Record a stable trigger in [main_title_bar.rs](../../../src/ui/main_title_bar.rs) and restore it through [search dismissal](../../../src/ui/search_ui/mod.rs). Use a read-only channel at 500 and 785 points and exercise pointer Close and Escape. Exercise the global shortcut from an editable chat and confirm the composer remains its return route.
- [x] **07 · Give selection ownership of the conversation toolbar.** Remove covered header controls from the keyboard path while [selection mode](../../../src/ui/selection_mode.rs) occupies that region. Keep geometry stable. At both densities, traverse the visible selected-message actions, cancel selection and verify the return target. Test the read-only variation and both workspace styles.

- [x] **19 · Close a held drawer after result selection.** Reuse the normal successful list handoff after resolving a global chat or message search target. At 800 points exercise pointer and Enter separately, confirm the drawer closes and focus enters the destination, and verify cancel restores the drawer.
- [x] **20 · Keep the inspector from covering active work.** Fit a docked pane where the minimum conversation width allows it. At remaining overlay widths give the inspector an explicit handoff and return route. Test group info and shared files in narrow and wide Floating with text, header controls, composer, and Tab traversal.
- [x] **21 · Restore the search context.** Restore Calls or Contacts when their transient global Search is cancelled. Keep a surviving history focus for Find closed by shortcut in a read-only channel. Test those unrelated entrypoints separately against their existing navigation owners.

- [x] **25 · Resolve explicit folder selection while searching.** Make leading rail folder activation follow the same visible navigation policy as the top-strip configuration. Open Search at 1200 points, type, click a named folder, and verify the visible view follows the chosen scope while preserving the chat and draft.

### C. Keep utility controls usable and recoverable

- [x] **08 · Keep video controls visible for keyboard work.** Keep the viewer's owned idle timer suspended while its toolbar has focus. Reveal the controls before Tab from a hidden canvas and keep focus above covered workspace controls. In [viewer keyboard tests](../../../src/ui/video_player/tests/viewer_keyboard.rs), advance the manual clock through the hide boundary and fade, then activate Close. Preserve pointer auto-hide and the existing Space hold.
- [x] **09 · Contain the mini-app popup's keyboard loop.** Give the [trusted shell popup](../../../crates/webview-host/src/shell/page.js) a usable accessible name for its optional-title state, contain Tab inside it, and return focus to the prior visible control or shell fallback. In an isolated shell fixture, test one and several actions, reverse Tab, Escape priority, and a WebView/iframe boundary with stale targets. Default to the safe choice on discard and clipboard-consent prompts, and verify a focused approval sends one reply for its own ID.
- [x] **10 · Retry the first Find request.** Keep the existing Failed state for local and remote errors by [the search driver](../../../src/connect/search/chat_search.rs). Render inline Retry with [the existing search controls](../../../src/ui/search_ui/chat_search_bar.rs), reuse the same sender and media criteria, and issue a fresh request. Test transport refusal, a failed answer, retry success, and an old reply arriving late. Apply the same failure and retry contract to the From picker, including failure after results for a different query.
- [x] **11 · Show an empty state for the visible global category.** Derive the hint from the sections actually drawn in [search_results.rs](../../../src/ui/search_ui/search_results.rs). Test a Channels query with a raw private hit, server pending, a public hit, and no result at all. Keep Enter inert when the view has no target.
- [x] **12 · Keep the selected Settings hit in view.** Reuse the [Settings scroll owner](../../../src/ui/settings_window/arrival.rs) to reveal the selected hit. At 600 × 480, type a broad query, press Down beyond the viewport, wrap back with Up, and open the visible selected destination. Check 200% interface scale.
- [x] **13 · Present photo pagination failure where it happened.** Use the existing media list conventions for progress and Retry in [shared_media_grid.rs](../../../src/ui/shared_media_grid.rs). Seed an older-page failure, preserve loaded photos and their scroll position, and assert a fresh request on Retry.
- [x] **14 · Make the Calls row keyboard activatable.** Give the chat identity in [call_again.rs](../../../src/ui/calls/call_again.rs) the same action semantics as other conversation rows, with a distinct callback action. Tab to each target and verify Enter opens the conversation or invokes the existing fake callback accordingly. At large interface scale, verify both remain visible.

- [x] **22 · Resolve archive and library row semantics.** Reuse the contrast-resolved count role and exact unread label for archive fallbacks. Verify 31,234 unread with the rail hidden in both themes. Give media rows a contextual name based on their visible file, link, or track title, then test activation semantics in the headless tree.

- [x] **23 · Use the shared notification behavior for saved media.** Keep the viewer's placement. Use the established Show in folder label and pause expiry while the button has focus or the pointer is over it. Tab to the viewer-specific action, advance the manual clock, and verify the action reveals the expected file. Check deactivation separately.
- [x] **24 · Size photo grids from their resolved panel.** Pass the real panel width to the existing grid layout and preserve the first visible message identity when the number of columns changes. Measure every tile at Classic 970 points, then resize wider and into the full-width gallery.
- [x] **26 · Communicate Calls loading and reserve duration.** Draw spinner only during a queued request and expose recovery for failure. Keep call direction, kind, and duration understandable within the sidebar. Exercise an idle next offset, pending response, failure, and long localized status at 300 points.

### D. Tune the workspace and verify

- [x] **15 · Resize from where the pointer grabbed the divider.** Use the same rail and gutter geometry as the drawn divider, plus its pointer-down offset. Simulate an offset drag in both docked modes, and verify clamp and double-click reset. Include a mode change during drag.
- [x] **16 · Quiet the Floating open row and clarify the pane edge.** Change the existing semantic row role and review both densities with dark, light, and high-contrast themes. Retain the ring for keyboard focus, readable title and unread badge, and Quill's existing card edge fallback. Compare settled offscreen before and after with long mixed-script titles, 31K counts, and a typical message canvas.
- [x] **17 · Integrated regression pass.** Run `cargo test --offline --locked --features demo-capture --bin quill`, strict all-target Clippy, formatting, and the repository guards. Record actual results for typing, click, shortcuts, focus, mode width, and theme measurements. Link captures by revision and mark remaining checks.

## Design and verification evidence

| Lens | How it informed the review |
| --- | --- |
| GPUI UI Design | Layout bounds, stable component identity, and one keyboard owner for each visible surface. |
| Build GPUI Apps | Actual GPUI Kit key dispatch, scoped preparation identity, retained handles, and manual clock tests. |
| Desktop App Design | Reading space, predictable master/detail navigation, keyboard traversal, and panel resizing. |
| Apple Design | macOS window and split-view conventions, visible focus and selection, concise feedback, and foreground Escape behavior. |
| Interface Design | Lower competing emphasis, keep controls grouped, protect the conversation as the primary task. |
| Impeccable | Operate-mode critique of hierarchy, motion, copy, adaptation, and visible error recovery. |
| Use Design System | Existing palette, density, focus, scroll, button, and overlay contracts. Update the file with new shared behavior. |
| UI Design | Stress realistic long text, counts, short windows, loading, empty/error states, and the embedded shell keyboard boundary. |

Fresh offscreen Metal rendering at 2× captured Classic and Floating Standard/Compact at 1200 × 800, light Floating at 1200 and 800 points, and one-column Floating at 500 points. Utility captures cover short-window Appearance and Calls, bulk selection, Group Info, Shared Files, Send Box preparing, and playback. At 1200 × 800, the files panel visibly occludes the outgoing bubble and the conversation's trailing actions. The Calls capture truncates the outgoing video label. Settings shows only its own search field. The selected chat's blue remains visually stronger in Floating than in Classic.

The previous palette measurements are comparison evidence. A source-based calculation for the Day/Classic Archive fallback gives approximately 2.55:1 for white count text against its fill. Verify the composited pixel pair when changing the archive role. A production shell JavaScript probe with a mocked DOM confirmed initial focus on **Close anyway** and one Escape reply without focus restoration. Real browser traversal remains part of task 09. Native window materials and real call hardware need their own evidence.

## Execution log

- Task 01 reproduced the send handoff after Remove with a real GPUI Kit click and a scripted preparation. Invalidating only the affected slot passed all 27 Send Box tests and 15 preparation tests. The regression covers a lone tile, removal from a batch, the caption, an invalid index, and a concurrent preparation in another chat.

- Task 02 reproduced identity loss by using Send Box Add to create a separate attachment with the same canonical path before a simulated successful handoff. Cleanup now retains that second item. All 16 preparation and cleanup tests passed, including a partial handoff with two separate entries sharing a path.
- The integrated slice with tasks 01 and 02 passed 4,320 application tests, with three ignored and zero failures. Strict all-target Clippy with demo capture, formatting, and the repository guards passed. Task 17 covers verification again after the rest of the plan.

- The [priority UX follow-up](2026-12-05-quill-priority-ux-fixes.md#verification-record) records the fixes and current verification for tasks 03, 04, 05, 09, 16, 18, and 20.

- Task 19 reproduced the held drawer covering an opened search result at 800 points. GPUI Kit verified that both click and Enter now enter the destination and that Escape returns to the held drawer. All 82 Search-related tests passed.

- Task 06 verified title-button return focus at 500 and 785 points after pointer Close and Escape over a read-only channel. The editable workspace shortcut returned to the composer and preserved its draft. All 84 Search-related tests passed.

- Task 07 verified the toolbar owns traversal in both workspace styles, both densities, and a read-only channel. Enter and Escape returned focus to history. The measured header bounds stayed the same. All 57 Selection-related tests passed.

- Task 08 verified Tab and Shift+Tab reveal hidden viewer controls before traversal, and that keyboard focus keeps Close visible through the manual idle clock. Pointer canvas activation, Space holds, and foreground toast actions passed. All 229 Viewer-related tests passed.

- Task 23 verified remaining expiry under hover, keyboard retention, and expiry after deactivation. Enter invoked the existing reveal operation for the exact synthetic path. All 73 Toast-related tests passed without an external window.

- Task 10 verified Retry keeps the first Find query, sender, and media criteria after transport refusal or a failed reply. First-page and member retries use fresh request IDs and ignore late replies. The member failure shows Retry without older members. All 12 headless Find tests and 12 driver tests passed.

- Task 11 verified Channels shows no matches for filtered private hits and empty replies, shows loading while a public request is out, and opens a visible public channel with Enter. Enter stayed inert with no result. All 87 Search-related tests passed.

- Task 12 At 600 × 480 in GPUI Kit, arrow keys revealed offscreen hits and wrapped to a visible last hit at 100% and 200%. Enter opened that hit. All 72 Settings-window tests passed.

- Task 13 GPUI Kit verified pending progress, scoped Retry, and the same Photo tile bounds and scroll offset across an older-page failure and a fresh request. All 22 Shared Media tests passed.

- Task 24 Measured every rendered tile in GPUI Kit at Classic 970 and 1240 points and in the 500-point full-width panel. Tiles stayed inside the actual gallery and the prior leading photo survived both resizes. All 23 Shared Media tests passed.

- Task 14 At 200% scale, GPUI Kit traversed both adjacent Calls controls by Tab. Enter on Call again opened the expected local video confirmation; Enter on the conversation opened the expected chat. All 66 Calls and chat list keyboard tests passed.

- Task 26 The 300-point Calls fixture kept a long German status and the duration visible in separate lanes. The footer showed no spinner for an idle cursor, progress for a queued request, and Retry after failure with the existing rows intact. All 45 Calls tests passed.

- Task 21 Both Calls and Contacts resumed after cancelling typed Global Search. Opening Find through its shortcut and closing it with Escape restored history focus in a read-only channel. All 90 Search tests passed.

- Task 25 At 1200 points, GPUI Kit typed a query and clicked the named Work rail item. Search closed, the folder became selected, and the chat and its composer draft survived. All 80 folder tests passed.

- Task 22 GPUI Kit exposed 31,234 on both Archive fallbacks in Day and Night with the rail hidden. The shared muted count role passed compiled contrast checks. Library buttons exported the file, link, and track titles, and a track click opened the expected play intent. All 48 focused tests passed.

- Task 15 GPUI Kit simulated offset grabs in docked Classic and Floating with the rail visible. The width followed the drag delta, clamped at the minimum, and reset on double-click. Changing layouts during a drag cancelled the resize. All 34 matching tests passed.

- Final review. A headless regression caught Search remaining open after opening a detached result. Successful chat and message routing now clears Search and releases the held drawer while keeping the main conversation. The combined Search and chat-window run passed 340 tests.

- Final review. A read-only channel reproduced lost focus after resizing from 1200 to 500 points during Global Search. Escape now restores the Calls tab without focusing it when hidden, and gives focus to the visible history. All 93 Search tests passed.

- Task 17 Final headless app suite passed 4,355 tests with three ignored. The core library passed 8,973 tests with 18 ignored, its additional targets passed, and the headless mini-app shell passed all eight cases. Strict all-target Clippy, formatting, localization, ownership, window scope, and the other repository guards passed. The focused entries above record typing, click, shortcut, and focus behavior, panel width and scroll measurements in Classic and Floating, both densities, and the Day and Night count checks. This pass used headless evidence throughout.
