//! Common global-search categories and the menu for the remaining categories.

use super::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenuItem};

fn primary_category(tab: SearchTab) -> bool {
    matches!(tab, SearchTab::Chats | SearchTab::Channels)
}

impl QuillApp {
    pub(in crate::ui) fn search_tab_strip(
        &self,
        active: SearchTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tabs = SearchTab::strip(self.has_downloads());
        let primary = tabs.iter().copied().filter(|tab| primary_category(*tab));
        let hidden: Vec<_> = tabs
            .iter()
            .copied()
            .filter(|tab| !primary_category(*tab))
            .collect();
        let label = if primary_category(active) {
            tr(keys::Q_CHAT_MORE)
        } else {
            active.label()
        };
        let categories = tr(keys::Q_CHAT_SEARCH_CATEGORIES);
        let owner = cx.entity().downgrade();
        let more =
            Self::filter_menu_button("search-categories", label.into(), !primary_category(active))
                .tooltip(categories)
                .accessibility_label(if primary_category(active) {
                    categories.to_owned()
                } else {
                    format!("{categories} — {label}")
                })
                .dropdown_menu(move |menu, _, _| {
                    hidden.iter().copied().fold(
                        menu.accessibility_label(categories).scrollable(true),
                        |menu, tab| {
                            let owner = owner.clone();
                            menu.item(
                                PopupMenuItem::new(tab.label())
                                    .checked(tab == active)
                                    .on_click(move |_, _, cx| {
                                        let _ = owner
                                            .update(cx, |app, cx| app.pick_search_tab(tab, cx));
                                    }),
                            )
                        },
                    )
                });
        div()
            .id("search-tabs")
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .children(primary.map(|tab| {
                self.filter_chip(
                    ("search-tab", tab as u64),
                    tab.label(),
                    tab == active,
                    move |this, _, cx| this.pick_search_tab(tab, cx),
                    cx,
                )
                .into_any_element()
            }))
            .child(more)
            .into_any_element()
    }

    /// Move the global search onto `tab`, keeping its query, dates, and
    /// archive scope.
    pub(in crate::ui) fn pick_search_tab(&mut self, tab: SearchTab, cx: &mut Context<Self>) {
        let current = self
            .session()
            .map(|s| s.search.search.filters)
            .unwrap_or_default();
        if SearchTab::of(&current) != tab {
            self.set_search_filters(tab.apply(current), cx);
        }
    }
}
