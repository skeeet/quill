# Design system and Appearance implementation microplans

> **For agentic workers:** Use `superpowers:executing-plans` or, when delegation is authorized, `superpowers:subagent-driven-development`. Apply the installed `use-design-system` skill.

**Goal** — Give native Quill UI one maintained design reference and make its major appearance choices easy to find.

**Architecture** — The project Markdown file describes the actual GPUI Kit contracts and points to Rust definitions. It uses roles and repeatable patterns across layouts, densities, and themes. Production values remain in their existing code owners.

**Tech stack** — Markdown, GPUI Kit theme and component APIs, Quill theme/density/chrome code. **Spec** — [Master plan](2026-12-04-quill-desktop-ux.md), including global constraints and verification.

### DS-01 · Publish the project design system and register it in AGENTS.md · Foundation

**Depends on** — None. Can proceed alongside NAV-01 and NAV-02. **Create** — `docs/design-system.md`. **Modify** — [AGENTS.md](../../../AGENTS.md). **Inventory** — [chat theme roles](../../../src/ui/chat_theme.rs), [density metrics](../../../src/density.rs), [layout styles](../../../src/layout_style.rs), [chrome helpers](../../../src/ui/chrome/mod.rs), and the [vendored GPUI Kit Design Guides](../../../.claude/skills/gpui-kit-design-guides/references/design-guides.md).

- [x] Write the scope and a Start Here index. Cover Quill's native desktop workspace, pointer and keyboard use, the four Classic/Floating × Standard/Compact combinations, light/dark/high-contrast/custom themes, and reduced transparency and motion behavior or relevant open gaps. Distinguish observed code values, accepted design rules, and proposals still awaiting validation.
- [x] Record semantic roles for canvas, sidebar, controls, text, borders, focus, selection, unread, accent, danger, and overlay material. Record type roles and their fallback/wrapping, spacing, density, control sizes, icons, radius, elevation, motion, and responsive rules. For each role name its code source and consumer. Use a table of references when the framework supplies existing tokens. A new value belongs in its code owner, with documentation of its role.
- [x] Define the first reusable contracts for a folder item, chat row/Archive entry, chat header and pin, search bar, action menu, Group Info action row, composer and status/retry. Include anatomy, variants, token bindings, adaptive behavior, labeling, and relevant rest, hover, pressed, selected, focused, disabled, expanded, loading, empty and error states. Keep the initial scope to these families.
- [x] Document a representative workspace composed from the chat list, header, pinned row and composer. Use synthetic long names and a large count. Mark which parts have existing implementation references, which are proposals, and what still needs headless or visual verification. NAV-03 and CONV-01 implement the first reference patterns.
- [x] Add to the UI/UX section of `AGENTS.md`: `Before designing, implementing, or reviewing Quill UI, read and apply docs/design-system.md. Use its existing tokens, components, and interaction patterns. Update the design system when adding or changing a shared UI pattern.` Make `docs/design-system.md` a relative Markdown link. Retain the globally installed skills list and the headless and screenshot rules.
- [x] Verify all canonical links from the repository root. Check that an implementer can find a source role, choose a reusable component, and locate its state and adaptation rules. Publish the file and the `AGENTS.md` link together.

**Result** — [Quill desktop design system](../../design-system.md) is the project reference, linked from AGENTS.md. It covers the current native controls, shared roles, and proposed refinements. Verified 47 source and pattern links and the AGENTS.md entry. The composed workspace is documented and its geometry checks remain with the relevant implementation slices.

### DS-02 · Make essential text and indicators readable · P1

**Depends on** — DS-01. Coordinate with NAV-03's use of the row ink roles. **Code** — [chat_theme.rs](../../../src/ui/chat_theme.rs), [row_ink.rs](../../../src/ui/chat_row/row_ink.rs), [with_call_badge.rs](../../../src/ui/chat_row/with_call_badge.rs), [folder_tabs.rs](../../../src/ui/folder_tabs.rs), and [bubble_header.rs](../../../src/ui/bubble_header.rs).

- [x] Extend [row_ink_tests.rs](../../../src/ui/chat_row/row_ink_tests.rs) with `muted_unread_count_meets_text_contrast_on_list_surfaces` and cover both muted chat and folder badge consumers. Add `sender_label_meets_text_contrast_on_bubble_surface` near the name-color consumer. Compute resolved foreground/background contrast after alpha composition. Cover default light/dark, selected/unselected, high contrast, and a custom palette that would otherwise fail. Targets are 4.5:1 for the small essential text in this scope and 3:1 for graphical focus or state indicators where the indicator carries the distinction.
- [x] Run `cargo test --features demo-capture --locked --bin quill meets_text_contrast`. Capture failed pairs and effective surfaces.
- [x] Choose semantic muted-badge fill/text pairs once for chat and folder surfaces. Resolve sender labels against the actual bubble or quote fill while preserving the peer color as a supporting accent where necessary. Preserve readable palette overrides and the user's theme identity. Use the app's existing theme and contrast helpers. Keep readable text or shape cues for states that currently rely on color.
- [x] Re-run the focused filter and `row_ink`. Enter tested pairs, theme, state, target, result, and source in the design system. Use approved screenshot checks for visual separation and wallpaper readability. Record any unmeasured surface explicitly.

**Result** — Quill Light muted counts measured 2.46:1 at rest and 3.55:1 on a selected Floating chat. The incoming sender samples measured 2.62:1 in light and 3.07:1 in dark. The shared badge pair now meets 4.5:1 for text and 3:1 for its fill on the tested list surfaces. Sender text meets 4.5:1 on tested bubble and quote fills. The rendered wallpaper comparison is scheduled in QA-03. All 27 targeted contrast, folder, forward-line, and history landing checks passed.

### DS-03 · Put everyday appearance controls first · P2

**Depends on** — DS-01. **Code** — [Appearance page composition](../../../src/ui/settings_window/pages.rs), [layout picker](../../../src/ui/appearance/layout_row.rs), and [density control](../../../src/ui/appearance/density.rs). Extend [Settings arrival tests](../../../src/ui/settings_window/arrival_tests.rs).

- [x] Add `appearance_surfaces_layout_density_and_interface_scale_before_wallpapers` to check the initial accessible order and visible bounds at a comfortable size. Add `appearance_search_still_reveals_compact_and_layout` to exercise query → Enter → target highlight at standard width and at narrow width with 150% interface scale.
- [x] Run `cargo test --features demo-capture --locked --bin quill appearance_surfaces_layout_density` and `cargo test --features demo-capture --locked --bin quill appearance_search_still_reveals`. Record the current ordering and preserve passing search behavior.
- [x] Place a Layout and density group at the top of Appearance. Order its controls Layout, Density, Interface scale. Keep Standard/Compact as explicit alternatives or show the active value clearly if retaining the existing immediate switch. Give Theme its own group and keep the Classic theme name distinct by context from the Classic layout. Keep message text size grouped with type controls, preserve searchable destinations and preference serialization.
- [x] Re-run the focused filters, `settings_window::arrival_tests`, `ui::appearance::density::tests`, and `ui::appearance::layout_row::tests`. Check wrapping, visible selection, and right-edge control clearance with a longer locale. Verify that entering via search still reveals and highlights the correct control.

**Result** — Appearance previously put wallpapers ahead of scale, layout, and density. The first group now contains Layout, Density, and Interface scale in that order. The switch displays Standard or Compact. Themes and type controls each keep their own space. Headless search typed Compact mode and Layout, pressed Enter, and verified that the corresponding controls were highlighted, including at narrow width and 150%. Existing preference serialization and all searchable destinations passed their regression checks.

### DS-04 · Close the reference patterns and the maintenance loop · P2

**Depends on** — DS-01, DS-02 and the changes whose design contracts it publishes, especially NAV-03 and CONV-01. **Modify** — `docs/design-system.md` alongside those changes.

- [x] Replace proposed statements with the actual shipped component and token references as each slice lands. Document the desktop workspace as a composed example using the implemented chat list, conversation chrome and composer. Include default and constrained width, quiet and busy data, and at least one key interaction state.
- [x] Confirm the reference pattern reuses documented roles and components and works without making a second palette, density scale, or focus style. Put an exception by its source with a concrete reason if the shared contract needs to grow.
- [x] Record evidence and remaining gaps for keyboard behavior, contrast, localization, scaling, and macOS appearance. Use verified headless tests and approved captures. Link the evidence according to QA-03. Add a brief maintenance rule to the design-system file: update shared contracts and examples in the same change as their implementation.

**Result** — The design system now describes quiet and busy versions of the same workspace, including the drawer, single column, wide Classic and the transition from pinned messages to search. Each example uses the existing theme, density and focus roles. Shipped component contracts link to source and measured behavior. Native materials, wallpapers and other macOS capture evidence remain in QA-03.
