//! The status toast: shows the current status note for a few seconds. Which
//! notes toast, and for how long, comes from the note's kind
//! (`ui/status_note.rs`), not from its words. The queue and the timers are
//! state (`ui/toast_queue.rs`); this file only wires them to the frame.

use super::*;
use crate::ui::glass::{GlassRole, GlassSurface as _};
use crate::ui::status_note::{NoteClick, NoteKind, StatusNote};
use crate::ui::surface_reveal;
use gpui_kit::TestSupportExt;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::live_region::LiveRegion;
use quill::ids::ChatId;
use quill::lang::{keys, tr};

/// The pill's widest line, so a long failure wraps instead of stretching.
const TOAST_MAX_WIDTH: f32 = 440.;
/// Longest toast text, in lines (tdesktop's multiline toast wraps too).
const TOAST_MAX_LINES: usize = 3;
/// Clear space between the toast and the composer's top border.
const TOAST_GAP: f32 = 16.;
/// How far below its place the toast starts as it fades in.
const TOAST_RISE: f32 = 8.;

/// Space the toast keeps from the window's left, right and bottom edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ToastInsets {
    pub(super) left: Pixels,
    pub(super) right: Pixels,
    pub(super) bottom: Pixels,
}

/// With the media viewer open: no side insets, [`TOAST_GAP`] above its
/// bottom bar (`bar` tall).
pub(super) fn viewer_toast_insets(bar: Pixels) -> ToastInsets {
    ToastInsets {
        left: px(0.),
        right: px(0.),
        bottom: bar + px(TOAST_GAP),
    }
}

fn toast_action_focus(window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state("status-toast-action-focus", cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

impl QuillApp {
    /// The toast on screen this frame, if any. Advances the queue's timers
    /// and schedules the re-render for the next deadline. A toast has no
    /// deadline while hovered or while its action holds keyboard focus in
    /// the active window.
    /// Without a live session the footer line carries the note instead.
    pub(super) fn status_toast_visible(&mut self, cx: &mut Context<Self>) -> Option<StatusNote> {
        // Any window's toast may drain it first: no window asked here.
        self.unasked(|this| this.drain_suggested_post_notes(cx));
        // `QUILL_TRACE_STATUS=1`: print every status note (toasted or not)
        // to stderr, for diagnosing a live session.
        if self.connection.status_note() != self.connection.status_traced {
            self.connection.status_traced = self.connection.status_note().to_string();
            if !self.connection.status_traced.is_empty()
                && std::env::var_os("QUILL_TRACE_STATUS").is_some()
            {
                eprintln!("status: {}", self.connection.status_traced);
            }
        }
        // Before a session exists the footer status line shows the note and
        // keeps showing it (a blocker stays until it is resolved), so it is
        // not toasted a second time.
        if self.live.is_none() && !self.demo_pins_toast() {
            self.connection.drop_toasts();
            return None;
        }
        let now = std::time::Instant::now();
        if !self.demo_pins_toast() {
            self.connection.advance_toasts(now);
        }
        self.schedule_status_toast_wake(now, cx);
        self.connection.toasts.visible().cloned()
    }

    fn schedule_status_toast_wake(&mut self, now: std::time::Instant, cx: &mut Context<Self>) {
        if let Some(deadline) = self.connection.toasts.wanted_wake(now) {
            let task = self.spawn_screen(cx, async move |this, cx| {
                cx.background_executor()
                    .timer(deadline.saturating_duration_since(std::time::Instant::now()))
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.connection.toasts.woke(deadline);
                    cx.notify();
                });
            });
            self.connection.toasts.scheduled(deadline, task);
        }
    }

    /// An inactive window can retain focus and skip drawing. Resume its toast
    /// at deactivation, independently of any pointer hover still holding it.
    pub(in crate::ui) fn status_toast_window_deactivated(
        &mut self,
        host: Option<ChatId>,
        cx: &mut Context<Self>,
    ) {
        if self.connection.toasts.visible_host() == Some(host) {
            let now = std::time::Instant::now();
            self.connection.toasts.set_action_focused(false, now);
            self.schedule_status_toast_wake(now, cx);
        }
    }

    /// The toast `host`'s window shows this frame (`None`: the main
    /// window). A note toasts in the window the input that set it happened
    /// in, so it answers the window that asked and stays there.
    pub(in crate::ui) fn status_toast_in(
        &mut self,
        host: Option<ChatId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<StatusNote> {
        if self.connection.toasts.visible_host() == Some(host) {
            let focused = window.is_window_active()
                && !self.account.passcode.is_locked()
                && self
                    .connection
                    .toasts
                    .visible()
                    .is_some_and(|note| !matches!(note.click(), NoteClick::Dismiss))
                && toast_action_focus(window, cx).is_focused(window);
            self.connection
                .toasts
                .set_action_focused(focused, std::time::Instant::now());
        }
        let note = self
            .status_toast_visible(cx)
            .filter(|_| self.connection.toasts.visible_host() == Some(host));
        // The toast fades in over 200 ms and rises into place; a toast
        // that is gone fades out in 120 ms (`surface_reveal`). The note
        // stays the truth: this only follows it.
        let now = surface_reveal::now();
        let animate = surface_reveal::animate(cx);
        let (drawn, moving) = {
            let Ok(mut toasts) = self.frame.surfaces.toasts.try_borrow_mut() else {
                return None;
            };
            let toast = toasts.entry(host.map(|chat| chat.0)).or_insert_with(|| {
                surface_reveal::Presence::new(
                    surface_reveal::ENTER,
                    surface_reveal::EXIT,
                    crate::ui::motion::linear,
                    now,
                )
            });
            (toast.follow(note, 0, animate, now), toast.moving(now))
        };
        if moving {
            self.request_animation_tick(60, cx);
        }
        let drawn = drawn?;
        self.frame.surfaces.toast_shown.set(drawn.shown);
        Some(drawn.value)
    }

    /// A chat window's toast. Put in the box around its compose field, it
    /// sits [`TOAST_GAP`] above that box, centred over the conversation;
    /// `in_body`, put in the window's body, it sits above the media
    /// viewer's bar, or [`TOAST_GAP`] above the bottom of a window that
    /// shows only the topic list.
    pub(in crate::ui) fn chat_window_toast(
        &mut self,
        note: &StatusNote,
        host: ChatId,
        in_body: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if self.viewer.state.is_open() {
            let insets = self.toast_insets(window, cx);
            return self.status_toast_layer(note, Some(host), insets, window, cx);
        }
        let insets = ToastInsets {
            left: px(0.),
            right: px(0.),
            bottom: px(TOAST_GAP),
        };
        if in_body {
            return self.status_toast_layer(note, Some(host), insets, window, cx);
        }
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(relative(1.))
            .child(self.status_toast_layer(note, Some(host), insets, window, cx))
    }

    /// How far the toast sits above the window's bottom edge: clear of the
    /// composer by [`TOAST_GAP`], measured from the composer's laid-out
    /// height (a taller composer, with a reply or attachments, lifts it). A toast only shows with a session, when the footer
    /// line is absent (demos that pin the toast hide it).
    pub(super) fn toast_bottom(&self) -> Pixels {
        let composer = if self.session().is_some_and(|s| s.open_chat_id().is_some()) {
            self.slices.composer_height()
        } else {
            px(0.)
        };
        composer + px(TOAST_GAP)
    }

    /// The toast's insets this frame: over the conversation pane above the
    /// composer, or, with the media viewer open (it covers the whole
    /// window), centred on the window above the viewer's bottom bar.
    pub(super) fn toast_insets(&mut self, window: &mut Window, cx: &App) -> ToastInsets {
        if self.viewer.state.is_open() {
            let bar = self.viewer_bottom_chrome(window, cx);
            return viewer_toast_insets(bar);
        }
        let (left, right) = self.chat_insets();
        ToastInsets {
            left,
            right,
            bottom: self.toast_bottom(),
        }
    }

    /// The toast, centred over the conversation pane (`left` and `right`
    /// are the space the other columns take). Hover or action focus pauses its
    /// timer. The live region announces feedback and a separate button runs any action.
    pub(super) fn status_toast_layer(
        &self,
        note: &StatusNote,
        host: Option<ChatId>,
        insets: ToastInsets,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ToastInsets {
            left,
            right,
            bottom,
        } = insets;
        let error = note.kind() == NoteKind::Error;
        let current = self.connection.toasts.visible_host() == Some(host)
            && self.connection.toasts.visible() == Some(note);
        let label = match note.click() {
            NoteClick::Dismiss => None,
            NoteClick::Reveal(_) => Some(tr(keys::Q_MISC_SHOW_IN_FOLDER)),
            NoteClick::UndoEmojiStatus(_) => Some(tr(keys::EMOJI_STATUS_UNDO)),
        };
        let action = label.map(|label| {
            let focus = toast_action_focus(window, cx);
            let button = Button::new("status-toast-action")
                .label(label)
                .ghost()
                .small()
                .disabled(!current)
                .track_focus(&focus);
            let note = note.clone();
            button.on_click(cx.listener(move |this, _, window, cx| {
                if this.complete_status_toast(&note, host, cx) && focus.is_focused(window) {
                    window.focus_prev(cx);
                }
            }))
        });
        // How far in the toast is (`status_toast_in`): it rises the last
        // `TOAST_RISE` px while it fades in.
        let shown = self.frame.surfaces.toast_shown.get();
        div()
            .absolute()
            .left(left)
            .right(right)
            .bottom(bottom - px(TOAST_RISE * (1. - shown)))
            .opacity(shown)
            .px_4()
            .flex()
            .justify_center()
            .child(
                div()
                    .id("status-toast")
                    .test_support()
                    // The toast catches clicks before they reach the history or viewer.
                    .occlude()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x_2()
                    .gap_y_1()
                    .max_w(px(TOAST_MAX_WIDTH))
                    .px_3()
                    .py_1p5()
                    .rounded_xl()
                    .border_1()
                    .when(error, |this| this.border_color(cx.theme().danger))
                    .glass_or(GlassRole::Panel, cx, |this| {
                        this.border_color(if error {
                            cx.theme().danger
                        } else {
                            cx.theme().border
                        })
                        .bg(cx.theme().popover)
                        .shadow_md()
                    })
                    .text_color(cx.theme().popover_foreground)
                    .text_sm()
                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                        this.hover_status_toast(*hovered, cx);
                    }))
                    .when(label.is_none() && current, |this| {
                        let note = note.clone();
                        this.cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.complete_status_toast(&note, host, cx);
                            }))
                    })
                    .child({
                        let text = LiveRegion::new("status-toast-text", note.text().to_string())
                            .min_w_0()
                            .line_clamp(TOAST_MAX_LINES);
                        if error { text.assertive() } else { text }
                    })
                    .children(action),
            )
    }

    /// Pointer over the toast pauses its timer; leaving resumes it.
    fn hover_status_toast(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.connection
            .toasts
            .set_hovered(hovered, std::time::Instant::now());
        cx.notify();
    }

    /// Finish the toast shown in this window. An outgoing frame can
    /// still be on screen after the next note takes its place.
    fn complete_status_toast(
        &mut self,
        note: &StatusNote,
        host: Option<ChatId>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.connection.toasts.visible_host() != Some(host)
            || self.connection.toasts.visible() != Some(note)
        {
            return false;
        }
        self.connection
            .toasts
            .dismiss_by_click(std::time::Instant::now());
        self.as_asked_by(host, |this| match note.click() {
            NoteClick::Reveal(path) => this.reveal_in_folder(path, cx),
            NoteClick::UndoEmojiStatus(undo) => this.undo_emoji_status(*undo, cx),
            NoteClick::Dismiss => {}
        });
        cx.notify();
        true
    }

    /// Screenshot demos have no live connection, so no toast; with
    /// `QUILL_DEMO_SHOW_TOAST=1` the demo's toasts stay up (their timers do
    /// not run), for the captures that prove how a toast looks.
    #[cfg(feature = "demo-capture")]
    pub(super) fn demo_pins_toast(&self) -> bool {
        self.live.is_none()
            && self.demo_session.is_some()
            && (std::env::var_os("QUILL_DEMO_SHOW_TOAST").is_some() || pinned_for_tests())
    }

    #[cfg(not(feature = "demo-capture"))]
    pub(super) fn demo_pins_toast(&self) -> bool {
        false
    }
}

#[cfg(test)]
thread_local! {
    static PIN_FOR_TESTS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Tests on this thread keep the demo's toasts up, as
/// `QUILL_DEMO_SHOW_TOAST=1` does, without touching the environment.
#[cfg(test)]
pub(in crate::ui) fn pin_toasts_for_tests() {
    PIN_FOR_TESTS.with(|pin| pin.set(true));
}

#[cfg(feature = "demo-capture")]
fn pinned_for_tests() -> bool {
    #[cfg(test)]
    return PIN_FOR_TESTS.with(std::cell::Cell::get);
    #[cfg(not(test))]
    false
}

#[cfg(test)]
mod tests {
    use super::{TOAST_GAP, ToastInsets, viewer_toast_insets};
    use gpui_kit::px;

    #[test]
    fn with_the_viewer_open_the_toast_centres_on_the_window_above_its_bar() {
        let insets = viewer_toast_insets(px(96.));
        assert_eq!(
            insets,
            ToastInsets {
                left: px(0.),
                right: px(0.),
                bottom: px(96. + TOAST_GAP),
            }
        );
    }

    #[test]
    fn a_caption_lifts_the_toast_with_the_bar() {
        let plain = viewer_toast_insets(px(96.));
        let captioned = viewer_toast_insets(px(96. + 40. + 8.));
        assert_eq!(captioned.bottom - plain.bottom, px(48.));
    }
}

#[cfg(all(test, feature = "demo-capture"))]
mod focus_tests {
    use super::{QuillApp, StatusNote, ToastInsets, pin_toasts_for_tests};
    use crate::ui::screenshot_demo::ScreenshotDemo;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{
        AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, TestAppContext,
        VisualTestContext, Window, div, px, size,
    };

    struct ToastWindow {
        app: Entity<QuillApp>,
    }

    impl Render for ToastWindow {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let toast = self.app.update(cx, |app, cx| {
                app.status_toast_in(None, window, cx).map(|note| {
                    let insets = ToastInsets {
                        left: px(0.),
                        right: px(0.),
                        bottom: px(16.),
                    };
                    app.status_toast_layer(&note, None, insets, window, cx)
                })
            });
            div().size_full().children(toast)
        }
    }

    #[gpui_kit::test]
    fn a_saved_toast_resumes_while_its_window_is_inactive(cx: &mut TestAppContext) {
        pin_toasts_for_tests();
        cx.update(gpui_kit::init);
        let handle = cx.open_window(size(px(480.), px(260.)), |window, cx| {
            let demo = ScreenshotDemo::named("ready-chats");
            let app = cx.new(|cx| QuillApp::new_with_demo(window, cx, None, Some(demo)));
            ToastWindow { app }
        });
        let mut vcx = VisualTestContext::from_window(handle.into(), cx);
        vcx.update(|window, _| window.activate_window());
        vcx.run_until_parked();
        assert!(
            handle
                .update(&mut vcx, |fixture, _, cx| {
                    fixture.app.update(cx, |app, cx| {
                        app.set_note(
                            StatusNote::info("Saved to Downloads")
                                .with_reveal(std::path::PathBuf::from("/path/to/clip.mp4")),
                        );
                        cx.notify();
                    });
                })
                .is_ok()
        );

        let action_focus = vcx.update(|window, cx| {
            assert!(window.is_window_active());
            window.set_a11y_forced(true);
            window.render_frame(cx);
            window.focus_next(cx);
            window.render_frame(cx);
            assert_eq!(window.find("status-toast-action").focused(), Some(true));
            window.focused(cx)
        });
        let is_held = |vcx: &mut VisualTestContext| {
            handle
                .update(vcx, |fixture, _, cx| {
                    fixture
                        .app
                        .read(cx)
                        .connection
                        .toasts
                        .action_focus_holds_timer()
                })
                .is_ok_and(|held| held)
        };
        assert!(is_held(&mut vcx), "keyboard focus holds the active toast");

        vcx.deactivate_window();
        vcx.update(|window, _| {
            assert!(!window.is_window_active());
            assert!(
                action_focus
                    .as_ref()
                    .is_some_and(|focus| focus.is_focused(window)),
                "GPUI retains the inactive window's focused control"
            );
        });
        assert!(
            !is_held(&mut vcx),
            "deactivation releases the keyboard pause"
        );
        vcx.update(|window, cx| window.render_frame(cx));
        assert!(
            !is_held(&mut vcx),
            "an inactive frame leaves the timer running"
        );

        vcx.update(|window, _| window.activate_window());
        vcx.run_until_parked();
        vcx.update(|window, cx| window.render_frame(cx));
        assert!(
            is_held(&mut vcx),
            "returning focus can pause the timer again"
        );
    }
}
