use super::*;
use crate::ui::chat_list_state::SidebarTab;
use crate::ui::search_state::GlobalSearchEntry;

impl QuillApp {
    /// The global search for `query` (a clicked hashtag outside its
    /// group), in the main window ([`Self::open_search_ui`]).
    pub(in crate::ui) fn open_global_search_for(
        &mut self,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let asked = query.to_string();
        if self.hand_to_main_window(cx, move |app, window, cx| {
            app.open_global_search_for(&asked, window, cx)
        }) {
            return;
        }
        self.open_search_ui(window, cx);
        self.search_ui
            .input
            .update(cx, |input, cx| input.set_value(query, window, cx));
        self.sync_search_query(query, cx);
    }

    /// Open the global search. It lives in the main window's sidebar
    /// (its field is the main window's own), so asked from a chat window
    /// (Cmd+K in an empty composer, a hashtag, a search chip) it opens
    /// there and that window comes forward: opened in place, the hidden
    /// main window switched to results and the chat window's typing went
    /// to a field it does not draw.
    pub(in crate::ui) fn open_search_ui(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.hand_to_main_window(cx, |app, window, cx| app.open_search_ui(window, cx)) {
            return;
        }
        if self.pane_mode() != PaneMode::Ready {
            return;
        }
        if !self.search_is_open() {
            self.search_ui.global_return.tab = self.chat_list.tab;
        }
        // The results take the place of the rows.
        self.chat_list.show_tab(SidebarTab::Chats);
        self.chat_list.leave_rows();
        if let Some(live) = self.live.as_mut() {
            match live.driver.open_search() {
                Ok(Some(_)) => self.set_note(StatusNote::silent(tr(keys::Q_CHAT_SEARCHING_2))),
                Ok(None) => self.set_note(StatusNote::silent(tr(
                    keys::Q_CHAT_SEARCH_CHATS_AND_MESSAGES,
                ))),
                Err(_) => self.set_note(StatusNote::error(tr(keys::Q_CHAT_COULD_NOT_SEARCH))),
            }
        } else if let Some(session) = self.demo_session.as_mut() {
            session.open_search();
            self.set_note(StatusNote::silent(tr(
                keys::Q_CHAT_SEARCH_CHATS_AND_MESSAGES,
            )));
        }
        self.search_ui
            .input
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub(in crate::ui) fn open_search_from_title(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_search_ui(window, cx);
        if self.search_is_open() {
            self.search_ui.global_return.entry = GlobalSearchEntry::TitleBar;
        }
    }

    pub(in crate::ui) fn close_search_ui(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            live.driver.close_search();
        } else if let Some(session) = self.demo_session.as_mut() {
            session.close_search();
        }
        if let Some(live) = self.live.as_mut() {
            live.driver.session.clear_story_search();
        } else if let Some(session) = self.demo_session.as_mut() {
            session.clear_story_search();
        }
        self.search_ui
            .input
            .update(cx, |input, cx| input.set_value("", window, cx));
        let back = std::mem::take(&mut self.search_ui.global_return);
        if back.tab != SidebarTab::Chats {
            self.chat_list.show_tab(back.tab);
            self.notify_sidebar(cx);
        }
        if back.tab != SidebarTab::Chats
            && back.entry == GlobalSearchEntry::Workspace
            && self.sidebar_navigation_visible()
        {
            window.focus(&self.focus_sidebar, cx);
        } else if self.global_search_fallback_visible() {
            if back.entry == GlobalSearchEntry::TitleBar || !self.shell_layout().chat {
                window.focus(&self.search_ui.title_trigger, cx);
            } else if self.composer_available(self.pane_mode()) {
                self.focus_opened_chat(window, cx);
            } else {
                window.focus(&self.message_ui.history_focus, cx);
            }
        } else {
            window.focus(&self.focus_sidebar, cx);
        }
        self.set_note(StatusNote::silent(tr(keys::Q_CHAT_SEARCH_CLOSED)));
        cx.notify();
    }
}
