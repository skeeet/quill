//! The viewer owns a single saved-file toast and its expiry.
use super::*;
use crate::ui::toast_queue::Timer;
use std::time::Instant;

#[derive(Default)]
pub(in crate::ui) enum SavedToastStage {
    #[default]
    None,
    Shown(Box<ViewerToast>),
}

pub(in crate::ui) struct ViewerToast {
    toast: quill::viewer_extras::SavedToast,
    focus: FocusHandle,
    focus_events: Option<[Subscription; 3]>,
    timer: Timer,
    wake: Option<SavedToastWake>,
}

struct SavedToastWake {
    deadline: Instant,
    _task: Task<()>,
}

impl SavedToastStage {
    pub(in crate::ui) fn toast(&self) -> Option<&quill::viewer_extras::SavedToast> {
        match self {
            Self::None => None,
            Self::Shown(visible) => Some(&visible.toast),
        }
    }
}

impl QuillApp {
    pub(in crate::ui) fn show_saved_toast(
        &mut self,
        dest: PathBuf,
        video: bool,
        cx: &mut Context<Self>,
    ) {
        let text = quill::viewer_extras::saved_toast_text(
            &dest,
            quill::media_viewer::downloads_dir().as_deref(),
            video,
        );
        let now = cx.background_executor().now();
        self.viewer.extra.saved_toast = SavedToastStage::Shown(Box::new(ViewerToast {
            toast: quill::viewer_extras::SavedToast { dest, text },
            focus: cx.focus_handle(),
            focus_events: None,
            timer: Timer::running(
                Duration::from_millis(quill::viewer_extras::SAVED_TOAST_MS),
                now,
            ),
            wake: None,
        }));
        self.schedule_saved_toast(cx);
        cx.notify();
    }

    fn schedule_saved_toast(&mut self, cx: &mut Context<Self>) {
        let SavedToastStage::Shown(toast) = &self.viewer.extra.saved_toast else {
            return;
        };
        let deadline = toast.timer.deadline();
        if deadline == toast.wake.as_ref().map(|wake| wake.deadline) {
            return;
        }
        let wake = deadline.map(|deadline| SavedToastWake {
            deadline,
            _task: self.spawn_scoped(cx, async move |this, cx| {
                let wait = deadline.saturating_duration_since(cx.background_executor().now());
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |this, cx| {
                    if let SavedToastStage::Shown(toast) = &this.viewer.extra.saved_toast
                        && toast.timer.deadline() == Some(deadline)
                    {
                        this.viewer.extra.saved_toast = SavedToastStage::None;
                        this.notify_viewer_panel(cx);
                    }
                });
            }),
        });
        if let SavedToastStage::Shown(toast) = &mut self.viewer.extra.saved_toast {
            toast.wake = wake;
        }
    }

    pub(super) fn saved_toast_hover(&mut self, hovered: bool, cx: &mut Context<Self>) {
        if let SavedToastStage::Shown(toast) = &mut self.viewer.extra.saved_toast
            && toast.timer.hovered() != hovered
        {
            let now = cx.background_executor().now();
            toast
                .timer
                .set_interaction(hovered, toast.timer.action_focused(), now);
            self.schedule_saved_toast(cx);
        }
    }

    pub(super) fn sync_saved_toast_focus(&mut self, window: &Window, cx: &mut Context<Self>) {
        if let SavedToastStage::Shown(toast) = &mut self.viewer.extra.saved_toast {
            let focused = window.is_window_active() && toast.focus.is_focused(window);
            if toast.timer.action_focused() != focused {
                let now = cx.background_executor().now();
                toast
                    .timer
                    .set_interaction(toast.timer.hovered(), focused, now);
                self.schedule_saved_toast(cx);
            }
        }
    }

    pub(super) fn saved_toast_action(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<FocusHandle> {
        let scope = self.window_scope_of(window);
        let SavedToastStage::Shown(toast) = &mut self.viewer.extra.saved_toast else {
            return None;
        };
        let focus = toast.focus.clone();
        toast.focus_events.get_or_insert_with(|| {
            let sync = move |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
                this.in_window_scope(scope, cx, |this, cx| {
                    this.sync_saved_toast_focus(window, cx)
                });
            };
            [
                cx.on_focus(&focus, window, sync),
                cx.on_blur(&focus, window, sync),
                cx.observe_window_activation(window, sync),
            ]
        });
        Some(focus)
    }

    pub(super) fn reveal_saved_toast_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let SavedToastStage::Shown(toast) = std::mem::take(&mut self.viewer.extra.saved_toast)
        else {
            return;
        };
        if toast.focus.is_focused(window)
            && let Some(focus) = self.viewer.controls.focus.as_ref()
        {
            window.focus(&focus.canvas, cx);
        }
        self.reveal_in_folder(&toast.toast.dest, cx);
        self.notify_viewer_panel(cx);
    }
}
