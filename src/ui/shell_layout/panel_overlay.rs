//! Focus and dismissal for a Floating inspector that cannot dock.

use super::{PanelPane, ShellLayout};
use crate::ui::app::QuillApp;
use crate::ui::dismiss_layer::DismissLayer;
use crate::ui::on_screen::ScreenEpoch;
use crate::ui::sidebar_reveal::Peek;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;
use quill::lang::{keys, tr};
use quill::state::InfoPanelTarget;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Info(InfoPanelTarget),
    Downloads,
    SharedMedia,
    Playlist,
}

struct Presentation {
    panel: Panel,
    screen: ScreenEpoch,
    return_to: Option<WeakFocusHandle>,
}

#[derive(Default)]
enum Placement {
    #[default]
    Absent,
    Foreground(Presentation),
    BehindSidebar(Presentation),
}

pub(in crate::ui) struct PanelOverlay {
    pub(in crate::ui) scope: FocusHandle,
    pub(in crate::ui) info_close: FocusHandle,
    pub(in crate::ui) downloads_close: FocusHandle,
    pub(in crate::ui) media_close: FocusHandle,
    placement: Placement,
}

impl PanelOverlay {
    pub(in crate::ui) fn new(cx: &mut App) -> Self {
        Self {
            scope: cx.focus_handle(),
            info_close: cx.focus_handle(),
            downloads_close: cx.focus_handle(),
            media_close: cx.focus_handle(),
            placement: Placement::Absent,
        }
    }

    fn close_button(&self, panel: Panel) -> &FocusHandle {
        match panel {
            Panel::Info(_) => &self.info_close,
            Panel::Downloads => &self.downloads_close,
            Panel::SharedMedia | Panel::Playlist => &self.media_close,
        }
    }
}

impl QuillApp {
    fn top_side_panel(&self) -> Option<Panel> {
        let panels = self.open_panels();
        if panels.shared_media {
            Some(
                if self
                    .session()
                    .is_some_and(|session| session.media.shared_media.playlist_user().is_some())
                {
                    Panel::Playlist
                } else {
                    Panel::SharedMedia
                },
            )
        } else if panels.downloads {
            Some(Panel::Downloads)
        } else {
            panels.info.map(Panel::Info)
        }
    }

    pub(in crate::ui) fn panel_overlay_in_front(&self) -> bool {
        matches!(self.frame.panel_overlay.placement, Placement::Foreground(_))
    }

    /// An overlay enters ahead of the workspace. A drawer or Search opened
    /// over it takes focus until it closes. A docked inspector retains its
    /// visible control and releases the Tab scope.
    pub(super) fn settle_panel_overlay_focus(
        &mut self,
        layout: &ShellLayout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placement = std::mem::take(&mut self.frame.panel_overlay.placement);
        let (previous, was_covered) = match placement {
            Placement::Absent => (None, false),
            Placement::Foreground(open) => (Some(open), false),
            Placement::BehindSidebar(open) => (Some(open), true),
        };
        let top = self.top_side_panel();
        let sidebar_overlay = layout.list_column_hidden()
            && (self.search_is_open()
                || (layout.drawer() && self.frame.sidebar.pointer() == Peek::Held));
        let Some(panel) = top.filter(|_| matches!(layout.panels, PanelPane::Over(_))) else {
            if let Some(previous) = previous
                && self.frame.panel_overlay.scope.contains_focused(window, cx)
            {
                if let Some(top) = top.filter(|_| layout.panels != PanelPane::Hidden) {
                    window.focus(self.frame.panel_overlay.close_button(top), cx);
                } else {
                    self.restore_panel_origin(previous, layout, sidebar_overlay, window, cx);
                }
            }
            return;
        };

        let same_panel = previous
            .as_ref()
            .is_some_and(|open| open.panel == panel && open.screen == self.screen_epoch());
        let search_focus = self.search_ui.input.read(cx).focus_handle(cx);
        let sidebar_has_focus = self.focus_sidebar.contains_focused(window, cx)
            || self.focus_sidebar.is_focused(window)
            || self.frame.sidebar_drawer_focus.contains_focused(window, cx);
        let sidebar_in_front = sidebar_overlay
            && (self.search_is_open() || (same_panel && (was_covered || sidebar_has_focus)));
        let mut open = previous
            .filter(|open| open.screen == self.screen_epoch())
            .unwrap_or_else(|| Presentation {
                panel,
                screen: self.screen_epoch(),
                return_to: window.focused(cx).map(|handle| handle.downgrade()),
            });
        open.panel = panel;
        self.frame.panel_overlay.placement = if sidebar_in_front {
            Placement::BehindSidebar(open)
        } else {
            if !same_panel
                || was_covered
                || !self.frame.panel_overlay.scope.is_rendered(window)
                || search_focus.is_focused(window)
            {
                window.focus(self.frame.panel_overlay.close_button(panel), cx);
            }
            Placement::Foreground(open)
        };
    }

    fn restore_panel_origin(
        &mut self,
        previous: Presentation,
        layout: &ShellLayout,
        sidebar_overlay: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let overlay = &self.frame.panel_overlay.scope;
        let sidebar = &self.frame.sidebar_drawer_focus;
        if previous.screen == self.screen_epoch()
            && let Some(target) = previous.return_to.and_then(|handle| handle.upgrade())
            && target.is_rendered(window)
            && !overlay.contains(&target, window)
            && (!sidebar_overlay || sidebar.contains(&target, window))
        {
            window.focus(&target, cx);
        } else if sidebar_overlay
            || (layout.list.is_some() && !layout.list_column_hidden()) && !layout.chat
        {
            window.focus(&self.focus_sidebar, cx);
        } else if layout.chat && self.open_chat_id().is_some() {
            if self.composer_available(self.pane_mode()) {
                self.focus_opened_chat(window, cx);
            } else {
                window.focus(&self.message_ui.history_focus, cx);
            }
        }
    }

    pub(in crate::ui) fn dismiss_panel_overlay(&mut self, cx: &mut Context<Self>) {
        match self.top_side_panel() {
            Some(Panel::Info(_)) => self.close_info_panel(cx),
            Some(Panel::Downloads) => {
                self.close_downloads_panel();
                cx.notify();
            }
            Some(Panel::SharedMedia) => self.close_shared_media_ui(cx),
            Some(Panel::Playlist) => self.close_playlist_ui(cx),
            None => {}
        }
    }

    pub(super) fn panel_overlay(
        &self,
        row: Stateful<Div>,
        width: f32,
        gutter: f32,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let panel = self.top_side_panel()?;
        let label = match panel {
            Panel::Info(target) => self.info_panel_title(target)?,
            Panel::Downloads => tr(keys::ALL_DOWNLOADS),
            Panel::SharedMedia => tr(keys::Q_OPS_SHARED_MEDIA),
            Panel::Playlist => tr(keys::MEDIA_SAVED_MUSIC_TITLE),
        };
        let chrome = self.chrome();
        let card = div()
            .id("side-panels-over")
            .debug_selector(|| "side-panels-over".into())
            .absolute()
            .top(px(gutter))
            .bottom(px(gutter))
            .right(px(gutter))
            .w(px(width))
            .child(crate::ui::chrome::frames::card(
                row.size_full(),
                &chrome,
                cx.theme(),
                self.card_glass(cx).as_ref(),
            ));
        Some(
            DismissLayer::new(
                "floating-inspector-layer",
                cx.listener(|this, _, _, cx| this.dismiss_panel_overlay(cx)),
            )
            .layer(|layer| {
                let scrim = crate::ui::chrome::frames::drawer_scrim(&chrome, 1.);
                let layer = layer.role(Role::Dialog).aria_label(label);
                if let Some(scrim) = scrim {
                    layer.bg(scrim)
                } else {
                    layer
                }
            })
            .content(card)
            .focus_trap("floating-inspector-focus", &self.frame.panel_overlay.scope),
        )
    }
}
