# Release startup and desktop polish

Keep production launch on the real connection path, make navigation and reading surfaces easier to distinguish, and protect keyboard and accessibility behavior at larger scales. Use [the design system](../../design-system.md) and the [previous verification matrix](2026-12-04-quill-ux-verification.md).

## Evidence and order

The previous signed Debug build captured four synthetic dark workspaces at 1200 × 800 points before native capture stopped at the user's request. Classic shows its navigational border but the pin band has nearly the same tone as the header. Floating uses a very low-contrast outer edge on the docked list and a strong accent fill for the active chat. Compact preserves more rows but puts type, mute, and unread marks into the same narrow visual lane. Full Navigation and pinned/search flows will be checked through GPUI Kit headless windows from here.

Startup inspection found two independent demo-like paths in the shipped executable: the full-window first-run video can start from unfinished onboarding, and a failed credential gate can select a synthetic workspace. The previous Release reports embedded credentials, so the synthetic fallback is not evidence that it caused the user's particular launch. The screenshot CLI was also accepted by builds without the capture feature. Close these production paths before the visual refinements.

### R1 · Production startup

- [ ] Gate the automatic full-window introduction to local development. Preserve explicit replay and genuine connection/sign-in, including a fresh profile. Cover the startup policy for production, development, screenshot fixtures, and missing credentials without opening an OS window.
- [ ] Keep missing-credential status on the real connection surface in production. Display the actual error as text and suppress credential-dependent controls. Keep the developer demo available in a development build. Run the full startup blocker matrix against the headless window.
- [ ] Require a development build or explicit capture feature for the screenshot CLI. Check the packaged Release rejects the fixture arguments before creating any window. Keep the Debug parser and fixture registry working.
- [ ] Compile both profiles from the integrated checkout and verify both macOS packages. Confirm the existing install and its settings stay in place.

### V1 · Pane boundaries and materials

- [ ] Separate the live navigation frame from the history canvas with a restrained semantic surface and usable edge. Keep Classic's shared boundary and Floating's docked card distinct. Keep strong elevation on transient navigation.
- [ ] Reduce elevation and hidden decorative layers for steady header and composer chrome. Use a single material for Floating's header and pinned preview, and a solid legible surface for Classic's pin. Reuse current material resolution for high contrast and Reduce Transparency.
- [ ] Check the shared resolver in light and dark, with bright and dark backdrop samples and solid fallback. Verify the existing pin, drawer, and composer layout geometry and update the relevant design-system contracts.

### V2 · Dense chat-list hierarchy

- [ ] Keep titles and the open chat above routine metadata. Reserve the count lane in Standard and Compact. Lower emphasis for muted unread counts with a quiet surface and a readable outline while leaving active counts filled.
- [ ] Check the rendered status/metadata geometry and selection semantics at narrow sidebar widths with mixed scripts and a 31K count. Maintain at least 4.5:1 for counter labels and 3:1 for the identifying outline or fill in supported palettes, including selected rows.
- [ ] Preserve muted, unread, mention, and manual-mark meaning in names or descriptions. Keep visible keyboard focus separate from open chat selection. Record tested states in the design system.

### A1 · Accessibility at larger scale

- [ ] Extend the dense headless case to 200% in both layouts and densities. Measure essential controls, header overflow, pin/list handoff, and composer bounds. Check keyboard routes after the shell collapses as space narrows.
- [ ] Inspect the exported accessibility roles, names, expanded state, and focus on the real GPUI views through the headless test seam. Fix any gaps this reproduces and add a regression that covers the affected path.
- [ ] Record the boundary of the evidence. VoiceOver speech, system Full Keyboard Access, and native material compositing require a later authorized macOS session. Keep further verification headless during this round.

Run focused tests after each implementation, then integrate each verified slice into local main. Run the complete headless suite, strict Clippy and project guards before packaging. Preserve the build logs and four approved baseline screenshots outside tracked source.
