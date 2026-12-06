# Keep attachment preparation and send recovery with the affected draft

Removing an attachment, closing the Send Box, or changing a send
option retires preparation for the old snapshot. Cleanup matches the
attached copy that was sent, even if the user has attached the same
source again. Partial send recovery shows what was queued and keeps the
remaining items with the originating draft.

Existing dispatch and request ownership stay in the send path. Headless
tests exercise preparation cancellation, option edits, copy identity,
and recovery when the conversation changes.
