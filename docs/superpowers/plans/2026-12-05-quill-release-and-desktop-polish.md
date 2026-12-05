# Desktop polish

Make navigation and reading surfaces easier to distinguish, keep dense lists scannable, and protect keyboard and accessibility behavior at larger scales. Use [the design system](../../design-system.md) and the [previous verification matrix](2026-12-04-quill-ux-verification.md).

## Evidence and order

The previous signed Debug build captured four synthetic dark workspaces at 1200 × 800 points before native capture stopped at the user's request. Classic shows its navigational border but the pin band has nearly the same tone as the header. Floating uses a very low-contrast outer edge on the docked list and a strong accent fill for the active chat. Compact preserves more rows but puts type, mute, and unread marks into the same narrow visual lane. Navigation and pinned/search flows are checked through GPUI Kit headless windows from here.

Startup investigation found the existing no-credentials development preview. The user chose to keep startup behavior and supply credentials later. No release startup changes are in scope.

### V1 · Pane boundaries and materials

- [x] Separate the live navigation frame from the history canvas with a restrained semantic surface and usable edge. Keep Classic's shared boundary and Floating's docked card distinct. Keep strong elevation on transient navigation.
- [x] Reduce elevation and hidden decorative layers for steady header and composer chrome. Use a single material for Floating's header and pinned preview, and a solid legible surface for Classic's pin. Reuse current material resolution for high contrast and Reduce Transparency.
- [x] Check the shared resolver in light and dark, with bright and dark backdrop samples and solid fallback. Verify the existing pin, drawer, and composer layout geometry and update the relevant design-system contracts.

Passed 28 focused headless tests covering navigation colors, pin geometry and contrast, card and drawer layout, glass recipes, and the simulated solid accessibility fallback. Native wallpaper compositing was outside the headless pass.

### V2 · Dense chat-list hierarchy

- [x] Keep titles and the open chat above routine metadata. Remove routine channel, group, bot, and mute glyphs from the preview lane in Standard and Compact. Keep the security lock for secret chats, and keep peer type and mute in the accessible description and applicable actions. Reserve space for the count. Lower emphasis for muted unread counts with a quiet surface and a readable outline while leaving active counts filled.
- [x] Check the rendered status/metadata geometry and selection semantics at narrow sidebar widths with mixed scripts and a 31K count. Maintain at least 4.5:1 for counter labels and 3:1 for the identifying outline or fill in supported palettes, including selected rows.
- [x] Preserve muted, unread, mention, and manual-mark meaning in names or descriptions. Keep visible keyboard focus separate from open chat selection. Record tested states in the design system.

Passed 30 focused headless tests. The 31K row has one count and no peer-type or mute glyph in its metadata lane at 240 and 300 points, in both layouts and densities. The accessible row gives channel type, mute state and the full count. The outline and text meet their contrast targets over the tested surfaces.

### A1 · Accessibility at larger scale

- [x] Extend the dense headless case to 200% in both layouts and densities. Measure essential controls, header overflow, pin/list handoff, and composer bounds. Check keyboard routes after the shell collapses as space narrows.
- [x] Inspect the exported accessibility roles, names, expanded state, and focus on the real GPUI views through the headless test seam. Fix any gaps this reproduces and add a regression that covers the affected path.
- [x] Record the boundary of the evidence. VoiceOver is deferred to a separate pass at the user's request. Native Full Keyboard Access and rendered wallpaper materials remain outside this headless pass.

Passed 26 focused tests. The dense workspace exports the full conversation name at the narrow width, where the visible title can truncate. At 200%, in both layouts and densities, the test covers drawer and single-column routes, bounds of header and composer controls, pin-to-search handoff, and the focused node after Escape as exported by GPUI.

Run focused tests after each implementation, then integrate each verified slice into local main. Run the complete headless suite, strict Clippy and project guards before packaging. Preserve the build logs and four approved baseline screenshots outside tracked source.

## Integrated verification

- Revision `e7746ac28857` passed **4,301** headless tests, with zero failures and three existing ignored cases. Strict Clippy, formatting, localization and Quill's state, scope, layout and file-size checks passed.
- Reproduce the surface pass with `kit_colors`, `classic_pin_keeps`, `cards_tests`, `landing::tests` and `glass::recipes`. Reproduce row width and contrast with `dense_chat_rows_reserve`, `row_ink` and `chat_list_keys`. Reproduce the 200% pass with `scaled_dense_workspace`, `interface_zoom::tests`, `chat_search_list_tests` and `app_shortcuts_tests`. Use the locked Quill binary test build with `demo-capture`.
- The four baseline captures are from `101da71c8e5a`. Implementation verification after those captures was headless. Startup behavior remains at the previous revision.
- The local Apple silicon Release and Debug bundles are under `dist/macos/e7746ac28857/`. Build and package logs are alongside them. Both passed strict signature, bundle dependency, QR and bundled-library checks, and the Debug dSYM matches the executable. Both use ad-hoc signing and leave the Telegram API configuration to the user.
