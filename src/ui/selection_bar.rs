//! The bar that replaces the conversation header while messages are
//! selected. It shows the selection count beside its available commands.
//! Each button is built in its own function, so a debug build does not
//! reserve all of them in one frame (docs/decisions/main-thread-stack.md).
#![deny(clippy::indexing_slicing)]

use super::app::QuillApp;
use gpui_kit::component::button::*;
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use quill::ids::ChatId;
use quill::lang::{keys, tr, tr_with};

impl QuillApp {
    /// The bar, slid `slide` (`0..=1`) of the way in over the header.
    #[inline(never)]
    pub(super) fn selection_bar(
        &self,
        chat_id: ChatId,
        slide: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let count = self
            .frame
            .motion
            .selection
            .try_borrow()
            .map_or(0, |fx| fx.last_count);
        let count = tr_with(
            keys::Q_CHAT_SELECTION_COUNT,
            &[("count", &count.to_string())],
        );
        // Web K's selection plate buttons are pills (`.chat-input-plate-button`).
        let rounded = super::chrome::bars::action_rounding(self.chrome_metrics());
        div()
            .id("selection-bar")
            .absolute()
            .left_0()
            .right_0()
            .h_full()
            .top(relative(-(1. - slide)))
            .occlude()
            .px_4()
            .flex()
            .items_center()
            .gap_2()
            .bg(cx.theme().background)
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .id("selection-count")
                    .test_support()
                    .role(Role::Status)
                    .aria_label(count.clone())
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_semibold()
                    .child(count),
            )
            .when(self.selection_forwardable(chat_id), |bar| {
                bar.child(selection_forward_button(rounded, cx))
            })
            .child(selection_copy_button(rounded, cx))
            .when(!self.selection_missing_files(chat_id).is_empty(), |bar| {
                bar.child(selection_download_button(rounded, cx))
            })
            .when(self.selection_has_media(chat_id), |bar| {
                bar.child(selection_save_button(rounded, cx))
            })
            .when(self.selection_html_target(chat_id).is_some(), |bar| {
                bar.child(self.selection_html_button(cx).rounded(rounded))
            })
            .when(self.selection_unpinnable(chat_id), |bar| {
                bar.child(selection_unpin_button(rounded, cx))
            })
            .when(self.selection_reportable(chat_id), |bar| {
                bar.child(selection_report_button(rounded, cx))
            })
            .child(div().flex_1())
            .child(selection_delete_button(rounded, cx))
            .child(selection_cancel_button(rounded, cx))
            .into_any_element()
    }
}

#[inline(never)]
fn selection_forward_button(rounded: ButtonRounded, cx: &mut Context<QuillApp>) -> AnyElement {
    Button::new("selection-forward")
        .rounded(rounded)
        .label(tr(keys::Q_CHAT_FORWARD))
        .primary()
        .on_click(cx.listener(|this, _, window, cx| {
            this.open_forward_picker(window, cx);
        }))
        .into_any_element()
}

#[inline(never)]
fn selection_delete_button(rounded: ButtonRounded, cx: &mut Context<QuillApp>) -> AnyElement {
    Button::new("selection-delete")
        .rounded(rounded)
        .label(tr(keys::BOX_DELETE))
        .secondary()
        .on_click(cx.listener(|this, _, window, cx| {
            this.confirm_delete_selection(window, cx);
        }))
        .into_any_element()
}

#[inline(never)]
fn selection_copy_button(rounded: ButtonRounded, cx: &mut Context<QuillApp>) -> AnyElement {
    Button::new("selection-copy")
        .rounded(rounded)
        .label(tr(keys::Q_MISC_COPY))
        .ghost()
        .tooltip(tr(keys::CONTEXT_COPY_SELECTED_ITEMS))
        .on_click(cx.listener(|this, _, _, cx| {
            this.copy_selection_text(cx);
        }))
        .into_any_element()
}

#[inline(never)]
fn selection_download_button(rounded: ButtonRounded, cx: &mut Context<QuillApp>) -> AnyElement {
    Button::new("selection-download")
        .rounded(rounded)
        .label(tr(keys::Q_CHAT_DOWNLOAD))
        .ghost()
        .tooltip(tr(keys::Q_CHAT_DOWNLOAD_SELECTED))
        .on_click(cx.listener(|this, _, _, cx| {
            this.download_selection(cx);
        }))
        .into_any_element()
}

#[inline(never)]
fn selection_save_button(rounded: ButtonRounded, cx: &mut Context<QuillApp>) -> AnyElement {
    Button::new("selection-save")
        .rounded(rounded)
        .label(tr(keys::SETTINGS_SAVE))
        .ghost()
        .tooltip(tr(keys::Q_CHAT_SAVE_SELECTED))
        .on_click(cx.listener(|this, _, _, cx| {
            this.save_selection(cx);
        }))
        .into_any_element()
}

#[inline(never)]
fn selection_unpin_button(rounded: ButtonRounded, cx: &mut Context<QuillApp>) -> AnyElement {
    Button::new("selection-unpin")
        .rounded(rounded)
        .label(tr(keys::CONTEXT_UNPIN_FROM_TOP))
        .ghost()
        .tooltip(tr(keys::Q_CHAT_UNPIN_SELECTED))
        .on_click(cx.listener(move |this, _, window, cx| {
            if let Some(draft) = this.forward_draft() {
                this.confirm_unpin(
                    draft.from_chat_id,
                    draft.message_ids,
                    crate::ui::pin_box::UnpinOrigin::Selection,
                    window,
                    cx,
                );
            }
        }))
        .into_any_element()
}

#[inline(never)]
fn selection_report_button(rounded: ButtonRounded, cx: &mut Context<QuillApp>) -> AnyElement {
    Button::new("selection-report")
        .rounded(rounded)
        .label(tr(keys::Q_CHAT_REPORT))
        .ghost()
        .on_click(cx.listener(|this, _, window, cx| {
            this.report_selection(window, cx);
        }))
        .into_any_element()
}

#[inline(never)]
fn selection_cancel_button(rounded: ButtonRounded, cx: &mut Context<QuillApp>) -> AnyElement {
    Button::new("selection-cancel")
        .rounded(rounded)
        .label(tr(keys::CANCEL))
        .ghost()
        .on_click(cx.listener(|this, _, window, cx| {
            this.cancel_selection(window, cx);
        }))
        .into_any_element()
}
