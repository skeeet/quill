//! Scroll positions of the shared-media grid tabs, owned by the app so a
//! tab keeps its place across re-renders (the grid is a virtual list, whose
//! scroll handle would otherwise start over every frame).
//!
//! A position belongs to the page it was made on: when the tab shows a
//! different first page (another chat, a date jump, Show latest) the handle
//! goes back to the top. Load more only appends, so it keeps the position.
#![deny(clippy::indexing_slicing)]

use gpui_kit::component::*;
use gpui_kit::{Pixels, Point, ScrollHandle, point, px};
use quill::ids::MessageId;
use quill::state::{GridLayout, GridRow, SharedMediaItem, SharedMediaTab, SharedMediaTabState};
use std::cell::Cell;
use std::rc::Rc;

/// What identifies the list a tab shows: its chat, the date it was
/// reloaded from and the search it answers. Not its items: a deleted or a
/// new newest item is the same list, and keeps its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PageKey {
    pub chat: i64,
    pub anchor_day: Option<i64>,
    /// The search query, hashed (empty for the plain list).
    pub query: u64,
    /// The tab's list epoch: a gallery closed and opened again, or a fetch
    /// that starts the list over, is a new page even for the same chat.
    pub epoch: u64,
}

impl PageKey {
    pub(crate) fn of(chat: Option<quill::ids::ChatId>, state: &SharedMediaTabState) -> Self {
        use std::hash::{Hash, Hasher};
        let mut query = std::collections::hash_map::DefaultHasher::new();
        state.query.hash(&mut query);
        Self {
            chat: chat.map_or(0, |chat| chat.0),
            anchor_day: state.anchor_day,
            query: query.finish(),
            epoch: state.list_epoch,
        }
    }
}

/// A grid tab's place: its scroll and the page it belongs to, one value.
struct GridTab {
    scroll: VirtualListScrollHandle,
    page: Cell<Option<PageKey>>,
    width: Rc<Cell<Pixels>>,
    geometry: Cell<Option<GridGeometry>>,
}

struct GridGeometry {
    layout: GridLayout,
    rows: Vec<(Pixels, MessageId)>,
}

impl GridGeometry {
    fn new(layout: GridLayout, rows: &[GridRow], items: &[SharedMediaItem]) -> Self {
        let mut top = px(0.);
        let anchors = rows
            .iter()
            .filter_map(|row| {
                let y = top;
                top += px(row.height(&layout));
                match row {
                    GridRow::Tiles { start, .. } => {
                        items.get(*start).map(|item| (y, item.message_id))
                    }
                    _ => None,
                }
            })
            .collect();
        Self {
            layout,
            rows: anchors,
        }
    }

    fn reflow_offset(
        &self,
        scroll_top: Pixels,
        layout: GridLayout,
        rows: &[GridRow],
        items: &[SharedMediaItem],
    ) -> Option<Pixels> {
        if scroll_top <= px(0.) || self.layout == layout {
            return None;
        }
        let (old_top, anchor) = self
            .rows
            .iter()
            .find(|(y, _)| *y + px(self.layout.row_height()) > scroll_top)?;
        let index = items.iter().position(|item| item.message_id == *anchor)?;
        let mut y = px(0.);
        for row in rows {
            if let GridRow::Tiles { start, end } = *row
                && (start..end).contains(&index)
            {
                let inset = (scroll_top - *old_top).clamp(px(0.), px(layout.row_height() - 1.));
                return Some(-(y + inset));
            }
            y += px(row.height(&layout));
        }
        None
    }
}

/// A month-sectioned list tab's place (files, links, voice, music): its
/// scroll and the page it belongs to, one value, so another chat's list
/// starts at the top.
struct ListTab {
    scroll: ScrollHandle,
    page: Cell<Option<PageKey>>,
}

impl ListTab {
    fn for_page(&self, key: PageKey) -> &ScrollHandle {
        if self.page.get() != Some(key) {
            self.scroll.set_offset(Point::new(px(0.), px(0.)));
            self.page.set(Some(key));
        }
        &self.scroll
    }
}

pub(crate) struct SharedMediaGridUi {
    grid: [GridTab; SharedMediaTab::COUNT],
    list: [ListTab; SharedMediaTab::COUNT],
}

impl crate::ui::on_screen::Farewell for SharedMediaGridUi {}

impl SharedMediaGridUi {
    pub(crate) fn new() -> Self {
        Self {
            grid: std::array::from_fn(|_| GridTab {
                scroll: VirtualListScrollHandle::new(),
                page: Cell::new(None),
                width: Rc::new(Cell::new(px(super::shell_layout::SHARED_MEDIA_PANEL_WIDTH))),
                geometry: Cell::new(None),
            }),
            list: std::array::from_fn(|_| ListTab {
                scroll: ScrollHandle::new(),
                page: Cell::new(None),
            }),
        }
    }

    /// A list tab's scroll handle for the page `key`, back at the top when
    /// the tab last drew another page.
    pub(super) fn list_scroll(&self, tab: SharedMediaTab, key: PageKey) -> Option<&ScrollHandle> {
        Some(self.list.get(tab.index())?.for_page(key))
    }

    pub(super) fn width(&self, tab: SharedMediaTab) -> Option<Rc<Cell<Pixels>>> {
        self.grid.get(tab.index()).map(|tab| Rc::clone(&tab.width))
    }

    /// Preserve the leading visible photo when a different column count
    /// or tile size changes the position of its row.
    pub(super) fn scroll(
        &self,
        tab: SharedMediaTab,
        key: PageKey,
        layout: GridLayout,
        rows: &[GridRow],
        items: &[SharedMediaItem],
    ) -> Option<&VirtualListScrollHandle> {
        let tab = self.grid.get(tab.index())?;
        let offset = tab.scroll.offset();
        let previous = tab
            .geometry
            .replace(Some(GridGeometry::new(layout, rows, items)));
        if tab.page.replace(Some(key)) != Some(key) {
            tab.scroll.set_offset(point(px(0.), px(0.)));
        } else if let Some(y) =
            previous.and_then(|old| old.reflow_offset(-offset.y, layout, rows, items))
        {
            tab.scroll.set_offset(point(offset.x, y));
        }
        Some(&tab.scroll)
    }

    #[cfg(test)]
    #[cfg(feature = "demo-capture")]
    pub(super) fn scroll_down(&self, tab: SharedMediaTab, by: f32) {
        if let Some(tab) = self.grid.get(tab.index()) {
            tab.scroll.set_offset(Point::new(px(0.), px(-by)));
        }
    }

    #[cfg(test)]
    #[cfg(feature = "demo-capture")]
    pub(super) fn offset_y(&self, tab: SharedMediaTab) -> Option<gpui_kit::Pixels> {
        self.grid.get(tab.index()).map(|tab| tab.scroll.offset().y)
    }
}

#[cfg(test)]
mod tests {
    use super::{PageKey, SharedMediaGridUi};
    use gpui_kit::{Point, px};
    use quill::state::SharedMediaTab;

    fn key(chat: i64) -> PageKey {
        PageKey {
            chat,
            anchor_day: None,
            query: 0,
            epoch: 0,
        }
    }

    /// Another chat's Files list starts at the top.
    #[test]
    fn a_list_tab_starts_over_on_another_chats_page() {
        let ui = SharedMediaGridUi::new();
        let tab = SharedMediaTab::Files;
        let Some(scroll) = ui.list_scroll(tab, key(1)) else {
            panic!("the Files tab has a list");
        };
        scroll.set_offset(Point::new(px(0.), px(-300.)));
        let Some(scroll) = ui.list_scroll(tab, key(1)) else {
            panic!("the Files tab has a list");
        };
        assert_eq!(
            scroll.offset().y,
            px(-300.),
            "the same page keeps its place"
        );
        let Some(scroll) = ui.list_scroll(tab, key(2)) else {
            panic!("the Files tab has a list");
        };
        assert_eq!(
            scroll.offset().y,
            px(0.),
            "another chat's list is at the top"
        );
    }

    /// Closing the gallery and opening the same chat again restamps its
    /// tabs: the list starts at the top.
    #[test]
    fn a_reopened_gallery_of_the_same_chat_is_a_new_page() {
        use quill::state::SharedMediaTabState;
        let ui = SharedMediaGridUi::new();
        let tab = SharedMediaTab::Files;
        let mut state = SharedMediaTabState::default();
        let chat = Some(quill::ids::ChatId(1));
        let Some(scroll) = ui.list_scroll(tab, PageKey::of(chat, &state)) else {
            panic!("the Files tab has a list");
        };
        scroll.set_offset(Point::new(px(0.), px(-300.)));
        state.list_epoch += 1;
        let Some(scroll) = ui.list_scroll(tab, PageKey::of(chat, &state)) else {
            panic!("the Files tab has a list");
        };
        assert_eq!(scroll.offset().y, px(0.));
    }

    /// Deleting the newest file is the same list: it keeps its place. A
    /// search is another list.
    #[test]
    fn the_same_list_keeps_its_place_when_its_newest_item_goes() {
        use quill::state::SharedMediaTabState;
        let ui = SharedMediaGridUi::new();
        let tab = SharedMediaTab::Files;
        let mut state = SharedMediaTabState::default();
        let chat = Some(quill::ids::ChatId(1));
        let Some(scroll) = ui.list_scroll(tab, PageKey::of(chat, &state)) else {
            panic!("the Files tab has a list");
        };
        scroll.set_offset(Point::new(px(0.), px(-300.)));
        state.items.clear();
        state.total_count -= 1;
        let Some(scroll) = ui.list_scroll(tab, PageKey::of(chat, &state)) else {
            panic!("the Files tab has a list");
        };
        assert_eq!(scroll.offset().y, px(-300.), "the place stays");
        state.query = "report".into();
        let Some(scroll) = ui.list_scroll(tab, PageKey::of(chat, &state)) else {
            panic!("the Files tab has a list");
        };
        assert_eq!(scroll.offset().y, px(0.), "a search starts at the top");
    }
}
