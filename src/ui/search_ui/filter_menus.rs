//! The narrowing of a typed search as two menu buttons in one row, the
//! way tdesktop puts its chat-type filter behind a popup on the results
//! bar: chat type and archive in one menu, the date window in the other.
//! They used to be three labelled rows of chips that pushed the results
//! half-way down the sidebar.
#![deny(clippy::indexing_slicing)]

use super::*;
use gpui_kit::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use quill::lang::{keys, tr};
use quill::search_filters::GlobalSearchFilters;

impl QuillApp {
    /// A menu button that reads quietly at its default and stands out once
    /// it narrows the search.
    pub(super) fn filter_menu_button(
        id: &'static str,
        label: SharedString,
        narrowed: bool,
    ) -> Button {
        let button = Button::new(id).label(label).xsmall().dropdown_caret(true);
        if narrowed {
            button.secondary()
        } else {
            button.ghost()
        }
    }

    fn edit_search_filters(
        owner: &WeakEntity<QuillApp>,
        edit: impl Fn(&mut GlobalSearchFilters) + 'static,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let owner = owner.clone();
        move |_, _, cx| {
            let _ = owner.update(cx, |this, cx| {
                let mut next = this
                    .session()
                    .map(|s| s.search.search.filters)
                    .unwrap_or_default();
                edit(&mut next);
                this.set_search_filters(next, cx);
            });
        }
    }

    /// "All chats ▾": the chat type (where the tab has one; Channels is a
    /// tab of its own) and From archive, tdesktop's menu.
    pub(super) fn search_type_menu(
        filters: GlobalSearchFilters,
        tab: SearchTab,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let label = if filters.archived && filters.chat_type() == SearchChatType::All {
            tr(keys::SEARCH_FILTER_FROM_ARCHIVE)
        } else {
            filters.chat_type().label()
        };
        let narrowed = filters.archived || filters.chat_type() != SearchChatType::All;
        let owner = cx.entity().downgrade();
        Self::filter_menu_button("search-filter-type", label.into(), narrowed).dropdown_menu(
            move |mut menu: PopupMenu, _, _| {
                menu = menu.item(
                    PopupMenuItem::new(tr(keys::SEARCH_FILTER_FROM_ARCHIVE))
                        .checked(filters.archived)
                        .on_click(Self::edit_search_filters(&owner, |f| {
                            f.archived = !f.archived
                        })),
                );
                if tab.has_chat_type() {
                    menu = menu.separator();
                    for kind in SearchChatType::ALL
                        .into_iter()
                        .filter(|kind| *kind != SearchChatType::Channels)
                    {
                        menu = menu.item(
                            PopupMenuItem::new(kind.label())
                                .checked(filters.chat_type() == kind)
                                .on_click(Self::edit_search_filters(&owner, move |f| {
                                    *f = f.with_chat_type(kind)
                                })),
                        );
                    }
                }
                menu
            },
        )
    }

    /// The accessible communities supply the named scopes for global search.
    pub(super) fn search_community_filter_menu(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let session = self.session()?;
        let selected = session.search.search.community_filter;
        let mut communities: Vec<_> = session
            .groups
            .communities
            .iter()
            .filter(|(_, community)| community.have_access)
            .map(|(id, community)| (*id, community.name.clone()))
            .collect();
        if communities.is_empty() {
            return None;
        }
        communities.sort_by_key(|(id, name)| (name.to_lowercase(), *id));
        let all_label = tr(keys::Q_CHAT_ALL_CHATS);
        let scope = tr(keys::Q_CHAT_SEARCH_COMMUNITY_SCOPE);
        let title = communities
            .iter()
            .find(|(id, _)| Some(*id) == selected)
            .map_or_else(
                || all_label.into(),
                |(_, name)| SharedString::from(name.clone()),
            );
        let owner = cx.entity().downgrade();
        let set_scope = move |community| {
            let owner = owner.clone();
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                let _ = owner.update(cx, |app, cx| app.set_search_community_filter(community, cx));
            }
        };
        let accessibility_label = format!("{scope} — {title}");
        Some(
            Self::filter_menu_button("search-community-filter", title, selected.is_some())
                .tooltip(scope)
                .accessibility_label(accessibility_label)
                .dropdown_menu(move |menu, _, _| {
                    let menu = menu.accessibility_label(scope).scrollable(true).item(
                        PopupMenuItem::new(all_label)
                            .checked(selected.is_none())
                            .on_click(set_scope(None)),
                    );
                    communities.iter().fold(menu, |menu, (id, name)| {
                        menu.item(
                            PopupMenuItem::new(name.clone())
                                .checked(selected == Some(*id))
                                .on_click(set_scope(Some(*id))),
                        )
                    })
                })
                .into_any_element(),
        )
    }

    /// "Any time ▾": the date window of `searchMessages`.
    pub(super) fn search_date_menu(
        filters: GlobalSearchFilters,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let owner = cx.entity().downgrade();
        let narrowed = filters.date != SearchDateRange::default();
        Self::filter_menu_button("search-filter-date", filters.date.label().into(), narrowed)
            .dropdown_menu(move |mut menu: PopupMenu, _, _| {
                for range in SearchDateRange::ALL {
                    menu = menu.item(
                        PopupMenuItem::new(range.label())
                            .checked(filters.date == range)
                            .on_click(Self::edit_search_filters(&owner, move |f| f.date = range)),
                    );
                }
                menu
            })
    }
}
