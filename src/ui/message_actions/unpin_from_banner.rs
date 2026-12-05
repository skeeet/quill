//! Methods moved out of `message_actions.rs` to keep files under 1000 lines.

use super::*;
use crate::ui::chrome::bars::BarLine;
use crate::ui::history_state::OpenPinnedList;
use crate::ui::pressable::PressableDiv;
use crate::ui::status_note::StatusNote;
use crate::ui::surface_reveal::{self, PinnedShown};
use gpui_base::LogicalStyledExt as _;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use quill::ids::AccountChat;
use quill::lang::{keys, tr, tr_with, trn};

/// `st::msgReplyBarSkip`: how far the swapped text slides.
const PINNED_SWAP_SHIFT: f32 = 10.;

const PINNED_LINE_HEIGHT: f32 = 20.;
const PINNED_PANEL_HEADER_HEIGHT: f32 = 32.;
const PINNED_PANEL_VIEWPORT_SHARE: f32 = 0.4;

fn pinned_preview(preview: &str) -> Div {
    div()
        .min_w_0()
        .flex_1()
        .text_sm()
        .line_height(px(PINNED_LINE_HEIGHT))
        .truncate()
        .child(crate::ui::bidi_line::one_line_plain(
            crate::ui::search_ui::one_line_preview(preview),
        ))
}

impl QuillApp {
    pub(in crate::ui) fn unpin_from_banner(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        cx: &mut Context<Self>,
    ) {
        if let Some(live) = self.live.as_mut() {
            let result = live.driver.unpin_chat_message(chat_id, message_id);
            self.set_note(match result {
                Ok(_) => StatusNote::silent(tr(keys::Q_CHAT_UNPINNING)),
                Err(_) => StatusNote::error(tr(keys::Q_CHAT_COULD_NOT_UNPIN)),
            });
            cx.notify();
            return;
        }
        if self.demo_session.is_some() {
            let json = format!(
                r#"{{"@type":"updateMessageIsPinned","chat_id":{},"message_id":{},"is_pinned":false}}"#,
                chat_id.0, message_id.0
            );
            if let Some(session) = self.demo_session.as_mut() {
                let dyn_sink: Arc<dyn DiagnosticSink> = self.demo_ui.sink.clone();
                if let Some(owned) = copy_and_parse(&json, &self.demo_ui.seq, &dyn_sink) {
                    session.apply(owned);
                }
            }
            cx.notify();
        }
    }

    /// Telegram Desktop's pinned bar: the pinned message at the bar's
    /// position. The preview jumps to it and steps to the next older pin.
    /// The trailing button unpins or hides a lone pin, or lists several.
    pub(in crate::ui) fn pinned_message_banner(
        &self,
        chat_id: ChatId,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        // The bar slides open and shut (`Ui::SlideWrap` in tdesktop's
        // `PinnedBar`, `slideWrapDuration` 150 ms) and keeps drawing the
        // last pinned message while it slides shut (`surface_reveal`).
        let state = self.pinned_bar_state(chat_id);
        let now = surface_reveal::now();
        let animate = surface_reveal::animate(cx);
        // A frame that is already following the bar draws none this time
        // (it cannot happen while a frame draws the banner once).
        let (drawn, moving) = {
            let mut presence = self.frame.surfaces.pinned_bar.try_borrow_mut().ok()?;
            let drawn = presence.follow(state, chat_id.0 as u64, animate, now);
            (drawn, presence.moving(now))
        };
        if moving {
            self.request_animation_tick(60, cx);
        }
        let drawn = drawn?;
        let content = self.pinned_message_banner_body(chat_id, &drawn, cx)?;
        Some(surface_reveal::slide_open(
            content,
            drawn.shown,
            self.frame.surfaces.pinned_bar_size.height.clone(),
            // The bar's height until it was laid out once.
            px(self.density().pinned_bar),
            px(0.),
            surface_reveal::Attached::Top,
        ))
    }

    /// Whether `chat_id`'s pinned list shows: opened for this chat and
    /// account, with several pins (a lone pin has no list, tdesktop's bar
    /// shows its close button instead).
    pub(in crate::ui) fn pinned_list_open_for(&self, chat_id: ChatId) -> bool {
        let Some(key) = self.pinned_key(chat_id) else {
            return false;
        };
        self.history
            .pinned_list_open
            .as_ref()
            .is_some_and(|panel| panel.owner == key)
            && self
                .session()
                .is_some_and(|session| session.pinned_list(chat_id).len() > 1)
    }

    /// Open or close `chat_id`'s pinned list. Closing it for a chat that
    /// is not the one open leaves the other's alone.
    pub(in crate::ui) fn set_pinned_list_open(&mut self, chat_id: ChatId, open: bool) {
        let Some(key) = self.pinned_key(chat_id) else {
            return;
        };
        let same = self
            .history
            .pinned_list_open
            .as_ref()
            .is_some_and(|panel| panel.owner == key);
        if open && !same {
            self.history.pinned_list_open = Some(OpenPinnedList {
                owner: key,
                height: Default::default(),
                scroll: ScrollHandle::new(),
            });
        } else if !open && same {
            self.history.pinned_list_open = None;
        }
    }

    pub(in crate::ui) fn dismiss_pinned_list(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(chat_id) = self.open_chat_id() {
            self.set_pinned_list_open(chat_id, false);
            window.focus(&self.history.pinned_list_trigger, cx);
            cx.notify();
        }
    }

    /// The pinned bar's memory key for `chat_id` in the account on screen
    /// (`None` with no session).
    pub(in crate::ui) fn pinned_key(&self, chat_id: ChatId) -> Option<AccountChat> {
        Some(AccountChat::new(self.session()?.account.clone(), chat_id))
    }

    /// Which pinned message the bar shows, `None` while it shows none:
    /// nothing pinned, or the newest pin hidden.
    fn pinned_bar_state(&self, chat_id: ChatId) -> Option<PinnedShown> {
        let session = self.session()?;
        let list = session.pinned_list(chat_id);
        let newest = list.first()?.id;
        let key = self.pinned_key(chat_id)?;
        if self.history.hidden_pinned.get(&key) == Some(&newest) {
            return None;
        }
        let count = list.len();
        let index = self
            .history
            .pinned_cursor
            .get(&key)
            .copied()
            .unwrap_or(0)
            .min(count.saturating_sub(1));
        let item = list.get(index)?;
        let title = if index == 0 {
            tr(keys::PINNED_MESSAGE).to_string()
        } else if count == 2 {
            tr(keys::Q_CHAT_PREVIOUS_MESSAGE).to_string()
        } else {
            tr_with(
                keys::Q_CHAT_PINNED_MESSAGE,
                &[("count_index", &count.saturating_sub(index).to_string())],
            )
        };
        Some(PinnedShown {
            chat: chat_id.0,
            message: item.id.0,
            index,
            count,
            title,
            preview: Self::message_copyable_text(effective_content(
                &item.content,
                item.ephemeral.as_ref(),
            ))
            .unwrap_or_else(|| effective_preview(item)),
        })
    }

    /// `pinned_message_banner` past its cheap check. A debug build reserves this
    /// builder's whole frame on entry, so frames that show nothing skip
    /// it (docs/decisions/main-thread-stack.md).
    #[inline(never)]
    fn pinned_message_banner_body(
        &self,
        chat_id: ChatId,
        drawn: &surface_reveal::Drawn<PinnedShown>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        let shown = &drawn.value;
        let list = session.pinned_list(chat_id);
        // While the bar slides shut after an unpin the list may be empty.
        let newest = list
            .first()
            .map_or(MessageId(shown.message), |item| item.id);
        let count = shown.count;
        let index = shown.index;
        let message_id = MessageId(shown.message);
        let can_pin = session
            .chats
            .get(&chat_id.0)
            .is_some_and(|chat| chat.can_pin_messages());
        let open = self.pinned_list_open_for(chat_id);
        let right = if count == 1 {
            pinned_bar_close_button(can_pin, chat_id, message_id, newest, cx)
        } else {
            pinned_bar_list_button(
                open,
                self.chat_search_is_open(),
                chat_id,
                count,
                &self.history.pinned_list_trigger,
                cx,
            )
        };
        let preview = pinned_preview(&shown.preview)
            .id("pinned-message-preview")
            .test_support();
        let text = match drawn.previous.as_ref().filter(|_| drawn.swap < 1.) {
            None => preview.into_any_element(),
            Some(previous) => {
                let swap = drawn.swap;
                let sign = if previous.index < index { -1. } else { 1. };
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h(px(PINNED_LINE_HEIGHT))
                    .overflow_hidden()
                    .child(
                        pinned_preview(&previous.preview)
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(sign * PINNED_SWAP_SHIFT * swap))
                            .opacity(1. - swap),
                    )
                    .child(
                        preview
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(-sign * PINNED_SWAP_SHIFT * (1. - swap)))
                            .opacity(swap),
                    )
                    .into_any_element()
            }
        };
        Some(
            div()
                .id("pinned-message-bar")
                .test_support()
                .flex_row_dir(cx)
                .items_center()
                .gap_2()
                .text_color(cx.theme().foreground)
                .map(|this| self.pinned_bar_frame(this, cx))
                .when(open, |bar| bar.justify_end())
                .when(!open, |bar| {
                    bar.child(
                        div()
                            .id("pinned-message-jump")
                            .flex_row_dir(cx)
                            .self_stretch()
                            .items_center()
                            .gap_2()
                            .min_w_0()
                            .flex_1()
                            .role(gpui_kit::Role::Button)
                            .aria_label(format!(
                                "{} — {}",
                                tr(keys::Q_CHAT_GO_TO_PINNED_MESSAGE),
                                shown.preview
                            ))
                            .aria_description(shown.title.clone())
                            .tab_index(0)
                            .rounded_sm()
                            .pressable(cx.theme())
                            .test_support()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.jump_to_pinned_message(message_id, cx);
                                if let Some(key) = this.pinned_key(chat_id) {
                                    this.history
                                        .pinned_cursor
                                        .insert(key, (index + 1) % count.max(1));
                                }
                                cx.notify();
                            }))
                            .child(
                                Icon::new(gpui_kit::assets::IconName::Pin)
                                    .size(px(16.))
                                    .flex_none()
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .child(text),
                    )
                })
                .child(right)
                .into_any_element(),
        )
    }

    /// The list shares the pin disclosure's header area and scrolls within
    /// a bounded portion of the reader's workspace.
    pub(in crate::ui) fn pinned_list_panel(
        &self,
        chat_id: ChatId,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let panel = self.history.pinned_list_open.as_ref()?;
        let session = self.session()?;
        let list = session.pinned_list(chat_id);
        let newest = list.first()?.id;
        let count = list.len();
        let can_pin = session
            .chats
            .get(&chat_id.0)
            .is_some_and(|chat| chat.can_pin_messages());
        let height = panel.height.clone();
        // The viewport was measured after subtracting this panel. Add it
        // back to retain the cap when the window or another bar resizes.
        let readable = self.history.viewport.get()?.readable.size.height;
        let limit = (readable + height.get()) * PINNED_PANEL_VIEWPORT_SHARE;
        let body_limit = (limit - px(PINNED_PANEL_HEADER_HEIGHT + 1.)).max(px(0.));
        let now = quill::local_time::civil_local(quill::local_time::now_unix());
        let owner = self.scoped_app(cx);
        let rows = list.iter().enumerate().map(|(index, message)| {
            let id = message.id;
            let preview = super::search_ui::one_line_preview(&effective_preview(message));
            let row = div()
                .id(("pinned-list-row", id.0 as u64))
                .flex()
                .flex_none()
                .flex_col()
                .px_3()
                .py_1p5()
                .rounded_md()
                .pressable(cx.theme())
                .role(gpui_kit::Role::Button)
                .aria_label(preview.clone())
                .tab_index(0)
                .test_support()
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(quill::local_time::day_label(
                            &quill::local_time::civil_local(i64::from(message.date)),
                            &now,
                        )),
                )
                .child(pinned_preview(&preview))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.choose_pinned_message(chat_id, id, index, window, cx)
                }));
            if !quill::go_to_message::go_to_message_offered(
                quill::go_to_message::MessageListContext::Pinned,
                id,
                message.pending(),
            ) {
                return row.into_any_element();
            }
            let owner = owner.clone();
            row.context_menu(move |menu, _, _| {
                let owner = owner.clone();
                menu.item(
                    PopupMenuItem::new(tr(keys::Q_CHAT_GO_TO_MESSAGE))
                        .icon(gpui_kit::assets::IconName::MessageSquare)
                        .on_click(move |_, window, cx| {
                            let _ = owner.update(cx, |this, cx| {
                                this.choose_pinned_message(chat_id, id, index, window, cx);
                            });
                        }),
                )
            })
            .into_any_element()
        });
        let title = tr_with(
            keys::Q_CHAT_PINNED_MESSAGES_COUNT,
            &[("count", &count.to_string())],
        );
        Some(
            div()
                .id("pinned-list-panel")
                .flex()
                .flex_none()
                .flex_col()
                .max_h(limit)
                .overflow_hidden()
                .bg(cx.theme().background)
                .map(|this| self.bar_frame(this, BarLine::Under, cx))
                .on_prepaint(move |bounds, _, _| height.set(bounds.size.height))
                .test_support()
                .child(
                    div()
                        .flex_row_dir(cx)
                        .items_center()
                        .flex_none()
                        .gap_1()
                        .px_3()
                        .h(px(PINNED_PANEL_HEADER_HEIGHT))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .font_medium()
                                .child(title),
                        )
                        .child(pinned_list_more(
                            owner.clone(),
                            chat_id,
                            newest,
                            count,
                            can_pin,
                            self.history.pinned_actions_trigger.clone(),
                        ))
                        .child(
                            Button::new("pinned-list-close")
                                .icon(gpui_kit::assets::IconName::X)
                                .ghost()
                                .small()
                                .tooltip(tr(keys::Q_CHAT_CLOSE_PINNED_MESSAGES))
                                .accessibility_label(tr(keys::Q_CHAT_CLOSE_PINNED_MESSAGES))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.dismiss_pinned_list(window, cx)
                                })),
                        ),
                )
                .child(
                    div()
                        .id("pinned-list-rows")
                        .flex()
                        .flex_col()
                        .px_1()
                        .max_h(body_limit)
                        .overflow_y_scroll()
                        .track_scroll(&panel.scroll)
                        .test_support()
                        .children(rows),
                )
                .into_any_element(),
        )
    }

    fn choose_pinned_message(
        &mut self,
        chat_id: ChatId,
        message_id: MessageId,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.pinned_list_open_for(chat_id) {
            return;
        }
        self.jump_to_pinned_message(message_id, cx);
        if let Some(key) = self.pinned_key(chat_id) {
            self.history.pinned_cursor.insert(key, index);
        }
        self.set_pinned_list_open(chat_id, false);
        self.focus_opened_chat(window, cx);
        cx.notify();
    }

    pub(in crate::ui) fn jump_to_replied_message(
        &mut self,
        message_id: MessageId,
        cx: &mut Context<Self>,
    ) {
        if let Some(live) = self.live.as_mut() {
            self.screen.connection.set_note_for(
                &self.screen.windows,
                match live.driver.jump_to_replied_message(message_id) {
                    Ok(_) => chat_search_jump_note(&live.driver.session),
                    Err(_) => StatusNote::error(tr(keys::Q_CHAT_COULD_NOT_JUMP_TO_MESSAGE)),
                },
            );
        } else if let Some(session) = self.demo_session.as_mut() {
            let _ = session.begin_chat_search_jump(message_id);
            self.screen
                .connection
                .set_note_for(&self.screen.windows, chat_search_jump_note(session));
        }
        cx.notify();
    }
}

/// Secondary actions for the active chat's pinned panel.
fn pinned_list_more(
    owner: crate::ui::chat_window::ScopedApp,
    chat_id: ChatId,
    newest: MessageId,
    count: usize,
    can_pin: bool,
    trigger: FocusHandle,
) -> impl IntoElement {
    Button::new("pinned-list-more")
        .icon(gpui_kit::assets::IconName::Ellipsis)
        .ghost()
        .small()
        .tooltip(tr(keys::Q_CHAT_PINNED_MESSAGES_ACTIONS))
        .accessibility_label(tr(keys::Q_CHAT_PINNED_MESSAGES_ACTIONS))
        .track_focus(&trigger)
        .dropdown_menu(move |menu, _, _| {
            let menu = menu.action_context(trigger.clone());
            let owner = owner.clone();
            let trigger = trigger.clone();
            if can_pin {
                menu.item(
                    PopupMenuItem::new(trn(keys::PINNED_UNPIN_ALL, count))
                        .danger()
                        .on_click(move |_, window, cx| {
                            let owner = owner.clone();
                            window.focus(&trigger, cx);
                            confirm(
                                window,
                                cx,
                                quill::selection_pin::UNPIN_ALL_QUESTION,
                                tr(keys::CONTEXT_UNPIN_FROM_TOP),
                                move |cx| {
                                    let _ = owner.update(cx, |this, cx| {
                                        let can_pin = this
                                            .session()
                                            .and_then(|session| session.chats.get(&chat_id.0))
                                            .is_some_and(|chat| chat.can_pin_messages());
                                        if this.open_chat_id() != Some(chat_id)
                                            || !this.pinned_list_open_for(chat_id)
                                            || !can_pin
                                        {
                                            return;
                                        }
                                        this.set_pinned_list_open(chat_id, false);
                                        this.unpin_all_messages(chat_id, cx);
                                    });
                                },
                            );
                        }),
                )
            } else {
                menu.item(PopupMenuItem::new(tr(keys::PINNED_HIDE_ALL)).on_click(
                    move |_, window, cx| {
                        window.focus(&trigger, cx);
                        confirm_hide_pinned(window, cx, owner.clone(), chat_id, newest);
                    },
                ))
            }
        })
}

/// The pinned bar's close button for a lone pin: unpins it, or for readers
/// hides the bar. Built in a frame of its own, like `lean_buttons`.
fn pinned_bar_close_button(
    can_pin: bool,
    chat_id: ChatId,
    message_id: MessageId,
    newest: MessageId,
    cx: &mut Context<QuillApp>,
) -> AnyElement {
    Button::new("pinned-bar-close")
        .icon(gpui_kit::assets::IconName::X)
        .ghost()
        .small()
        .tooltip(if can_pin {
            tr(keys::CONTEXT_UNPIN_FROM_TOP)
        } else {
            tr(keys::Q_CHAT_HIDE)
        })
        .accessibility_label(if can_pin {
            tr(keys::Q_CHAT_UNPIN_MESSAGE)
        } else {
            tr(keys::Q_CHAT_HIDE_PINNED_MESSAGE)
        })
        .on_click(cx.listener(move |this, _, window, cx| {
            let app = this.scoped_app(cx);
            if can_pin {
                confirm(
                    window,
                    cx,
                    tr(keys::PINNED_UNPIN_SURE),
                    tr(keys::CONTEXT_UNPIN_FROM_TOP),
                    move |cx| {
                        let _ = app.update(cx, |this, cx| {
                            this.unpin_from_banner(chat_id, message_id, cx);
                        });
                    },
                );
            } else {
                confirm_hide_pinned(window, cx, app, chat_id, newest);
            }
        }))
        .into_any_element()
}

/// The pinned bar's list toggle when several messages are pinned.
fn pinned_bar_list_button(
    open: bool,
    searching: bool,
    chat_id: ChatId,
    count: usize,
    focus: &FocusHandle,
    cx: &mut Context<QuillApp>,
) -> AnyElement {
    let count = count.to_string();
    let label = tr_with(keys::Q_CHAT_PINNED_MESSAGES_COUNT, &[("count", &count)]);
    Button::new("pinned-bar-list")
        .icon(gpui_kit::assets::IconName::List)
        .label(count)
        .ghost()
        .small()
        .selected(open)
        .aria_expanded(open)
        .disabled(searching)
        .track_focus(focus)
        .tooltip(tr(keys::Q_CHAT_PINNED_MESSAGES))
        .accessibility_label(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            let open = this.pinned_list_open_for(chat_id);
            this.set_pinned_list_open(chat_id, !open);
            cx.notify();
        }))
        .into_any_element()
}
