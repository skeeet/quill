//! Opening and closing the conversation search and handing off focus.

use super::*;

impl QuillApp {
    pub(super) fn retry_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut() {
            if live.driver.retry_chat_search().is_err() {
                self.set_note(StatusNote::error(tr(keys::Q_CHAT_SEARCH_IN_CHAT_FAILED)));
            }
        } else if let Some(session) = self.demo_session.as_mut()
            && session.search.chat_search.status() == SearchStateView::Failed
        {
            let query = session.search.chat_search.query().to_owned();
            session.apply_local_chat_search_filter(&query);
        }
        self.search_ui
            .chat_input
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub(super) fn retry_find_members(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(live) = self.live.as_mut()
            && live.driver.retry_search_from_members().is_err()
        {
            self.set_note(StatusNote::error(tr(keys::Q_CHAT_SEARCH_FAILED)));
        }
        self.search_ui
            .member_input
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    pub(in crate::ui) fn open_chat_search_from_header(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was_open = self.chat_search_is_open();
        self.open_chat_search_ui(window, cx);
        if !was_open && self.chat_search_is_open() {
            self.history.chat_search_from_header =
                self.open_chat_id().and_then(|chat| self.pinned_key(chat));
        }
    }

    pub(in crate::ui) fn open_chat_search_ui(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.pane_mode() != PaneMode::Ready {
            return;
        }
        let fresh = !self.session().is_some_and(|s| {
            s.search.chat_search.is_open() && s.search.chat_search.chat_id() == s.open_chat_id()
        });
        let opened = if let Some(live) = self.live.as_mut() {
            match live.driver.open_chat_search() {
                Ok(true) => {
                    self.set_note(StatusNote::silent(tr(keys::Q_CHAT_SEARCH_IN_CHAT)));
                    true
                }
                Ok(false) => {
                    self.set_note(StatusNote::silent(tr(keys::Q_CHAT_SELECT_A_CHAT_TO_SEARCH)));
                    false
                }
                Err(_) => {
                    self.set_note(StatusNote::error(tr(keys::Q_CHAT_COULD_NOT_SEARCH_IN_CHAT)));
                    false
                }
            }
        } else if let Some(session) = self.demo_session.as_mut() {
            if session.open_chat_search() {
                self.set_note(StatusNote::silent(tr(keys::Q_CHAT_SEARCH_IN_CHAT)));
                true
            } else {
                self.set_note(StatusNote::silent(tr(keys::Q_CHAT_SELECT_A_CHAT_TO_SEARCH)));
                false
            }
        } else {
            false
        };
        if opened {
            if let Some(chat) = self.open_chat_id() {
                self.set_pinned_list_open(chat, false);
            }
            if fresh {
                self.history.chat_search_from_header = None;
                self.search_ui.chat_input.update(cx, |input, cx| {
                    input.set_value("", window, cx);
                });
            }
            let input = if self
                .session()
                .is_some_and(|session| session.search.chat_search.from_picker().is_some())
            {
                &self.search_ui.member_input
            } else {
                &self.search_ui.chat_input
            };
            input.update(cx, |input, cx| input.focus(window, cx));
        }
        cx.notify();
    }

    pub(in crate::ui) fn close_chat_search_ui(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(live) = self.live.as_mut() {
            live.driver.close_chat_search();
        } else if let Some(session) = self.demo_session.as_mut() {
            session.close_chat_search();
        }
        self.search_ui
            .chat_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        let origin = self.history.chat_search_from_header.take();
        if origin.is_some() && self.open_chat_id().and_then(|chat| self.pinned_key(chat)) == origin
        {
            window.focus(&self.history.chat_find_trigger, cx);
        } else if self.composer_available(self.pane_mode()) {
            self.focus_opened_chat(window, cx);
        } else if self.open_chat_id().is_some() {
            window.focus(&self.message_ui.history_focus, cx);
        }
        self.set_note(StatusNote::silent(tr(keys::Q_CHAT_IN_CHAT_SEARCH_CLOSED)));
        cx.notify();
    }
}
