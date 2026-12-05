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

pub(super) struct PeerGlyph {
    icon: IconName,
    color: Hsla,
    pub(super) label: &'static str,
}

/// Quiet metadata beside the preview. Identity badges such as verification
/// remain beside the title. Keeping type and mute here gives titles one
/// leading edge regardless of peer type.
pub(super) fn peer_glyphs(
    chat: &ChatSummary,
    kind_icon: Option<IconName>,
    muted_fg: Hsla,
) -> [Option<PeerGlyph>; 2] {
    let kind = match (&chat.kind, kind_icon) {
        (ChatKind::Secret { .. }, _) => Some(PeerGlyph {
            icon: IconName::Lock,
            color: success().into(),
            label: tr(keys::Q_PEOPLE_SECRET_CHAT),
        }),
        (_, Some(icon)) => Some(PeerGlyph {
            icon,
            color: muted_fg,
            label: tr(match icon {
                IconName::Megaphone => keys::Q_MISC_CHANNEL,
                IconName::Users => keys::Q_MISC_GROUP,
                _ => keys::Q_MEDIA_BOT,
            }),
        }),
        _ => None,
    };
    let mute = chat.is_muted().then(|| PeerGlyph {
        icon: IconName::BellOff,
        color: muted_fg,
        label: tr(keys::FILTERS_TYPE_NO_MUTED),
    });
    [kind, mute]
}

pub(super) fn trailing_preview_metadata(
    glyphs: [Option<PeerGlyph>; 2],
    receipt: Option<IconName>,
    muted_fg: Hsla,
    badges: Option<AnyElement>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_none()
        .gap_1()
        .items_center()
        .children(
            glyphs
                .into_iter()
                .flatten()
                .map(|glyph| row_glyph(glyph.icon, glyph.color)),
        )
        .when_some(receipt, |lane, icon| lane.child(row_glyph(icon, muted_fg)))
        .children(badges)
}
