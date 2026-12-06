//! Sending photos, videos and round videos without waiting for ffmpeg.
//!
//! A media send reads its files first: `ffprobe` for a video's length and
//! size, `ffmpeg` to scale a large photo down. That used to run on the UI
//! thread inside the send, one process per file. Now Send hands the
//! snapshots to the background executor and returns: the tray and the text
//! stay where they are, marked as preparing (derived from
//! [`SendPrepState`], never from a flag the screen keeps), and the send goes
//! out when the files are ready, to the chat and account Send was tapped in,
//! whichever chat is open by then, also when the window it was tapped in has
//! closed or another account is on screen (it goes through that account's
//! client then). A slot has at most one send in flight, in any window: a
//! Send tapped in the same chat meanwhile is refused with the "Preparing the
//! files" note (it does not queue), so the messages keep their order. The
//! jobs are the app's (`ComposerSends::prep`), so their numbers are unique.
//!
//! A failed or timed out preparation stays with the draft and preserves the
//! tray and reply for a retry. After a
//! successful send only what Send took is cleared: text typed or files
//! added meanwhile stay. When the driver refuses a later message after
//! earlier ones went out, exactly the snapshots that went out are cleared
//! (their files from the tray, their text from the draft), the remainder
//! stays with the draft and its recovery controls.
#![deny(clippy::indexing_slicing)]

use super::app::QuillApp;
use super::composer_sends::SendSlot;
use super::composer_state::DraftClear;
use super::send_recovery::{BatchHandoff, RetryPhase, SendBatch, SendFailure};
use super::status_note::StatusNote;
use super::user_error::user_error;
use gpui_kit::*;
use quill::composer::{
    AttachmentId, ComposerAttachment, ComposerSnapshot, PrepareError, PreparedMedia,
};
use quill::connect::{ConnectSendError, SendPlace};
use quill::ids::{AccountKey, ChatId, RequestId};
use quill::lang::{keys, tr, tr_with};
use quill::text_split::SplitText;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

/// In-flight preparation and recoverable failures share the draft's slot.
#[derive(Default)]
pub(crate) struct SendPrepState {
    next_id: u64,
    stages: HashMap<SendSlot, SendStage>,
}

enum SendStage {
    Preparing(RequestId),
    Failed(Box<SendFailure>),
}

impl SendPrepState {
    fn next_id(&mut self) -> RequestId {
        self.next_id = self.next_id.wrapping_add(1);
        RequestId(self.next_id)
    }

    /// One preparation at a time. An explicit new send replaces an old failure.
    pub(super) fn begin(&mut self, slot: SendSlot) -> Option<RequestId> {
        if self.is_preparing(&slot) {
            return None;
        }
        let id = self.next_id();
        self.stages.insert(slot, SendStage::Preparing(id));
        Some(id)
    }

    /// Finish only the preparation that asked. A removed account has no job.
    #[cfg(test)]
    pub(super) fn finish(&mut self, id: RequestId) -> Option<SendSlot> {
        let slot = self.stages.iter().find_map(|(slot, stage)| {
            matches!(stage, SendStage::Preparing(asked) if *asked == id).then(|| slot.clone())
        })?;
        self.stages.remove(&slot);
        Some(slot)
    }

    fn finish_for(&mut self, slot: &SendSlot, id: RequestId) -> bool {
        if !matches!(self.stages.get(slot), Some(SendStage::Preparing(asked)) if *asked == id) {
            return false;
        }
        self.stages.remove(slot);
        true
    }

    pub(super) fn is_preparing(&self, slot: &SendSlot) -> bool {
        matches!(self.stages.get(slot), Some(SendStage::Preparing(_)))
    }

    /// Preparation and failed media recovery both own a snapshot of the tray.
    pub(super) fn has_media_batch(&self, slot: &SendSlot) -> bool {
        match self.stages.get(slot) {
            Some(SendStage::Preparing(_)) => true,
            Some(SendStage::Failed(failure)) => failure
                .batch
                .remaining
                .iter()
                .any(|snapshot| !snapshot.content.attachments().is_empty()),
            None => false,
        }
    }

    /// An edit to the captured batch requires a fresh Send.
    pub(super) fn invalidate_media_batch(&mut self, slot: &SendSlot) {
        if self.has_media_batch(slot) {
            self.stages.remove(slot);
        }
    }

    /// Discard this slot's preparation so its worker's late result is ignored.
    pub(super) fn cancel_preparation(&mut self, slot: &SendSlot) {
        if self.is_preparing(slot) {
            self.stages.remove(slot);
        }
    }

    pub(super) fn failure(&self, slot: &SendSlot) -> Option<&SendFailure> {
        match self.stages.get(slot)? {
            SendStage::Failed(failure) => Some(failure),
            SendStage::Preparing(_) => None,
        }
    }

    pub(super) fn take_failure(&mut self, slot: &SendSlot, id: RequestId) -> Option<SendFailure> {
        (self.failure(slot)?.id == id).then_some(())?;
        match self.stages.remove(slot)? {
            SendStage::Failed(failure) => Some(*failure),
            SendStage::Preparing(_) => None,
        }
    }

    fn remember_failure(&mut self, batch: SendBatch, phase: RetryPhase, notice: String) {
        let slot = batch.origin.slot.clone();
        let id = self.next_id();
        self.stages.insert(
            slot,
            SendStage::Failed(Box::new(SendFailure {
                id,
                notice,
                phase,
                batch,
            })),
        );
    }

    /// Logging out or removing the account ends its preparations and retries.
    pub(super) fn cancel_account(&mut self, account: &AccountKey) {
        self.stages.retain(|slot, _| &slot.account != account);
    }
}

/// Where a send goes and what Send took, fixed when Send is tapped.
#[derive(Debug, Clone)]
pub(super) struct SendOrigin {
    pub(super) slot: SendSlot,
    pub(super) chat_id: ChatId,
    pub(super) place: SendPlace,
    /// The composer's markup when Send was tapped.
    pub(super) markup: String,
    /// The tray entries represented by the snapshots.
    attachment_ids: Vec<AttachmentId>,
    /// The cut of a text sent as several messages.
    pub(super) split: Option<Arc<SplitText>>,
}

impl SendOrigin {
    pub(super) fn new(
        slot: SendSlot,
        chat_id: ChatId,
        markup: String,
        snaps: &[ComposerSnapshot],
    ) -> Self {
        let attachment_ids = snaps
            .iter()
            .flat_map(|snap| snap.content.attachments())
            .map(|attachment| attachment.id)
            .collect();
        Self {
            slot,
            chat_id,
            place: SendPlace::default(),
            markup,
            attachment_ids,
            split: None,
        }
    }
}

/// The error toast of a send that stopped after `sent` of `total` messages.
pub(in crate::ui) fn partly_sent_note(sent: usize, total: usize) -> StatusNote {
    StatusNote::error(tr_with(
        keys::Q_CHAT_PARTLY_SENT,
        &[("sent", &sent.to_string()), ("total", &total.to_string())],
    ))
}

/// What a successful send clears from its slot.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct SentCleanup {
    /// The text is still what Send took: clear it (and its stored draft).
    pub(super) clear_text: bool,
    /// The tray holds nothing but what was sent: the slot starts over.
    /// Otherwise only the sent files leave it.
    pub(super) reset_slot: bool,
}

impl SentCleanup {
    /// Whether the stored draft is cleared when the send is acknowledged:
    /// only when it is what was sent. Unsent parts that were kept, or text
    /// typed since, are not.
    pub(super) fn clears_draft_on_ack(&self, left: &str) -> bool {
        self.clear_text && left.is_empty()
    }
}

/// `text_now` is the composer's markup (or the slot's stored draft when it
/// is not on screen); `tray_now` the slot's files.
pub(super) fn plan_cleanup(
    origin: &SendOrigin,
    text_now: Option<&str>,
    tray_now: &[ComposerAttachment],
) -> SentCleanup {
    SentCleanup {
        clear_text: text_now.is_some_and(|now| now == origin.markup),
        reset_slot: tray_now
            .iter()
            .all(|attachment| origin.attachment_ids.contains(&attachment.id)),
    }
}

/// What is left in the composer text after the first `sent` snapshots went
/// out: a split long text keeps the rest of its cut; a media caption rides the
/// first snapshot, so once that one is out nothing of it is left.
#[cfg(test)]
fn unsent_text(split: Option<&SplitText>, snaps: &[ComposerSnapshot], sent: usize) -> String {
    unsent_text_after(split, snaps.get(sent..).unwrap_or_default(), sent)
}

fn unsent_text_after(split: Option<&SplitText>, rest: &[ComposerSnapshot], sent: usize) -> String {
    if rest
        .iter()
        .any(|snap| snap.content != quill::composer::SendContent::Text)
    {
        return String::new();
    }
    split.map_or_else(String::new, |split| split.left_after(sent))
}

/// Read the files of every snapshot that needs it with `prepare` (off the UI
/// thread). `prepare` gets the moment the whole send started preparing, so
/// one budget covers all the snapshots. The first failure ends it.
pub(super) fn prepare_snapshots(
    snaps: Vec<ComposerSnapshot>,
    prepare: impl Fn(&ComposerSnapshot, Instant) -> Result<PreparedMedia, PrepareError>,
) -> Result<Vec<ComposerSnapshot>, PrepareError> {
    let started = Instant::now();
    snaps
        .into_iter()
        .map(|snap| {
            if snap.needs_media_prep() {
                let prepared = prepare(&snap, started)?;
                Ok(snap.with_prepared(prepared))
            } else {
                Ok(snap)
            }
        })
        .collect()
}

impl QuillApp {
    /// Files of the open slot's send are being prepared, from any window.
    pub(super) fn tray_preparing(&self) -> bool {
        self.send_slot()
            .is_some_and(|slot| self.composer_sends.prep.is_preparing(&slot))
    }

    /// The client of `account`: the screen's, or the one an account in the
    /// background keeps.
    fn live_of(&mut self, account: &AccountKey) -> Option<&mut quill::connect::LiveConnect> {
        let on_screen = self
            .session()
            .is_some_and(|session| &session.account == account);
        if on_screen {
            self.live.as_mut()
        } else {
            self.background
                .client_mut(account)
                .and_then(|client| client.live_mut())
        }
    }

    /// Read the files in the background, then send. Returns at once.
    pub(super) fn begin_media_prep(
        &mut self,
        batch: SendBatch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(job) = self.composer_sends.prep.begin(batch.origin.slot.clone()) else {
            return;
        };
        self.set_note(StatusNote::silent(tr(keys::Q_OPS_PREPARING_THE_FILES)));
        cx.notify();
        let snapshots = batch.remaining.clone();
        let worker = cx
            .background_spawn(async move { prepare_snapshots(snapshots, PreparedMedia::prepare) });
        self.spawn_scoped_in(window, cx, async move |this, cx| {
            let prepared = worker.await;
            let mut done = Some((batch, prepared));
            // The window Send was tapped in finishes it while it still
            // shows the slot. One that shows another chat now leaves it to
            // the window that does show the slot, below: finished here, the
            // sent caption and reply stayed in that window's composer.
            let _ = this.update_in(cx, |this, window, cx| {
                let shown_here = done.as_ref().is_some_and(|(batch, _)| {
                    this.send_slot().as_ref() == Some(&batch.origin.slot)
                });
                if shown_here && let Some((batch, prepared)) = done.take() {
                    this.finish_media_prep(job, batch, prepared, Some(window), cx);
                }
            });
            // Its window closed, shows another chat, or another account
            // was on screen since: the send still goes out, through its own
            // account's client. A window that shows the slot now (the chat
            // reopened in a new window, the account back on screen) has its
            // composer cleared as the one Send was tapped in would have.
            let shown = this
                .app()
                .update(cx, |this, cx| {
                    let slot = done.as_ref().map(|(batch, _)| batch.origin.slot.clone())?;
                    this.window_where(cx, |app| app.send_slot().as_ref() == Some(&slot))
                })
                .ok()
                .flatten();
            if let Some((scope, handle)) = shown {
                let app = this.app();
                let _ = handle.update(cx, |_, window, cx| {
                    let _ = app.update(cx, |this, cx| {
                        this.in_window_scope(scope, cx, |this, cx| {
                            this.asked_in_place(|this| {
                                if let Some((batch, prepared)) = done.take() {
                                    this.finish_media_prep(job, batch, prepared, Some(window), cx);
                                }
                            });
                        });
                    });
                });
            }
            if let Some((batch, prepared)) = done.take() {
                let _ = this.app().update(cx, |this, cx| {
                    this.finish_media_prep(job, batch, prepared, None, cx);
                });
            }
        })
        .detach();
    }

    /// `window`: the window Send was tapped in, with its state in place;
    /// `None` once it closed or its account left the screen.
    pub(super) fn finish_media_prep(
        &mut self,
        job: RequestId,
        mut batch: SendBatch,
        prepared: Result<Vec<ComposerSnapshot>, PrepareError>,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        if !self.composer_sends.prep.finish_for(&batch.origin.slot, job) {
            return;
        }
        match prepared {
            Ok(snapshots) => {
                batch.remaining = snapshots;
                self.deliver_live_send(batch, window, cx);
            }
            Err(error) => {
                let notice = user_error(&error);
                if window.is_none() {
                    self.note_for_send_origin(&batch.origin, StatusNote::error(notice.clone()));
                }
                self.composer_sends
                    .prep
                    .remember_failure(batch, RetryPhase::Prepare, notice);
                cx.notify();
            }
        }
    }

    /// A note about a send of `origin`'s account. Notes are the screen's:
    /// the send of an account in the background (its files were still
    /// being prepared when another account came on screen) has no screen
    /// to tell, and its error must not read as the account on screen's.
    fn note_for_send_origin(&mut self, origin: &SendOrigin, note: StatusNote) {
        let on_screen = self
            .session()
            .is_some_and(|session| session.account == origin.slot.account);
        if on_screen {
            self.set_note(note);
        }
    }

    /// Hand the snapshots to the client of the account Send was tapped
    /// in, one message at a time, and clear what Send took when they all
    /// went out. `window`: the window Send was tapped in, with its state in
    /// place; `None` once it closed or its account left the screen (the
    /// stored draft and the tray are cleared then, not a composer).
    pub(super) fn deliver_live_send(
        &mut self,
        mut batch: SendBatch,
        window: Option<&mut Window>,
        cx: &mut Context<Self>,
    ) {
        let origin = &batch.origin;
        let on_screen = self
            .session()
            .is_some_and(|session| session.account == origin.slot.account);
        let Some(first) = batch.remaining.first() else {
            return;
        };
        let scheduling = first.send_options.scheduling;
        let place = origin.place;
        let total = batch.handed_off + batch.remaining.len();
        let Some(live) = self.live_of(&origin.slot.account) else {
            let notice = tr(keys::Q_CHAT_COULD_NOT_SEND_MESSAGE).to_owned();
            if window.is_none() {
                self.note_for_send_origin(&batch.origin, StatusNote::error(notice.clone()));
            }
            self.composer_sends
                .prep
                .remember_failure(batch, RetryPhase::Submit, notice);
            cx.notify();
            return;
        };
        let BatchHandoff {
            requests,
            submitted,
            rejected,
        } = batch.try_handoff(|snapshot| live.driver.send_snapshot_to(&place, snapshot));
        let is_open = window.is_some() && self.send_slot().as_ref() == Some(&batch.origin.slot);
        let window = window.filter(|_| is_open);
        let handed_off = batch.handed_off;
        let sent_now = submitted.len();
        if sent_now > 0 {
            let origin = &batch.origin;
            let done = SendOrigin::new(
                origin.slot.clone(),
                origin.chat_id,
                origin.markup.clone(),
                &submitted,
            );
            let left = unsent_text_after(origin.split.as_deref(), &batch.remaining, handed_off);
            self.clear_after_send(&done, &requests, window, &left, cx);
            batch.origin.markup = left;
        }
        match rejected {
            None => {
                if on_screen {
                    self.set_note(self.send_started_note(scheduling, tr(keys::Q_CHAT_SENDING)));
                }
            }
            Some(ConnectSendError::CaptionTooLong { limit }) if is_open && handed_off == 0 => {
                let over = batch.origin.markup.chars().count() as i64 - i64::from(limit);
                self.show_premium_limit(
                    quill::premium_limits::PremiumLimitKind::Caption,
                    over.max(0),
                    cx,
                );
            }
            Some(_) => {
                let notice = if handed_off == 0 {
                    tr(keys::Q_CHAT_COULD_NOT_SEND_MESSAGE).to_owned()
                } else {
                    tr_with(
                        keys::Q_CHAT_SEND_PARTIAL_RECOVERY,
                        &[
                            ("sent", &handed_off.to_string()),
                            ("total", &total.to_string()),
                            ("remaining", &batch.remaining.len().to_string()),
                        ],
                    )
                };
                if !is_open {
                    self.note_for_send_origin(&batch.origin, StatusNote::error(notice.clone()));
                }
                self.composer_sends
                    .prep
                    .remember_failure(batch, RetryPhase::Submit, notice);
            }
        }
        cx.notify();
    }

    /// The send went: clear what Send took. In the chat on screen that is
    /// the text, the reply and the options; in a chat left meanwhile its
    /// stored draft and tray (tdesktop clears the field and resets the
    /// preview draft after sending).
    /// `window`: the window showing the slot, with its state in place.
    fn clear_after_send(
        &mut self,
        origin: &SendOrigin,
        requests: &[RequestId],
        window: Option<&mut Window>,
        left: &str,
        cx: &mut Context<Self>,
    ) {
        let chat_id = origin.chat_id;
        let topic = origin.slot.draft.topic;
        let account = &origin.slot.account;
        let text_now = if window.is_some() {
            Some(self.composer_markup(cx))
        } else {
            self.live_of(account)
                .and_then(|live| live.driver.session.draft_for(chat_id, topic))
                .map(|draft| draft.text().to_string())
        };
        let tray_now = &self.composer_sends.get(&origin.slot).attachments;
        let plan = plan_cleanup(origin, text_now.as_deref(), tray_now);
        if plan.reset_slot {
            if let Some(sent) = self.composer_sends.finish(&origin.slot) {
                self.forget_tray_checks(&sent.attachments);
            }
        } else {
            let dropped = self.composer_sends.update(&origin.slot, |send| {
                let (gone, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut send.attachments)
                    .into_iter()
                    .partition(|attachment| origin.attachment_ids.contains(&attachment.id));
                send.attachments = kept;
                gone
            });
            self.forget_tray_checks(&dropped);
        }
        let Some(window) = window else {
            if plan.clear_text {
                // `left`: the unsent parts of a split text, else nothing.
                if left.is_empty() {
                    self.forget_stored_draft(account, chat_id, topic);
                } else {
                    self.keep_stored_draft_text(account, chat_id, topic, left);
                }
            }
            return;
        };
        // MED1: the grouping override was consumed: the next tray of the
        // slot follows the pref again.
        self.composer_sends
            .update(&origin.slot, |send| send.group_media = None);
        self.chat_ui.hide_schedule_popup();
        self.chat_ui.set_reply(None);
        self.clear_suggest_bar_after_send(chat_id);
        self.composer_sends.set_draft_clear(
            &origin.slot,
            plan.clears_draft_on_ack(left).then(|| {
                DraftClear::of_text(chat_id, &origin.markup).asked(requests.iter().copied())
            }),
        );
        if plan.clear_text {
            // `left`: the unsent parts of a split text, else nothing.
            if left.is_empty() {
                self.composer
                    .update(cx, |input, cx| input.set_value("", window, cx));
                self.forget_local_draft(chat_id);
            } else {
                self.set_composer_markup(left, window, cx);
            }
        }
        // `set_value` sends no change event: drop the sticker and
        // animated-emoji suggestions the sent text held.
        let text = self.composer.read(cx).value().to_string();
        self.sync_composer_suggestions(&text, cx);
    }

    /// Cut the stored draft of a chat that is not on screen down to `text`,
    /// in `account`'s client.
    fn keep_stored_draft_text(
        &mut self,
        account: &AccountKey,
        chat_id: ChatId,
        topic: quill::composer::DraftTopic,
        text: &str,
    ) {
        if let Some(live) = self.live_of(account) {
            live.driver.cancel_pending_draft_of(chat_id);
            let draft = live
                .driver
                .session
                .draft_for(chat_id, topic)
                .cloned()
                .map(|mut draft| {
                    if let quill::telegram::envelope::DraftBody::Text(body) = &mut draft.body {
                        *body = text.to_string();
                    }
                    draft
                });
            live.driver
                .session
                .store_composer_draft(chat_id, topic, draft);
        }
    }

    /// Drop the stored draft of a chat that is not on screen, in
    /// `account`'s client.
    fn forget_stored_draft(
        &mut self,
        account: &AccountKey,
        chat_id: ChatId,
        topic: quill::composer::DraftTopic,
    ) {
        if let Some(live) = self.live_of(account) {
            live.driver.cancel_pending_draft_of(chat_id);
            live.driver
                .session
                .store_composer_draft(chat_id, topic, None);
        }
    }
}

#[cfg(all(test, feature = "demo-capture"))]
mod cleanup_tests;

#[cfg(test)]
mod tests {
    use super::{
        DraftClear, PrepareError, PreparedMedia, SendOrigin, SendPrepState, SentCleanup, SplitText,
        plan_cleanup, prepare_snapshots, unsent_text,
    };
    use crate::ui::composer_sends::SendSlot;
    use quill::composer::{AttachmentKind, ComposerAttachment, ComposerSnapshot, DraftTopic};
    use quill::ids::{AccountKey, ChatId, ViewGeneration};
    use std::path::PathBuf;

    fn slot(account: &str, chat: i64) -> SendSlot {
        SendSlot {
            account: AccountKey(account.to_string()),
            draft: DraftTopic::Chat.key(chat),
        }
    }

    fn photo(path: &str) -> ComposerAttachment {
        ComposerAttachment {
            id: Default::default(),
            path: PathBuf::from(path),
            kind: AttachmentKind::Photo,
            file_name: path.into(),
            spoiler: false,
            extras: Default::default(),
        }
    }

    fn photo_snapshot(chat: i64, path: &str) -> ComposerSnapshot {
        ComposerSnapshot::capture_with_attachment(
            ChatId(chat),
            ViewGeneration(0),
            "caption",
            Some(photo(path)),
        )
    }

    #[test]
    fn a_slot_has_one_send_in_flight_and_other_slots_are_free() {
        let mut prep = SendPrepState::default();
        let first = prep.begin(slot("a", 11)).expect("starts");
        assert!(prep.is_preparing(&slot("a", 11)));
        assert!(
            prep.begin(slot("a", 11)).is_none(),
            "a second send in the chat is refused, keeping the order"
        );
        let other = prep.begin(slot("a", 12)).expect("another chat is free");
        assert_eq!(prep.finish(first), Some(slot("a", 11)));
        assert!(!prep.is_preparing(&slot("a", 11)));
        assert!(prep.is_preparing(&slot("a", 12)));
        assert_eq!(prep.finish(other), Some(slot("a", 12)));
        assert_eq!(prep.finish(other), None, "a job ends once");
    }

    #[test]
    fn a_logged_out_account_cancels_its_jobs() {
        let mut prep = SendPrepState::default();
        let gone = prep.begin(slot("a", 11)).unwrap();
        let kept = prep.begin(slot("b", 11)).unwrap();
        prep.cancel_account(&AccountKey("a".to_string()));
        assert_eq!(prep.finish(gone), None, "nothing is sent for it");
        assert_eq!(prep.finish(kept), Some(slot("b", 11)));
    }

    #[test]
    fn partial_send_retry_uses_only_unsent_items() {
        use super::{RetryPhase, SendBatch};
        use quill::connect::ConnectSendError;
        use quill::ids::RequestId;

        let key = slot("a", 11);
        let snapshots: Vec<_> = (1..=5)
            .map(|index| photo_snapshot(11, &format!("/synthetic/{index}.jpg")))
            .collect();
        let origin = SendOrigin::new(key.clone(), ChatId(11), "caption".into(), &snapshots);
        let mut batch = SendBatch::new(origin, snapshots);
        let mut accepted = Vec::new();
        let submitted = |snapshot: &ComposerSnapshot| {
            snapshot
                .content
                .attachments()
                .first()
                .unwrap()
                .file_name
                .clone()
        };
        let first = batch.try_handoff(|snapshot| {
            if accepted.len() == 2 {
                return Err(ConnectSendError::Native);
            }
            accepted.push(submitted(snapshot));
            Ok(RequestId(accepted.len() as u64))
        });
        assert_eq!(first.requests.len(), 2);
        assert!(matches!(first.rejected, Some(ConnectSendError::Native)));
        assert_eq!(batch.remaining.len(), 3);

        let mut prep = SendPrepState::default();
        prep.remember_failure(batch, RetryPhase::Submit, "2 of 5".into());
        let failure = prep.failure(&key).unwrap().id;
        assert!(prep.take_failure(&slot("b", 11), failure).is_none());
        let mut batch = prep.take_failure(&key, failure).unwrap().batch;
        let job = prep.begin(key.clone()).unwrap();
        assert!(
            prep.take_failure(&key, failure).is_none(),
            "duplicate activation"
        );
        assert!(
            !prep.finish_for(&slot("a", 12), job),
            "a different chat cannot complete the job"
        );
        assert!(prep.is_preparing(&key));

        let retry = batch.try_handoff(|snapshot| {
            if accepted.len() == 3 {
                return Err(ConnectSendError::Native);
            }
            accepted.push(submitted(snapshot));
            Ok(RequestId(accepted.len() as u64))
        });
        assert_eq!(retry.requests.len(), 1);
        assert!(matches!(retry.rejected, Some(ConnectSendError::Native)));
        assert!(prep.finish_for(&key, job));
        assert_eq!(batch.handed_off, 3);
        assert_eq!(batch.remaining.len(), 2);
        prep.remember_failure(batch, RetryPhase::Submit, "3 of 5".into());
        assert!(
            prep.take_failure(&key, failure).is_none(),
            "the first action is stale"
        );
        let next = prep.failure(&key).unwrap().id;
        let mut batch = prep.take_failure(&key, next).unwrap().batch;
        let tail = batch.try_handoff(|snapshot| {
            accepted.push(submitted(snapshot));
            Ok(RequestId(accepted.len() as u64))
        });
        assert!(tail.rejected.is_none());
        assert_eq!(tail.requests.len(), 2);
        assert!(batch.remaining.is_empty());
        assert_eq!(
            accepted,
            [
                "/synthetic/1.jpg",
                "/synthetic/2.jpg",
                "/synthetic/3.jpg",
                "/synthetic/4.jpg",
                "/synthetic/5.jpg",
            ]
        );
        assert!(prep.failure(&key).is_none());
    }

    #[test]
    fn a_prepared_snapshot_keeps_its_chat_and_carries_its_media() {
        let snaps = vec![photo_snapshot(11, "/x/a.jpg")];
        let sent = prepare_snapshots(snaps, |_, _| Ok(PreparedMedia::default())).unwrap();
        let snap = sent.first().expect("one snapshot");
        assert_eq!(snap.chat_id, 11, "the chat does not change");
        assert!(snap.prepared.is_some());
    }

    #[test]
    fn snapshots_keep_their_order_and_text_only_ones_skip_the_step() {
        let text = ComposerSnapshot::capture(ChatId(11), ViewGeneration(0), "hi");
        let snaps = vec![
            photo_snapshot(11, "/x/a.jpg"),
            text,
            photo_snapshot(11, "/x/b.jpg"),
        ];
        let calls = std::cell::RefCell::new(Vec::new());
        let out = prepare_snapshots(snaps, |snap, _| {
            calls
                .borrow_mut()
                .push(snap.attachment().map(|att| att.path.clone()));
            Ok(PreparedMedia::default())
        })
        .unwrap();
        assert_eq!(out.len(), 3);
        assert_eq!(calls.borrow().len(), 2, "text needs no files read");
        assert_eq!(out.get(1).map(|snap| snap.text.as_str()), Some("hi"));
        assert!(out.get(1).is_some_and(|snap| snap.prepared.is_none()));
        assert_eq!(
            out.iter()
                .map(|snap| snap.text.as_str())
                .collect::<Vec<_>>(),
            ["caption", "hi", "caption"]
        );
    }

    #[test]
    fn a_failed_preparation_fails_the_whole_send() {
        let snaps = vec![
            photo_snapshot(11, "/x/a.jpg"),
            photo_snapshot(11, "/x/b.jpg"),
        ];
        let out = prepare_snapshots(snaps, |snap, _| {
            if snap
                .attachment()
                .is_some_and(|att| att.path.ends_with("b.jpg"))
            {
                Err(PrepareError::TimedOut)
            } else {
                Ok(PreparedMedia::default())
            }
        });
        assert!(matches!(out, Err(PrepareError::TimedOut)));
    }

    fn origin(snaps: &[ComposerSnapshot]) -> SendOrigin {
        SendOrigin::new(slot("a", 11), ChatId(11), "caption".into(), snaps)
    }

    fn snapshot_tray(snaps: &[ComposerSnapshot]) -> Vec<ComposerAttachment> {
        snaps
            .iter()
            .flat_map(|snap| snap.content.attachments())
            .cloned()
            .collect()
    }

    #[test]
    fn a_sent_slot_starts_over_when_nothing_new_was_added() {
        let snaps = snapshots(&["/x/a.jpg", "/x/b.jpg"]);
        let origin = origin(&snaps);
        let tray = snapshot_tray(&snaps);
        assert_eq!(
            plan_cleanup(&origin, Some("caption"), &tray),
            SentCleanup {
                clear_text: true,
                reset_slot: true
            }
        );
    }

    #[test]
    fn text_and_files_added_meanwhile_are_not_wiped() {
        let snaps = snapshots(&["/x/a.jpg"]);
        let origin = origin(&snaps);
        let mut tray = snapshot_tray(&snaps);
        tray.push(photo("/x/new.jpg"));
        assert_eq!(
            plan_cleanup(&origin, Some("caption and more"), &tray),
            SentCleanup {
                clear_text: false,
                reset_slot: false
            }
        );
    }

    fn snapshots(paths: &[&str]) -> Vec<ComposerSnapshot> {
        paths.iter().map(|path| photo_snapshot(11, path)).collect()
    }

    #[test]
    fn a_partial_send_clears_only_the_sent_files_and_keeps_the_rest() {
        let snaps = snapshots(&["/x/a.jpg", "/x/b.jpg", "/x/a.jpg"]);
        // The third entry shares a path with the first, but the driver
        // refused it, so it does not belong to the successful handoff.
        let sent = snaps.get(..2).unwrap_or_default();
        let done = origin(sent);
        let tray = snapshot_tray(&snaps);
        assert_eq!(done.attachment_ids.len(), 2);
        assert!(
            tray.last()
                .is_some_and(|file| !done.attachment_ids.contains(&file.id))
        );
        assert_eq!(
            plan_cleanup(&done, Some("caption"), &tray),
            SentCleanup {
                clear_text: true,
                reset_slot: false
            }
        );
        assert_eq!(
            unsent_text(None, &snaps, 2),
            "",
            "a caption is not sent twice"
        );
    }

    #[test]
    fn a_partly_sent_long_text_keeps_the_rest_of_its_cut() {
        let split = SplitText::of(" aaaa bbbb\n\ncccc ", 5);
        let parts: Vec<ComposerSnapshot> = split
            .parts
            .iter()
            .map(|text| ComposerSnapshot::capture(ChatId(11), ViewGeneration(0), text.as_str()))
            .collect();
        assert_eq!(unsent_text(Some(&split), &parts, 1), "bbbb\n\ncccc");
        assert_eq!(unsent_text(Some(&split), &parts, 2), "cccc");
        assert_eq!(unsent_text(Some(&split), &parts, 3), "");
    }

    #[test]
    fn a_span_cut_by_the_limit_stays_whole_in_what_is_left() {
        let split = SplitText::of("**aaaa bbbb cccc**", 5);
        let parts: Vec<ComposerSnapshot> = split
            .parts
            .iter()
            .map(|text| ComposerSnapshot::capture(ChatId(11), ViewGeneration(0), text.as_str()))
            .collect();
        assert_eq!(unsent_text(Some(&split), &parts, 1), "**bbbb cccc**");
    }

    #[test]
    fn the_ack_clear_only_applies_when_the_draft_is_what_was_sent() {
        let sent = origin(&[]);
        let all = plan_cleanup(&sent, Some("caption"), &[]);
        assert!(all.clears_draft_on_ack(""));
        // A partial send kept its unsent text in the draft: the ack must not
        // clear it (the chat may not even be open).
        assert!(!all.clears_draft_on_ack("rest of the text"));
        // Text typed since the send: not what was sent.
        let typed = plan_cleanup(&sent, Some("caption and more"), &[]);
        assert!(!typed.clears_draft_on_ack(""));
        assert!(!plan_cleanup(&sent, None, &[]).clears_draft_on_ack(""));
    }

    /// What `clear_after_send` stores for the ack.
    fn flag_after(sent: &SendOrigin, text_now: &str, left: &str) -> Option<DraftClear> {
        let plan = plan_cleanup(sent, Some(text_now), &[]);
        plan.clears_draft_on_ack(left)
            .then(|| DraftClear::of_text(sent.chat_id, &sent.markup))
    }

    #[test]
    fn a_later_partial_send_cancels_the_flag_of_an_earlier_full_one() {
        let chat = ChatId(11);
        // Send 1 went in full and is not acknowledged yet.
        let mut flag = flag_after(&origin(&[]), "caption", "");
        assert_eq!(flag, Some(DraftClear::of_text(chat, "caption")));
        // Send 2 in the same chat is partial: its leftover stays as the draft.
        let mut second = origin(&[]);
        second.markup = "aaaa bbbb".into();
        flag = flag_after(&second, "aaaa bbbb", "bbbb");
        assert_eq!(flag, None, "the earlier flag is reset");
        // The user switched chats; ack 1 finds no flag and the leftover stays.
        assert!(flag.is_none_or(|flag| !flag.matches(chat, Some("bbbb"))));
    }

    #[test]
    fn the_flag_clears_only_a_draft_still_equal_to_what_was_sent() {
        let chat = ChatId(11);
        let flag = DraftClear::of_text(chat, "caption");
        assert!(flag.matches(chat, Some("caption")));
        assert!(flag.matches(chat, None));
        assert!(!flag.matches(chat, Some("caption and more")));
        assert!(!flag.matches(ChatId(12), Some("caption")));
        assert!(DraftClear::whole_composer(chat).matches(chat, Some("anything")));
    }

    #[test]
    fn nothing_to_compare_clears_no_text() {
        assert!(!plan_cleanup(&origin(&[]), None, &[]).clear_text);
    }
}
