//! The buttons under a profile's name (tdesktop `TopBar::setupActions` in
//! `info_profile_top_bar.cpp`): Message or Join, Mute, then at most three
//! of Call, Discuss, Manage, Video chat, Gift, Report and Leave, then
//! More. Which buttons show is `quill::profile_actions`; this file turns
//! the session into its facts and wires each button to Quill's flow.
#![deny(clippy::indexing_slicing)]

use super::fitted_actions::{ProfileActionControl, ProfileActionStrip};
use crate::ui::app::QuillApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::*;
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::component::*;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use quill::ids::ChatId;
use quill::lang::{keys, tr, tr_with};
use quill::profile_actions::{ProfilePeerKind, ProfileTile, TileFacts, profile_tiles};
use quill::telegram::envelope::{
    ChatKind, MUTE_FOR_1_HOUR, MUTE_FOR_2_DAYS, MUTE_FOR_8_HOURS, MUTE_FOREVER,
};

pub(super) const TILE_HEIGHT: f32 = 58.;

/// Whose profile the row belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum ProfilePeer {
    User(i64),
    Chat(ChatId),
}

/// The profile's peer as the row and its More menu see it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct ProfileTarget {
    pub(in crate::ui) kind: ProfilePeerKind,
    /// The chat that Mute and the menu's chat entries act on (a user's
    /// private chat once it exists).
    pub(in crate::ui) chat: Option<ChatId>,
    pub(in crate::ui) user: Option<i64>,
}

impl QuillApp {
    pub(in crate::ui) fn profile_target(&self, peer: ProfilePeer) -> Option<ProfileTarget> {
        let session = self.session()?;
        match peer {
            ProfilePeer::User(user_id) => Some(ProfileTarget {
                kind: ProfilePeerKind::User {
                    is_bot: session.is_bot_user(user_id),
                },
                chat: session.private_chat_with(user_id),
                user: Some(user_id),
            }),
            ProfilePeer::Chat(chat_id) => {
                let kind = match session.chats.get(&chat_id.0)?.kind {
                    ChatKind::Private { user_id } => {
                        return self.profile_target(ProfilePeer::User(user_id.0));
                    }
                    ChatKind::BasicGroup { .. } => ProfilePeerKind::BasicGroup,
                    ChatKind::Supergroup {
                        is_channel: false, ..
                    } => ProfilePeerKind::Megagroup,
                    ChatKind::Supergroup {
                        is_channel: true, ..
                    } => ProfilePeerKind::Channel,
                    ChatKind::Secret { .. } | ChatKind::Unknown => return None,
                };
                Some(ProfileTarget {
                    kind,
                    chat: Some(chat_id),
                    user: None,
                })
            }
        }
    }

    /// Whether the viewer is in the group or channel (`amIn`); people are
    /// always "joined".
    pub(in crate::ui) fn profile_joined(&self, target: ProfileTarget) -> bool {
        match (target.user, target.chat, self.session()) {
            (Some(_), ..) => true,
            (None, Some(chat), Some(session)) => !session.chat_not_joined(chat),
            _ => false,
        }
    }

    /// tdesktop `EditPeerInfoBox::Available`: a bot the viewer owns, or a
    /// group or channel whose Edit box the viewer may open.
    pub(in crate::ui) fn profile_can_manage(&self, target: ProfileTarget) -> bool {
        let Some(session) = self.session() else {
            return false;
        };
        match (target.user, target.chat) {
            (Some(user_id), _) => session
                .user(user_id)
                .is_some_and(|user| user.is_bot && user.can_be_edited),
            (None, Some(chat)) => session.group_edit_box_available(chat),
            _ => false,
        }
    }

    /// tdesktop `CanSendStarGiftTo`: another person while Premium is sold,
    /// or a channel that takes gifts and that the viewer does not own.
    pub(in crate::ui) fn profile_can_gift(&self, target: ProfileTarget) -> bool {
        let Some(session) = self.session() else {
            return false;
        };
        match target.kind {
            ProfilePeerKind::User { is_bot: false } => {
                target.chat.is_some()
                    && target.user != session.my_user_id
                    && session.premium_possible()
            }
            ProfilePeerKind::Channel => target.chat.is_some_and(|chat| {
                !session.chat_is_owner(chat)
                    && session
                        .chat_supergroup(chat)
                        .and_then(|id| session.supergroup_full_info(id))
                        .is_some_and(|info| info.profile.can_send_gift)
            }),
            _ => false,
        }
    }

    /// Why the user cannot be called, when the privacy settings forbid it.
    fn profile_call_blocked_reason(&self, user_id: i64) -> Option<&'static str> {
        let extras = &self.session()?.user_full_info(user_id)?.extras;
        extras
            .calls_private
            .then(|| tr(keys::Q_PEOPLE_THIS_USERS_PRIVACY_SETTINGS_DONT))
    }

    fn profile_tile_facts(&self, target: ProfileTarget, has_menu: bool) -> TileFacts {
        let session = self.session();
        let chat = target
            .chat
            .and_then(|id| session.and_then(|s| s.chats.get(&id.0)));
        let can_call = target.user.is_some_and(|user_id| {
            session.is_some_and(|s| {
                Self::can_start_secret_chat_with(s, user_id)
                    && !s
                        .user_full_info(user_id)
                        .is_some_and(|info| info.extras.calls_blocked)
            })
        });
        let video_chat = chat.is_some_and(|chat| {
            chat.video_chat
                .as_ref()
                .is_some_and(|call| call.group_call_id != 0)
                || session.is_some_and(|s| s.chat_can_manage_video_chats(chat.id))
        });
        TileFacts {
            kind: target.kind,
            joined: self.profile_joined(target),
            has_chat: chat.is_some(),
            can_call,
            has_discussion: target
                .chat
                .is_some_and(|id| session.is_some_and(|s| s.discussion_chat_id(id).is_some())),
            can_manage: self.profile_can_manage(target),
            video_chat,
            can_gift: self.profile_can_gift(target),
            owner_or_admin: target
                .chat
                .is_some_and(|id| session.is_some_and(|s| s.chat_owner_or_admin(id))),
            has_menu,
            can_add_story: target.chat.is_some_and(|chat| self.can_post_story_to(chat)),
        }
    }

    /// The row under a profile's name, `None` when it has no buttons.
    pub(in crate::ui) fn profile_action_row(
        &self,
        peer: ProfilePeer,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        if let ProfilePeer::User(user_id) = peer
            && session.my_user_id == Some(user_id)
        {
            let edit = click_tile(
                "info-panel-edit-profile",
                IconName::Pencil,
                tr(keys::Q_PEOPLE_EDIT_PROFILE),
                cx,
                |this, window, cx| this.open_edit_profile_dialog(window, cx),
            );
            return Some(edit);
        }
        let target = self.profile_target(peer)?;
        let menu = self.profile_menu_model(target);
        let actions: Vec<_> =
            profile_tiles(&self.profile_tile_facts(target, !menu.entries.is_empty()))
                .into_iter()
                .filter(|kind| *kind != ProfileTile::More)
                .map(|kind| self.profile_tile(kind, target, cx))
                .collect();
        if actions.is_empty() && menu.entries.is_empty() {
            return None;
        }
        Some(
            ProfileActionStrip {
                actions,
                menu,
                owner: cx.entity().downgrade(),
                scope: self.scoped_app(cx),
            }
            .into_any_element(),
        )
    }

    fn profile_tile(
        &self,
        kind: ProfileTile,
        target: ProfileTarget,
        cx: &mut Context<Self>,
    ) -> ProfileActionControl {
        use ProfileTile::*;
        let summary = target.chat.and_then(|id| self.session()?.chats.get(&id.0));
        let muted =
            summary.is_some_and(|chat| self.session().is_some_and(|s| s.effective_muted(chat)));
        let (id, icon, label) = match kind {
            Message => (
                "info-panel-message",
                IconName::MessageSquare,
                tr(keys::PROFILE_ACTION_SHORT_MESSAGE),
            ),
            Join => (
                "info-panel-join",
                IconName::UserPlus,
                tr(keys::PROFILE_ACTION_SHORT_JOIN),
            ),
            Mute if muted => (
                "info-panel-mute",
                IconName::BellOff,
                tr(keys::PROFILE_ACTION_SHORT_UNMUTE),
            ),
            Mute => (
                "info-panel-mute",
                IconName::Bell,
                tr(keys::PROFILE_ACTION_SHORT_MUTE),
            ),
            AddStory => (
                "info-panel-add-story",
                IconName::CirclePlus,
                tr(keys::STORY_ADD_BUTTON),
            ),
            Call => (
                "info-panel-call",
                IconName::Phone,
                tr(keys::PROFILE_ACTION_SHORT_CALL),
            ),
            Discuss => (
                "info-panel-discuss",
                IconName::MessagesSquare,
                tr(keys::PROFILE_ACTION_SHORT_DISCUSS),
            ),
            Manage => (
                "info-panel-manage",
                IconName::Settings,
                tr(keys::PROFILE_ACTION_SHORT_MANAGE),
            ),
            VideoChat => (
                "info-panel-video-chat",
                IconName::Video,
                tr(keys::PROFILE_ACTION_SHORT_VIDEO_CHAT),
            ),
            LiveStream => (
                "info-panel-video-chat",
                IconName::Video,
                tr(keys::PROFILE_ACTION_SHORT_LIVE_STREAM),
            ),
            Gift => (
                "info-panel-gift",
                IconName::Gift,
                tr(keys::PROFILE_ACTION_SHORT_GIFT),
            ),
            Report => (
                "info-panel-report",
                IconName::Flag,
                tr(keys::PROFILE_ACTION_SHORT_REPORT),
            ),
            Leave => (
                "info-panel-leave",
                IconName::LogOut,
                tr(keys::PROFILE_ACTION_SHORT_LEAVE),
            ),
            More => (
                "info-panel-more",
                IconName::Ellipsis,
                tr(keys::PROFILE_ACTION_SHORT_MORE),
            ),
        };
        let disabled = if kind == Call {
            target
                .user
                .and_then(|user| self.profile_call_blocked_reason(user))
        } else {
            None
        };
        let button = tile(id, icon, label, cx)
            .when_some(disabled, |this, reason| this.disabled(true).tooltip(reason))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.run_profile_tile(kind, target, window, cx);
            }));
        let view = match (kind, target.chat) {
            (AddStory, Some(chat)) => div()
                .id("info-panel-add-story-drop")
                .w_full()
                .rounded_lg()
                .drag_over::<ExternalPaths>(|style, _, _, _| style.opacity(0.7))
                .on_drop(cx.listener(move |this, paths: &ExternalPaths, window, cx| {
                    this.dismiss_profile_modal();
                    this.start_new_story(chat, Some(paths.paths().to_vec()), window, cx);
                }))
                .child(button)
                .into_any_element(),
            (Mute, Some(chat)) => {
                let sound_off = summary.is_some_and(|summary| {
                    let settings = &summary.notification_settings;
                    !settings.use_default_sound && settings.sound_id == 0
                });
                let owner = cx.entity().downgrade();
                button
                    .context_menu(move |menu, _, _| mute_menu(menu, &owner, chat, muted, sound_off))
                    .into_any_element()
            }
            _ => button.into_any_element(),
        };
        ProfileActionControl {
            kind,
            label,
            icon,
            disabled: disabled.is_some(),
            view,
        }
    }

    pub(super) fn run_profile_tile(
        &mut self,
        kind: ProfileTile,
        target: ProfileTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use ProfileTile::*;
        match kind {
            Message => {
                if let Some(user) = target.user {
                    self.dismiss_profile_modal();
                    self.open_user_chat(user, window, cx);
                }
            }
            Join => {
                if let Some(chat) = target.chat {
                    self.join_channel(chat, cx);
                }
            }
            Mute => {
                if let Some(chat) = target.chat {
                    let muted = self.session().is_some_and(|session| {
                        session
                            .chats
                            .get(&chat.0)
                            .is_some_and(|summary| session.effective_muted(summary))
                    });
                    self.apply_chat_mute(chat, if muted { 0 } else { MUTE_FOREVER }, cx);
                }
            }
            AddStory => {
                if let Some(chat) = target.chat {
                    self.dismiss_profile_modal();
                    self.start_new_story(chat, None, window, cx);
                }
            }
            Call => {
                if let Some(user) = target.user
                    && self.profile_call_blocked_reason(user).is_none()
                {
                    self.start_call_for_user(user, false, cx);
                }
            }
            Discuss => self.open_profile_discussion(target.chat, window, cx),
            Manage => self.open_profile_manage(target, window, cx),
            VideoChat | LiveStream => {
                if let Some(chat) = target.chat {
                    self.start_or_join_video_chat(chat, window, cx);
                }
            }
            Gift => {
                if let Some(chat) = target.chat {
                    self.open_send_gift_for(chat, window, cx);
                }
            }
            Report => {
                if let Some(chat) = target.chat {
                    self.open_message_report(chat, Vec::new(), cx);
                }
            }
            Leave => {
                if let Some(chat) = target.chat {
                    self.leave_from_profile(chat, window, cx);
                }
            }
            More => {}
        }
    }

    /// Discuss and View discussion: the channel's linked group.
    pub(in crate::ui) fn open_profile_discussion(
        &mut self,
        chat: Option<ChatId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let discussion = chat.and_then(|id| self.session()?.discussion_chat_id(id));
        if let Some(discussion) = discussion {
            self.dismiss_profile_modal();
            self.select_listed_chat(ChatId(discussion), window, cx);
        }
    }

    /// Manage: the bot's edit screen or the group or channel's Edit box.
    pub(in crate::ui) fn open_profile_manage(
        &mut self,
        target: ProfileTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (target.user, target.chat) {
            (Some(bot_id), _) => self.open_bot_edit(bot_id, window, cx),
            (None, Some(chat_id)) => self.open_group_edit_box(chat_id, window, cx),
            _ => {}
        }
    }

    /// Leave: an owner first picks who inherits, everyone else confirms.
    pub(in crate::ui) fn leave_from_profile(
        &mut self,
        chat_id: ChatId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.open_owner_leave(chat_id, window, cx) {
            self.open_group_confirm(crate::ui::GroupConfirmAction::LeaveChat { chat_id }, cx);
        }
    }
}

/// A tile whose click runs `run` on the app.
fn click_tile(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    cx: &mut Context<QuillApp>,
    run: impl Fn(&mut QuillApp, &mut Window, &mut Context<QuillApp>) + 'static,
) -> AnyElement {
    tile(id, icon, label, cx)
        .on_click(cx.listener(move |this, _, window, cx| run(this, window, cx)))
        .into_any_element()
}

/// One labeled button of the row.
pub(super) fn tile(id: &'static str, icon: IconName, label: &'static str, cx: &App) -> Button {
    Button::new(id)
        .secondary()
        .rounded(ButtonRounded::Large)
        .w_full()
        .px_1()
        .h(px(TILE_HEIGHT))
        .accessibility_label(label)
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .child(Icon::new(icon).size(px(18.)).text_color(cx.theme().primary))
                .child(
                    div()
                        .id("profile-action-label")
                        .test_support()
                        .text_xs()
                        .child(label),
                ),
        )
}

/// tdesktop `MuteMenu::FillMuteMenu`: Select tone, sound on or off, the
/// preset durations, Mute for..., then Mute forever or Unmute.
fn mute_menu(
    mut menu: PopupMenu,
    owner: &WeakEntity<QuillApp>,
    chat_id: ChatId,
    muted: bool,
    sound_off: bool,
) -> PopupMenu {
    let act = |owner: &WeakEntity<QuillApp>,
               f: fn(&mut QuillApp, ChatId, &mut Context<QuillApp>)| {
        let owner = owner.clone();
        move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
            let _ = owner.update(cx, |this, cx| f(this, chat_id, cx));
        }
    };
    menu = menu
        .item(
            PopupMenuItem::new(tr(keys::MUTE_MENU_SOUND_SELECT))
                .icon(IconName::Music)
                .on_click(act(owner, |this, chat_id, cx| {
                    this.dismiss_profile_modal();
                    this.open_mute_menu_for(chat_id, false, cx);
                })),
        )
        .item(
            PopupMenuItem::new(if sound_off {
                tr(keys::MUTE_MENU_SOUND_ON)
            } else {
                tr(keys::MUTE_MENU_SOUND_OFF)
            })
            .icon(if sound_off {
                IconName::Volume2
            } else {
                IconName::VolumeX
            })
            .on_click({
                let owner = owner.clone();
                move |_, _, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        let (use_default, sound_id) =
                            quill::mute_menu::sound_toggle_target(sound_off);
                        this.apply_chat_sound(chat_id, use_default, sound_id, cx);
                    });
                }
            }),
        );
    for seconds in [MUTE_FOR_1_HOUR, MUTE_FOR_8_HOURS, MUTE_FOR_2_DAYS] {
        let owner = owner.clone();
        menu = menu.item(
            PopupMenuItem::new(tr_with(
                keys::MUTE_MENU_DURATION_ANY,
                &[(
                    "duration",
                    quill::mute_menu::mute_period_text(seconds).as_str(),
                )],
            ))
            .icon(IconName::BellOff)
            .on_click(move |_, _, cx| {
                let _ = owner.update(cx, |this, cx| this.apply_chat_mute(chat_id, seconds, cx));
            }),
        );
    }
    menu.item(
        PopupMenuItem::new(tr(keys::MUTE_MENU_DURATION))
            .icon(IconName::Timer)
            .on_click(act(owner, |this, chat_id, cx| {
                this.dismiss_profile_modal();
                this.open_mute_menu_for(chat_id, true, cx);
            })),
    )
    .item(
        PopupMenuItem::new(if muted {
            tr(keys::MUTE_MENU_UNMUTE)
        } else {
            tr(keys::MUTE_MENU_DURATION_FOREVER)
        })
        .icon(if muted {
            IconName::Bell
        } else {
            IconName::BellOff
        })
        .on_click({
            let owner = owner.clone();
            move |_, _, cx| {
                let _ = owner.update(cx, |this, cx| {
                    this.apply_chat_mute(chat_id, if muted { 0 } else { MUTE_FOREVER }, cx);
                });
            }
        }),
    )
}
