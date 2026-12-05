# Quill desktop design system

Quill is a desktop Telegram client for reading, navigating, and composing in a persistent workspace. Optimize for scanning a busy chat list, staying oriented while switching views, and moving between reading and replying by pointer or keyboard. Use native desktop conventions for focus, shortcuts, window chrome, and contextual menus.

## Start here

1. Choose the [layout and density](#layout-and-density) for the surface. Reuse the metrics supplied by the window and the selected appearance settings.
2. Choose [semantic roles](#semantic-roles) and a [component contract](#component-contracts). Compose with pinned GPUI Kit components. Extend an existing role or component if the contract needs to grow.
3. Use the [workspace example](#workspace-example) to check the component in context. Record new evidence with the [verification rules](#verification).

This is the native client specification for macOS, Windows, and Linux. The Rust owners below define the values drawn by the app. Use the [GPUI Kit Design Guides](../.claude/skills/gpui-kit-design-guides/references/design-guides.md) and the APIs in the [pinned workspace manifest](../Cargo.toml) when implementing the contracts. **Current** describes observed implementation. **Rule** directs new work. **Planned** records an outstanding implementation or verification change.

## Resolving trade-offs

1. Keep the current task, navigation context, and input operable. On macOS, preserve familiar window controls, standard shortcuts, and access to commands through the menu bar as applicable. Use a clear window and pane hierarchy at all densities. [Apple HIG · Designing for macOS](https://developer.apple.com/design/human-interface-guidelines/designing-for-macos).
2. When a view becomes crowded, protect readable text, usable targets, and visible keyboard focus first. Reflow or move secondary actions to named, keyboard-reachable overflow. Keep primary actions and scope visible. Use explicit line limits for previews; give titles and important instructions room to grow or a visible way to read the full text. [Apple HIG · Layout](https://developer.apple.com/design/human-interface-guidelines/layout).
3. Use one persistent selection treatment on the navigation item's own surface. Use a separate focus cue to show which item receives keyboard input. In the chat list, moving the keyboard cursor can target another row without opening it. Activation opens the chat. Restore focus after temporarily moving it into a menu or dialog. [GPUI Kit · Interaction states](../.claude/skills/gpui-kit-design-guides/references/design-guides.md#interaction-states) · [Apple HIG · Focus and selection](https://developer.apple.com/design/human-interface-guidelines/focus-and-selection).
4. Let content lead. Separate controls from content with spacing or a restrained surface change. Add translucency to functional chrome where the resolved background stays readable. Use the existing solid fallback when accessibility settings call for it or a busy backdrop defeats legibility. Message content uses its dedicated reading surface. [Apple HIG · Materials](https://developer.apple.com/design/human-interface-guidelines/materials).

**Current.** The folder rail uses a rounded item fill and stronger text for persistent selection. Its keyboard focus uses the shared ring. [Folder rail renderer](../src/ui/folder_tabs.rs).

## Layout and density

**Rule.** Keep folder navigation, open conversation, and inspector distinct. Keep the active chat and its draft while the list filters change. Preserve the existing keyboard route and restore focus when closing a temporary surface. Build Classic and Floating variants through shared chrome and layout metrics.

| Current geometry at 100% interface scale | Classic Standard | Floating Standard | Classic / Floating Compact |
| --- | ---: | ---: | ---: |
| Title bar | 34 | 34 | 26 |
| Icon-only control | 32 | 32 | 24 |
| Base two-line chat row | 64 | 72 | 40 |
| Chat avatar | 46 | 54 | 32 |
| Row horizontal inset / avatar-to-text gap | 8 / 12 | 8 / 12 | 4 / 8 |
| Sidebar inset / gap | 12 / 8 | 12 / 8 | 8 / 4 |
| Header horizontal / vertical inset | 16 / 8 | 16 / 8 | 12 / 4 |
| Composer vertical inset / control gap | 12 / 8 | 12 / 8 | 4 / 4 |
| Sidebar search field | 40 | 44 | 32 |
| Pinned message bar | 36 | 36 | 32 |

Values are logical pixels from [density.rs](../src/density.rs). The [chat list sizing code](../src/chatlist_style.rs) adds space for preview lines and folder tags. Use the same sizing owner for virtual-list estimates and rendered rows. Preserve alignment and keyboard affordances in Compact.

**Current.** Classic uses adjoining panes and a history backdrop. Its normal reading column is centered at up to 760 points, with the composer controls aligned to its inset and the chrome spanning the pane. Narrow panes use the available width. Adaptive placement uses the measured Classic pane before applying the normal column cap and activates at 880 points when enabled. Floating uses cards with a 16-point gutter, an 8-point bar gap, and a conversation column capped at 696 points. Floating uses one-column Classic chrome at widths up to 600, a chat-list drawer from above 600 through 925, and a docked list above 925. At drawer widths, Chats opens and focuses the list. Close, Escape and the backdrop dismiss it. Returning from the drawer restores focus to Chats; opening a chat focuses its composer when available. Classic fits panes using the room available after the rail and inspector. The shell's window minimum width is 380. Read the actual effective layout from [shell layout](../src/ui/shell_layout/mod.rs), [layout_style.rs](../src/layout_style.rs), and [chrome helpers](../src/ui/chrome/mod.rs).

**Rule.** Separate panes with spacing, a shared edge, or a surface change. Use the edge and radius chosen by [chrome frames](../src/ui/chrome/frames.rs), and use one overlay owner per surface. Respect both high contrast and reduced transparency. Use the shared component's spacing first. Existing 2-, 4-, 8-, 12-, and 16-point gaps serve icon, control, and pane relationships. Use the density metrics for chat-specific exceptions. Check logical width at 150% and 200% interface scale with long labels. Keep essential controls operable when the user increases scale.

## Semantic roles

Use the resolved GPUI Kit theme and the corresponding Quill roles. [Palette mapping](../src/ui/app_theme/kit_colors.rs) applies app themes to the kit, and [chat_theme.rs](../src/ui/chat_theme.rs) exposes chat-specific roles. Read the live foreground and its actual surface together for light, dark, high contrast, and custom themes.

| Role | Current source and consumer | Rule |
| --- | --- | --- |
| Canvas and chat surfaces | Kit `background`, Quill canvas and bubble roles, [bubble_theme.rs](../src/ui/bubble_theme.rs), and [chrome frames](../src/ui/chrome/frames.rs) | Keep body text legible over its effective surface. Keep wallpaper behind the reading area or cards according to the layout. |
| Sidebar and controls | Kit `sidebar`, `input`, surface and popover roles through [palette mapping](../src/ui/app_theme/kit_colors.rs) | Use the kit variant for rest, hover, pressed, disabled, and open states. A temporary overlay needs its own readable surface above the backdrop. |
| Text and status | Kit `foreground` and `muted_foreground`, plus Quill `text_primary`, `text_muted`, success, warning, and danger | Keep conversation text, row titles, and action labels primary. Use secondary text for timestamps and previews. Treat status that changes what someone can do, such as failure or blocked send, as essential. Keep it legible even when its layout is compact. |
| Edges and elevation | Kit `border`, Quill `border`, and [chrome resolution](../src/layout_style.rs) | Use a quiet shared edge in Classic and the card surface and gutter in Floating. Give the navigation fill a gentle step from a matching canvas. Use a close shadow for steady cards and stronger elevation for the drawer. Apply the existing hairline fallback on low-contrast cards. Keep the stronger overlay edge for cases where it identifies a control or surface. |
| Focus and selection | Kit `ring`, [pressable.rs](../src/ui/pressable.rs), and [row_ink.rs](../src/ui/chat_row/row_ink.rs) | Keep keyboard focus visible with the existing inset ring. Preserve distinct treatments for the open chat, a focused row, and checked rows. |
| Accent, unread and danger | Quill `accent_strong`, `text_on_fill`, muted badge roles, and kit danger pairs in [palette mapping](../src/ui/app_theme/kit_colors.rs) | Give a counted unread state a number, and a manually marked state a distinct dot with an accessible name. Use accent for selection and interactive emphasis. Use a named destructive action and explain its consequence when confirmation is needed. |
| Overlay material and motion | [glass.rs](../src/glass.rs), [glass UI](../src/ui/glass/mod.rs), and [chrome helpers](../src/ui/chrome/mod.rs) | Glass resolves to solid with Reduce Transparency, high contrast, or the existing power rules. Reduced Motion uses still glass and suppresses movement where the owning transition supports it. New transitions must preserve destination and focus with motion reduced or disabled. |

### Typography and icons

- **Current.** The interface uses the theme's platform font unless an installed user-selected font resolves. The base rem is 16 logical pixels. Appearance separately controls interface scale and message text size, with message text defaulting to 14 and ranging from 12 to 20. [Appearance](../src/ui/appearance/mod.rs), [font resolution](../src/ui/appearance_power.rs), [preference ranges](../src/settings/appearance.rs).
- **Rule.** Use the kit body scale for interaction labels. Give chat and section titles semibold weight. Use regular-weight secondary text for previews and timestamps. In bounded rows, use ellipsis after reserving space for the title. Keep the full name available in the open chat and to assistive technology. Wrap instructions and errors. Use the platform font fallback and test a longer translation and right-to-left text direction. Keep the user's message text size independent of interface density.
- **Current.** Folder and group actions use the kit's icon set. Folder glyphs map to known kit icons in [folder_glyphs.rs](../src/ui/folder_glyphs.rs). **Rule.** Keep optical size consistent within each toolbar. Use a named button and a tooltip when the icon carries the action alone. Provide text for scope changes and ambiguous commands.
- **Rule.** At intended size, require 4.5:1 for small essential text and 3:1 against adjacent colors for app-drawn graphics needed to identify a control or its state. Measure composited foreground and background, including hover and selected states where they change the pairing. Verify badge and sender-name pairs under [DS-02](superpowers/plans/2026-12-04-quill-ux-design-system.md#ds-02--make-essential-text-and-indicators-readable--p1). [Apple HIG · Accessibility](https://developer.apple.com/design/human-interface-guidelines/accessibility) · [W3C · Non-text Contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html).

| Contrast check | Measured states | Headless result |
| --- | --- | --- |
| Unread counters and manual unread dot | Built-in palettes and accent variants, high-contrast and custom samples. Chat at rest, selected Classic and Floating, folder at rest and selected. | Count text ≥ 4.5:1 and the identifying edge ≥ 3:1 after compositing. Muted chat counts use an outline on the row surface. Other counts and manual unread dots use their fill. Chat and folder counters share [badge colors](../src/ui/chat_row/row_ink.rs). |
| Sender names | Light, dark, high-contrast and custom bubble and quote fills. | Text ≥ 4.5:1. [Text color resolution](../src/ui/chat_theme.rs) preserves readable colors. A [quote](../src/ui/bubble_header.rs) retains the peer accent for its border and tint. Names over a message gradient use a solid local fill. |

Check arbitrary wallpapers behind plain messages, glass reflections, and transitional frames during visual verification. The tests measure settled colors on the documented surfaces.


## Component contracts

| Family and current owner | Anatomy and variants | Interaction and content rules |
| --- | --- | --- |
| Folder item. [folder_tabs.rs](../src/ui/folder_tabs.rs) | Icon and label as the current view permits, optional unread count, selection mark, and scope-aware tooltip. Top strip and leading rail use the same folder/filter IDs. | Preserve the user folder name. Label the built-in Unread filter and name its scope for assistive technology. Keep pointer and keyboard activation, focus, and drag rules usable. |
| Chat row and Archive. [chat_row](../src/ui/chat_row/mod.rs), [archive_row.rs](../src/ui/archive_row.rs) | Align titles and previews after the avatar. Put identity badges by the title and time plus active send status at the trailing edge. Keep routine receipts, attention, and unread counts in the trailing preview lane. Keep the security lock visible for secret chats. Archive has row and collapsed variants. | Let the title use the space left by the stamp and identity badges. Keep metadata from overlapping the preview. Expose peer type, mute state, counts, and mentions in the row's accessible description, and keep keyboard cursor separate from the opened chat. The visible rail owns Archive and its unread count. When the rail is unavailable, use the unfiltered list's Archive row or collapsed control where enabled. Keep archive preferences and the main-menu route. |
| Conversation header and pinned message. [header_view.rs](../src/ui/conversation/header_view.rs), [pin renderer](../src/ui/message_actions/unpin_from_banner.rs) | Chat identity and status lead. Actions trail. The pin offers a one-line preview, jump, and list access. The multi-pin control shows its count. Classic uses a solid pin band slightly separated from the header. In Floating the pin and header share a surface and edge. Header and composer belong to their chrome frames. | Order header actions as Find, applicable call actions, Info, and More. Info announces its expanded state and restores focus on dismissal. Keep the title as an inspector shortcut, and include the full chat title in its accessible name even when it truncates. Use More for the equivalent inspector action when the toolbar has no Info control. Keep pin jump and list access distinct and labeled. Cap the expanded list, including its controls, at 40% of the unobstructed history viewport. Give it its own scroll area and a visible Close. Keep bulk removal in the list menu with confirmation. Dismiss the expanded list when search opens and retain the selected pin and reading position. |
| Search. [chat_search_bar.rs](../src/ui/search_ui/chat_search_bar.rs), [search UI](../src/ui/search_ui/mod.rs) | Field, scope, result state, clear/close, and result navigation. Global and conversation search have separate scopes. | Model typing, loading, empty results, result selection, and dismissal. Use one Close inside the conversation search. Escape dismisses a nested sender chooser or results before closing search. Restore focus to the Find button when it opened the search and to the composer after the shortcut. Label the global field Search chats and messages and use the title-bar fallback when the field is unavailable. Use Find in chat in the conversation header. Keep Chats and Channels beside the category menu, and show the active community in its selector. |
| Action menu. [context menu keys](../src/ui/context_menu_keys.rs), [menu chrome](../src/ui/chrome/menu_shape.rs) | A named action per row, optional icon, optional submenu or keyboard hint. Menu surface sits above the triggering control. | Keep disclosure, disabled states, hover, and keyboard focus distinct. Preserve the target and return focus on Escape. Group conversation actions first, organization and window commands next, and management and safety actions last. Use separators that arrow navigation skips. Use an ellipsis when the action requires more input. Keep the existing confirmations for destructive commands. |
| Group Info actions. [group and channel panels](../src/ui/group_panels/user_info_panel.rs), [profile action row](../src/ui/profile_panels/action_row.rs) | Named actions on an inspector surface, with role-dependent membership and permissions. | Measure localized action labels at the rendered font and panel width. Move actions that cannot fit into More and preserve their capability checks. Offer Manage in one place. Give media and members their own headings and reserve space for member names before role badges. |
| Composer. [composer_ui](../src/ui/composer_ui/mod.rs), [bar chrome](../src/ui/chrome/bars.rs) | Input, attachment and auxiliary controls, send/record, and contextual reply or edit surfaces. Density controls the bar's geometry. | Preserve the draft and the scope of the action. Keep editable focus, caret, multiline input, disabled/read-only state, and the current keyboard dispatch usable at minimum width. |
| Appearance. [Settings page](../src/ui/settings_window/pages.rs), [layout picker](../src/ui/appearance/layout_row.rs), [density](../src/ui/appearance/density.rs) | Layout choices, density switch and interface scale form the first group. Themes, type controls, and wallpapers have distinct sections. | Show the current density beside its switch. Keep the Classic layout and Classic theme distinguishable by their own sections. Keep searchable controls linked to the same destinations after reordering. |
| Bulk message selection. [Selection bar](../src/ui/selection_bar.rs), [confirmation](../src/ui/selection_mode.rs) | One count, concise available actions, and a separate Delete action. | Expose the count as status. Keep permissions and the selected targets intact while the confirmation is open. Give the final Delete action a danger treatment. |
| Status and recovery. [status_toast.rs](../src/ui/app_render/status_toast.rs), [send_prep.rs](../src/ui/send_prep.rs) | Status text, a note for transient feedback, and an item or draft when recovery belongs to it. | Keep error copy specific to the affected operation. Preserve the content and focus needed to recover. Preparation failures and local partial sends keep recovery adjacent to the draft or attachment tray. Retry uses the original destination and only the handoffs that remain. A confirmed message failure keeps its eligible Resend action on that message. |

## Workspace example

Start with the regular signed-in chat workspace and the shared theme roles, density metrics, folder controls, chat rows, conversation frames and composer. The quiet case has a short chat list, one open conversation and an empty composer. The busy case adds **North Pier / Operations and Dispatch**, a muted **Ремонт и обслуживание оборудования** with **31K** unread, a custom **Unread** folder, eight pins in a group, and a typed draft. Use synthetic data in both cases.

| Window | Composition |
| --- | --- |
| 1200 × 800, Classic or Floating | Keep folder navigation, chat list, conversation header, pin, history and input in that reading order. Classic uses adjoining surfaces. Floating uses the shared card edge, gutters and pill lanes. Chat titles align after their avatars. The time and unread count remain easy to scan alongside a long title or preview. |
| 800 × 700, Floating | The list opens as a drawer over the conversation. Chats receives the returning focus when the drawer closes. A chat picked in the drawer opens with composer focus when available. The draft and dock setting keep their existing owners. |
| 380 × 480, single column | Back returns to the list. Global Search has a named fallback when the list is hidden. The conversation and composer use the available column width. |
| Wide Classic with the inspector | The history and composer align within the remaining pane. Its usual reading column stops at 760 points. The 880-point Adaptive threshold uses the actual pane width when enabled. |

For the busy interaction state, keep the group open while switching to a folder that excludes it. Reopen All, expand the pinned list, and select Find in chat. Search closes the list and retains the active pin and the reading position. Escape closes the nested surface first and returns focus to the relevant disclosure. The documented palette, control spacing and focus roles apply through each step.

| Evidence | Verified behavior |
| --- | --- |
| [Navigation microplans](superpowers/plans/2026-12-04-quill-ux-navigation.md) | Draft and history survive filtering. Built-in Unread and the custom folder are distinguishable. At 240 and 300 logical points, both densities preserve aligned chat titles and trailing metadata. The Floating drawer routes pointer, shortcut and Escape with the same breakpoints at 100% and 150%. |
| [Pins and search microplans](superpowers/plans/2026-12-04-quill-ux-pins-search.md) | Both densities keep the pin preview to one line. Eight pins stay in a bounded list. Headless clicks and keys exercise pin jump, search scope, category selection, and the focus and account handoff. |
| [Desktop shell microplans](superpowers/plans/2026-12-04-quill-ux-desktop-shell.md) | Long localized inspector actions remain reachable through More at 150%. Chat menu arrows skip dividers; Escape keeps the conversation open and returns focus. Classic holds its history anchor and draft across resize and inspector changes. |
| [Appearance and contrast microplans](superpowers/plans/2026-12-04-quill-ux-design-system.md) | Measured unread and sender colors meet the documented targets on the tested surfaces. Settings search highlights the right controls after reordering, including the narrow 150% fixture with longer German text. |

Native macOS evidence is part of [QA-03](superpowers/plans/2026-12-04-quill-ux-verification.md). That gate covers rendered materials and busy wallpapers, workspaces with increased interface scale, and any approved keyboard or accessibility observations made in the real window. The contrast table records the settled surfaces measured so far.

## Verification

1. Use [project rules](../AGENTS.md) and GPUI Kit headless tests for pointer input, typing, shortcuts, focus, selection, and layout bounds. Use the existing fixture infrastructure and deterministic clocks.
2. Record the layout, density, theme, logical width, scale, and data conditions that affect the result. Distinguish a measured pair from a proposed value. Verify keyboard activation, text fit, translated labels, and return focus. Check the accessibility role, name, and state in headless tests. Confirm VoiceOver, Full Keyboard Access, and native material separately when evaluating macOS behavior.
3. Ask before opening a real Quill window for screenshots, including the offline demos. Use a build from the reviewed revision and record visual findings separately from headless behavior.
4. Update the shared role or component contract and its example in the same change when the shared API or pattern changes. Keep measured values linked to their owning code.

[Verification matrix](superpowers/plans/2026-12-04-quill-ux-verification.md)
