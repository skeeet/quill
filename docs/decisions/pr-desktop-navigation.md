# Make desktop navigation, Search and conversation chrome predictable

Classic aligns conversation history with the composer and keeps upstream's
animated folder underline. Floating reveals its conversation list through
a keyboard-owned drawer, fits the inspector beside the chat when space
allows, and restores focus after closing Search or selecting a destination.
Compact rows retain chat identity, readable counts, and distinguishable
Unread and Archive controls.

Global Search keeps scope and categories visible, gives Escape to the
foreground surface, and settles after an inline or detached destination.
In-chat Find takes precedence over pinned previews, keeps results within
the conversation, and offers retry after a failed query. The pinned panel
occupies a bounded space. Conversation info and selection each have a
single clear owner. Settings keeps its sidebar, search results, and
visible focus in sync.

The UI changes reuse existing layout, palette, and selector semantics.
Shared Search and drawer behavior requires changes at the two existing
window and screen state owners. Headless tests cover the three layouts,
folder navigation, panel bounds, focus, and large interface scales.
