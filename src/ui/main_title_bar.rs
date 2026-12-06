//! The main window's title bar: Quill's frame (`window_frame::FrameTitleBar`)
//! with the caption, the update button, Search, and in the offline demos the
//! auth-cycling button.
#![deny(clippy::indexing_slicing)]

use super::app::{PaneMode, QuillApp};
use super::window_frame::FrameTitleBar;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::AppMenuBar;
use gpui_kit::component::{ActiveTheme, Sizable, Size, StyledExt};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use quill::lang::{keys, tr};
use quill::layout_style::Look;

/// `control` sizes the bar's buttons with the density
/// (`QuillApp::control_size`); the bar's own height follows it through the
/// kit theme (`Theme::title_bar_height`).
pub(super) fn main_title_bar(
    mode: PaneMode,
    control: Size,
    search_trigger: Option<FocusHandle>,
    update: Option<AnyElement>,
    menu_bar: Option<Entity<AppMenuBar>>,
    strip: Look,
    actions: super::chrome::frames::StripActions,
    cx: &mut Context<QuillApp>,
) -> impl IntoElement {
    let title = "Quill";
    let show_cycle = mode == PaneMode::Synthetic;
    let other_actions = (update.is_some() || show_cycle).then(|| {
        actions.frame(
            div()
                .flex()
                .gap_2()
                .items_center()
                .children(update)
                .when(show_cycle, |this| {
                    this.child(
                        Button::new("cycle-auth")
                            .icon(IconName::RotateCcw)
                            .ghost()
                            .with_size(control)
                            .tooltip(tr(keys::Q_MISC_CYCLE_AUTH_STATE))
                            .accessibility_label(tr(keys::Q_MISC_CYCLE_AUTH_STATE))
                            .on_click(cx.listener(|this, _, _, cx| this.cycle_auth(cx))),
                    )
                }),
            cx.theme(),
        )
    });
    // kit Phase 7: kit `TitleBar` — native-feel chrome (drag, double-click
    // zoom, Linux min/max/close, macOS traffic-light inset) in theme tokens.
    // The caption + action buttons ride as its children.
    FrameTitleBar::new()
        .strip(strip)
        .on_close_window(cx.listener(|this, _, window, cx| {
            this.exit_after_exports(super::export_quit::quit_app, window, cx);
        }))
        .caption(super::chrome::frames::app_caption(
            div()
                .font_semibold()
                .text_sm()
                .child(title)
                .into_any_element(),
            strip,
        ))
        .when_some(menu_bar, |bar, menu| bar.menu(menu))
        .child(
            div()
                .flex()
                .gap_2()
                .items_center()
                .flex_none()
                .map(|row| actions.inset(row))
                .children(other_actions)
                .when_some(
                    search_trigger.filter(|_| mode == PaneMode::Ready),
                    |this, trigger| {
                        let label = tr(keys::Q_CHAT_SEARCH_CHATS_AND_MESSAGES);
                        this.child(
                            Button::new("search")
                                .track_focus(&trigger)
                                .icon(IconName::Search)
                                .ghost()
                                .with_size(control)
                                .map(|button| {
                                    actions.search_button(button, tr(keys::Q_CHAT_SEARCH))
                                })
                                .tooltip(label)
                                .accessibility_label(label)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_search_from_title(window, cx);
                                })),
                        )
                    },
                ),
        )
}
