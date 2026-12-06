//! The colours of a chat row, chosen once from whether it is the open
//! chat's row and how the layout draws that row (`SelectedRow`): Classic's
//! tint, or Floating's tinted surface with a selection mark (docs/decisions/floating-layout.md).

use gpui_kit::Hsla;
use gpui_kit::component::theme::ThemeColor;
use quill::layout_style::SelectedRow;

use super::selected_secondary_fg;
use crate::ui::chat_theme::accent;

/// The open chat's row under the pointer (or the keyboard selection).
pub(in crate::ui) fn open_row_hover_fill(selected: SelectedRow, theme: &ThemeColor) -> Hsla {
    match selected {
        SelectedRow::Tint => theme.primary.opacity(0.3),
        SelectedRow::Card => floating_selection_fill(theme),
    }
}

/// The Floating selection stays subordinate to the conversation's accent.
pub(in crate::ui) fn floating_selection_fill(theme: &ThemeColor) -> Hsla {
    theme.sidebar.blend(theme.primary.opacity(0.20))
}

/// The open row's hover fill on a tinted row (a forum's topic rows keep
/// the tint in every layout).
pub(in crate::ui) fn tinted_open_row_hover_fill(theme: &ThemeColor) -> Hsla {
    open_row_hover_fill(SelectedRow::Tint, theme)
}

/// How a row's counters are coloured: their own colours, or inverted on a
/// solid accent row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) enum BadgeInk {
    Own,
    /// On a fill: the pill takes `text` as its fill and `fill` as its text.
    OnFill {
        fill: Hsla,
        text: Hsla,
    },
}

/// A badge fill and its label colour. Folder and chat counters share the palette.
pub(in crate::ui) fn unread_badge_colors(
    ink: BadgeInk,
    muted: bool,
    quiet_fill: Hsla,
    active_fill: Hsla,
    active_foreground: Hsla,
    surface: Hsla,
) -> (Hsla, Hsla) {
    use crate::ui::chat_theme::readable_on;
    let (fill, text) = match (ink, muted) {
        (BadgeInk::Own, true) => (quiet_fill, active_foreground),
        (BadgeInk::Own, false) => (active_fill, active_foreground),
        (BadgeInk::OnFill { fill, text }, true) => (text.opacity(0.7), fill),
        (BadgeInk::OnFill { fill, text }, false) => (text, fill),
    };
    // Resolve the fill over the host once so the foreground keeps its
    // contrast even when the list is laid over glass or a selection tint.
    let fill = surface.blend(readable_on(fill, surface, 3.0));
    (
        fill,
        readable_on(text, fill, quill::theme_colorize::WCAG_AA),
    )
}

/// Muted counts use the row's fill with a thin readable outline.
/// The outline carries the boundary contrast; the number has its own
/// stronger contrast target on the same surface.
pub(in crate::ui) fn muted_count_colors(
    ink: BadgeInk,
    preferred: Hsla,
    surface: Hsla,
) -> (Hsla, Hsla) {
    use crate::ui::chat_theme::readable_on;
    let preferred = match ink {
        BadgeInk::Own => preferred,
        BadgeInk::OnFill { text, .. } => text,
    };
    (
        surface.blend(readable_on(preferred.opacity(0.62), surface, 3.)),
        surface.blend(readable_on(
            preferred,
            surface,
            quill::theme_colorize::WCAG_AA,
        )),
    )
}

/// A chat row's colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct RowInk {
    pub fill: Hsla,
    /// The open row's hover and pressed fills; a row that is not open
    /// takes the list's own (`pressable`).
    pub open_hover: Option<(Hsla, Hsla)>,
    /// The title's colour, where the row sets one.
    pub title: Option<Hsla>,
    /// A narrow leading mark for the open chat on a Floating card.
    pub selection_mark: Option<Hsla>,
    /// Time, preview and glyphs.
    pub secondary: Hsla,
    /// The preview's sender name.
    pub sender: Hsla,
    /// The typing line.
    pub activity: Hsla,
    /// The ring that parts the online dot from the photo.
    pub ring: Hsla,
    pub badges: BadgeInk,
}

impl RowInk {
    /// `rest_fill` is a row's fill when it is not open (the list's, or
    /// clear on a glass card); `muted_fg` its secondary text.
    pub(in crate::ui) fn of(
        open: bool,
        selected: SelectedRow,
        rest_fill: Hsla,
        muted_fg: Hsla,
        theme: &ThemeColor,
    ) -> Self {
        match (open, selected) {
            (false, _) => Self {
                fill: rest_fill,
                open_hover: None,
                title: None,
                selection_mark: None,
                secondary: muted_fg,
                sender: accent().into(),
                activity: theme.primary,
                ring: theme.sidebar,
                badges: BadgeInk::Own,
            },
            (true, SelectedRow::Tint) => {
                let secondary = selected_secondary_fg(theme.foreground);
                Self {
                    fill: theme.primary.opacity(0.25),
                    open_hover: Some((
                        open_row_hover_fill(selected, theme),
                        theme.primary.opacity(0.4),
                    )),
                    title: None,
                    selection_mark: None,
                    secondary,
                    sender: secondary,
                    activity: theme.primary,
                    ring: theme.sidebar,
                    badges: BadgeInk::Own,
                }
            }
            (true, SelectedRow::Card) => {
                use crate::ui::chat_theme::readable_on;
                let fill = floating_selection_fill(theme);
                let title = readable_on(theme.sidebar_foreground, fill, 4.5);
                let secondary = readable_on(title.opacity(0.78), fill, 4.5);
                Self {
                    fill,
                    open_hover: Some((fill, fill)),
                    title: Some(title),
                    selection_mark: Some(readable_on(theme.primary, fill, 3.)),
                    secondary,
                    sender: secondary,
                    activity: title,
                    ring: fill,
                    badges: BadgeInk::Own,
                }
            }
        }
    }
}

impl RowInk {
    /// The ink of a row on a glass card, whose open row is a glass
    /// highlight: Classic's tint colours, but the lens is the open row's
    /// fill, so the row keeps the list's own (`rest_fill`) and no hover fill
    /// of its own.
    pub(in crate::ui) fn on_glass(
        open: bool,
        rest_fill: Hsla,
        muted_fg: Hsla,
        theme: &ThemeColor,
    ) -> Self {
        Self {
            fill: rest_fill,
            open_hover: None,
            ..Self::of(open, SelectedRow::Tint, rest_fill, muted_fg, theme)
        }
    }
}

#[cfg(test)]
#[path = "row_ink_tests.rs"]
mod tests;
