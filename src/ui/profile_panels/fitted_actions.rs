//! The profile's action strip fits the actual panel width and font.

use super::action_row::{TILE_HEIGHT, tile};
use super::more_menu::{ProfileMenuModel, fill_profile_menu};
use crate::ui::app::QuillApp;
use crate::ui::chat_window::ScopedApp;
use gpui_base::LogicalStyledExt as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};
use gpui_kit::*;
use quill::lang::{keys, tr};
use quill::profile_actions::{ProfileMenuEntry, ProfileTile};

pub(super) struct ProfileActionControl {
    pub(super) kind: ProfileTile,
    pub(super) label: &'static str,
    pub(super) icon: IconName,
    pub(super) disabled: bool,
    pub(super) view: AnyElement,
}

pub(super) struct ProfileActionStrip {
    pub(super) actions: Vec<ProfileActionControl>,
    pub(super) menu: ProfileMenuModel,
    pub(super) owner: WeakEntity<QuillApp>,
    pub(super) scope: ScopedApp,
}

fn tile_width(label: &'static str, window: &Window) -> Pixels {
    let mut run = window.text_style().to_run(label.len());
    run.font.weight = FontWeight::MEDIUM;
    let font_size = rems(0.75).to_pixels(window.rem_size());
    let label_width = window
        .text_system()
        .shape_line(label.into(), font_size, &[run], None)
        .width;
    (label_width + rems(1.).to_pixels(window.rem_size())).max(px(44.))
}

fn duplicates(kind: ProfileTile, entry: ProfileMenuEntry) -> bool {
    matches!(
        (kind, entry),
        (ProfileTile::Manage, ProfileMenuEntry::Manage(_))
            | (ProfileTile::Discuss, ProfileMenuEntry::ViewDiscussion)
            | (ProfileTile::Gift, ProfileMenuEntry::SendGift)
            | (ProfileTile::Report, ProfileMenuEntry::Report)
            | (ProfileTile::Leave, ProfileMenuEntry::Leave { .. })
    )
}

impl Element for ProfileActionStrip {
    type RequestLayoutState = ();
    type PrepaintState = AnyElement;

    fn id(&self) -> Option<ElementId> {
        Some("profile-action-strip".into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = px(TILE_HEIGHT).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let gap = rems(0.375).to_pixels(window.rem_size());
        let more_label = tr(keys::PROFILE_ACTION_SHORT_MORE);
        let more_width = tile_width(more_label, window).min(bounds.size.width);
        let widths: Vec<_> = self
            .actions
            .iter()
            .map(|action| tile_width(action.label, window))
            .collect();
        let all_width: Pixels =
            widths.iter().copied().sum::<Pixels>() + gap * widths.len().saturating_sub(1) as f32;
        let shows_manage = self
            .actions
            .iter()
            .any(|action| action.kind == ProfileTile::Manage);
        let dedicated_menu_actions = self
            .menu
            .entries
            .iter()
            .any(|entry| !(shows_manage && matches!(entry, ProfileMenuEntry::Manage(_))));
        let mut remaining = if dedicated_menu_actions || all_width > bounds.size.width {
            bounds.size.width - more_width
        } else {
            bounds.size.width + gap
        };
        let mut row = div().flex_row_dir(cx).gap(gap).w_full().h_full();
        let mut moved = Vec::new();
        let mut menu = self.menu.clone();
        for (action, width) in std::mem::take(&mut self.actions).into_iter().zip(widths) {
            if width + gap <= remaining {
                remaining -= width + gap;
                if action.kind == ProfileTile::Manage {
                    menu.entries
                        .retain(|entry| !duplicates(action.kind, *entry));
                }
                row = row.child(div().flex_1().min_w(width).child(action.view));
            } else {
                remaining = px(0.);
                if !menu
                    .entries
                    .iter()
                    .any(|entry| duplicates(action.kind, *entry))
                {
                    moved.push((action.kind, action.label, action.icon, action.disabled));
                }
            }
        }
        if !moved.is_empty() || !menu.entries.is_empty() {
            let owner = self.owner.clone();
            let scope = self.scope.clone();
            let more = tile("info-panel-more", IconName::Ellipsis, more_label, cx).dropdown_menu(
                move |mut popup, window, cx| {
                    let target = menu.target;
                    for &(kind, label, icon, disabled) in &moved {
                        let scope = scope.clone();
                        popup = popup.item(
                            PopupMenuItem::new(label)
                                .icon(icon)
                                .disabled(disabled)
                                .on_click(move |_, window, cx| {
                                    let _ = scope.update(cx, |app, cx| {
                                        app.run_profile_tile(kind, target, window, cx)
                                    });
                                }),
                        );
                    }
                    if !moved.is_empty() && !menu.entries.is_empty() {
                        popup = popup.separator();
                    }
                    fill_profile_menu(popup, &menu, &owner, window, cx)
                },
            );
            row = row.child(div().flex_1().min_w(more_width).child(more));
        }
        let mut row = row.into_any_element();
        row.prepaint_as_root(bounds.origin, bounds.size.map(Into::into), window, cx);
        row
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        row: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        row.paint(window, cx);
    }
}
