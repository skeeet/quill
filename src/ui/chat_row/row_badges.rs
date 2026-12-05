//! The counters at the trailing edge of a chat row: ♥ reactions, @ mentions,
//! then the unread counter (or the pin mark), in TGX's order.
#![deny(clippy::indexing_slicing)]

use super::*;

/// `id` keys the unread pill; `pinned` shows the pin mark when nothing is
/// counted. Chat rows and forum topic rows share it.
#[allow(clippy::too_many_arguments)]
pub(in crate::ui) fn row_badges(
    id: ElementId,
    pinned: bool,
    ink: BadgeInk,
    surface: Hsla,
    muted_fg: Hsla,
    muted: bool,
    unread_indicator: Option<(i32, bool)>,
    has_reactions: bool,
    has_mentions: bool,
    badge_scale: f32,
) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_1()
        .when(has_reactions, |this| this.child(reaction_badge(muted)))
        .when(has_mentions, |this| this.child(mention_badge(ink)))
        .map(|this| match unread_indicator {
            Some((count, dot)) => this.child(unread_pill(
                id,
                count,
                dot,
                muted,
                ink,
                surface,
                badge_scale,
            )),
            None if pinned && !has_mentions && !has_reactions => {
                this.child(row_glyph(IconName::Pin, muted_fg))
            }
            None => this,
        })
}

/// Keep the row's status available to accessibility even when the routine
/// peer-type and mute glyphs are hidden from the compact metadata lane.
pub(super) fn peer_description(
    chat: &ChatSummary,
    kind_icon: Option<IconName>,
    unread: Option<(i32, bool)>,
) -> String {
    let kind = match (&chat.kind, kind_icon) {
        (ChatKind::Secret { .. }, _) => Some(keys::Q_PEOPLE_SECRET_CHAT),
        (_, Some(IconName::Megaphone)) => Some(keys::Q_MISC_CHANNEL),
        (_, Some(IconName::Users)) => Some(keys::Q_MISC_GROUP),
        (_, Some(_)) => Some(keys::Q_MEDIA_BOT),
        (_, None) => None,
    };
    let unread = unread.map(|(count, dot)| unread_description(count, dot));
    let mentions = (chat.unread_mention_count > 0).then(|| {
        quill::lang::trn(
            keys::Q_PEOPLE_TOPIC_INFO_MENTIONS_COUNT,
            chat.unread_mention_count,
        )
    });
    [
        kind.map(|key| tr(key).to_owned()),
        chat.is_muted()
            .then(|| tr(keys::FILTERS_TYPE_NO_MUTED).to_owned()),
        unread,
        mentions,
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

pub(super) fn unread_description(count: i32, dot: bool) -> String {
    if dot {
        tr(keys::Q_CHATLIST_MARKED_AS_UNREAD_2).into()
    } else {
        tr_with(
            keys::Q_CHATLIST_UNREAD_COUNT,
            &[("count", &count.to_string())],
        )
    }
}

pub(super) fn trailing_preview_metadata(
    chat_id: ChatId,
    secret: bool,
    receipt: Option<IconName>,
    muted_fg: Hsla,
    badges: Option<AnyElement>,
) -> impl IntoElement {
    div()
        .id(("chat-row-metadata", chat_id.0 as u64))
        .test_support()
        .flex()
        .flex_none()
        .gap_1()
        .items_center()
        .when(secret, |lane| {
            lane.child(row_glyph(IconName::Lock, success().into()))
        })
        .when_some(receipt, |lane, icon| lane.child(row_glyph(icon, muted_fg)))
        .children(badges)
}
