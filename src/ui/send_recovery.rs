//! Retry ownership and UI for sends that stopped before handoff.

use super::app::QuillApp;
use super::composer_sends::SendSlot;
use super::send_prep::SendOrigin;
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use quill::composer::{ComposerAttachment, ComposerSnapshot};
use quill::connect::ConnectSendError;
use quill::ids::RequestId;
use quill::lang::{keys, tr};

pub(super) struct SendBatch {
    pub(super) origin: SendOrigin,
    pub(super) remaining: Vec<ComposerSnapshot>,
    pub(super) handed_off: usize,
}

pub(super) struct BatchHandoff {
    pub(super) requests: Vec<RequestId>,
    pub(super) submitted: Vec<ComposerSnapshot>,
    pub(super) rejected: Option<ConnectSendError>,
}

impl SendBatch {
    pub(super) fn new(origin: SendOrigin, snapshots: Vec<ComposerSnapshot>) -> Self {
        Self {
            origin,
            remaining: snapshots,
            handed_off: 0,
        }
    }

    /// Submit in order, stopping at the first local rejection. Each request id
    /// records a handoff to the driver. Any later server failure belongs to that
    /// request's message retry path.
    pub(super) fn try_handoff(
        &mut self,
        mut send: impl FnMut(&ComposerSnapshot) -> Result<RequestId, ConnectSendError>,
    ) -> BatchHandoff {
        let mut accepted = Vec::new();
        let mut rejected = None;
        for snapshot in &self.remaining {
            match send(snapshot) {
                Ok(request) => accepted.push(request),
                Err(error) => {
                    rejected = Some(error);
                    break;
                }
            }
        }
        self.handed_off += accepted.len();
        let submitted = self.remaining.drain(..accepted.len()).collect();
        BatchHandoff {
            requests: accepted,
            submitted,
            rejected,
        }
    }

    fn matches_draft(&self, markup: &str, attachments: &[ComposerAttachment]) -> bool {
        !self.remaining.is_empty()
            && self.origin.markup == markup
            && self
                .remaining
                .iter()
                .flat_map(|snapshot| snapshot.content.attachments())
                .all(|file| {
                    attachments
                        .iter()
                        .any(|item| item.id == file.id && item.path == file.path)
                })
    }
}

#[derive(Clone, Copy)]
pub(super) enum RetryPhase {
    Prepare,
    Submit,
}

pub(super) struct SendFailure {
    pub(super) id: RequestId,
    pub(super) notice: String,
    pub(super) phase: RetryPhase,
    pub(super) batch: SendBatch,
}

impl QuillApp {
    pub(super) fn send_recovery_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let slot = self.send_slot()?;
        let failure = self.composer_sends.prep.failure(&slot)?;
        let can_retry = failure
            .batch
            .matches_draft(&self.composer_markup(cx), self.pending_attachments());
        let id = failure.id;
        let retry_slot = slot.clone();
        let notice = failure.notice.clone();
        Some(
            div()
                .id("composer-send-recovery")
                .test_support()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .id("composer-send-recovery-note")
                        .test_support()
                        .role(Role::Status)
                        .aria_label(notice.clone())
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .text_color(cx.theme().foreground)
                        .child(notice),
                )
                .when(can_retry, |row| {
                    row.child(
                        Button::new("composer-retry-send")
                            .secondary()
                            .label(tr(keys::Q_CHAT_RETRY))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.retry_send(&retry_slot, id, window, cx);
                            })),
                    )
                })
                .child(
                    Button::new("composer-dismiss-send-recovery")
                        .icon(IconName::X)
                        .ghost()
                        .accessibility_label(tr(keys::CLOSE))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.send_slot().as_ref() == Some(&slot) {
                                let _ = this.composer_sends.prep.take_failure(&slot, id);
                                cx.notify();
                            }
                        })),
                )
                .into_any_element(),
        )
    }

    fn retry_send(
        &mut self,
        slot: &SendSlot,
        id: RequestId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.send_slot().as_ref() != Some(slot) {
            return;
        }
        let Some(failure) = self.composer_sends.prep.failure(slot) else {
            return;
        };
        if failure.id != id
            || !failure
                .batch
                .matches_draft(&self.composer_markup(cx), self.pending_attachments())
        {
            return;
        }
        let chat = failure.batch.origin.chat_id;
        let count = failure.batch.remaining.len();
        if self.slow_mode_refuses(chat, count, cx) || self.slow_mode_blocked(chat, cx) {
            return;
        }
        let Some(failure) = self.composer_sends.prep.take_failure(slot, id) else {
            return;
        };
        match failure.phase {
            RetryPhase::Prepare => self.begin_media_prep(failure.batch, window, cx),
            RetryPhase::Submit => self.deliver_live_send(failure.batch, Some(window), cx),
        }
    }
}
