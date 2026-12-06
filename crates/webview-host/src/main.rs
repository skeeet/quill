//! `quill-webview`: the window a Telegram mini app runs in.
//!
//! Quill (GPUI) has no web view and, on Linux, no GTK main loop, so the
//! system web view lives here, in a helper process Quill starts per mini
//! app. The two talk over this process's stdin (commands) and stdout
//! (events), one JSON line each (`quill-webview-protocol`).
//!
//! The window layers three isolated web views:
//! - `chrome` (base, full window): trusted HTML shell ([`shell::INDEX_URL`])
//!   drawing the header, loading/error stage, bottom buttons, and toast;
//! - `bot` (middle, inset between header and footer): loads the bot's URL as
//!   its own top-level document so `CSP: frame-ancestors` and
//!   `X-Frame-Options` never block rendering, with [`bot_bridge`] relaying
//!   only authenticated top-level `TelegramWebviewProxy` events;
//! - `overlay` (top, full window, transparent): trusted shell overlay
//!   ([`shell::OVERLAY_URL`]) drawing menus and popups, hidden except while
//!   one is open.
//!
//! Exit: when Quill closes its end of the pipe, when Quill sends `close`,
//! or when a web view cannot be created (an `error` event explains).

// A GUI program on Windows: started from Quill (which has no console) a
// console program would get a console window of its own. Quill still
// pipes stdin and stdout to it.
#![cfg_attr(windows, windows_subsystem = "windows")]

use bot_bridge::{
    BotBridgeMessage, receive_event_script, safe_area_json, theme_params_json, viewport_json,
};
use builders::{
    Message, Options, Output, build_bot_webview, build_chrome_webview, build_overlay_webview,
    debug, parse_args, parse_hex_rgba, read_commands,
};
use layout::{
    BotLoadCallbacks, LoadHookGuard, PlatformContainers, WindowLayout, install_bot_load_error_hook,
};
use quill_webview_protocol::{
    BottomButton, HelperEvent, HostCommand, MenuItem, ShellEvent, ThemeColors,
};
use stage::{
    BotStage, CAPTURE_ERROR_DELAY, CAPTURE_FINISHED_DELAY, CAPTURE_READY_DELAY, CaptureStage,
    ChromeFocus, ChromeInternalKind, OverlayStage, ShellQueue, bot_navigation_allowed,
    is_safe_load_url, shell_chrome_overlay_script, shell_command_script, shell_load_error_script,
    shell_loading_script, shell_open_menu_script, strip_url_fragment,
};
use std::sync::Arc;
use std::time::Instant;
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop, EventLoopBuilder};
use tao::window::{Window, WindowBuilder};
use wry::{WebContext, WebView};

mod bot_bridge;
mod builders;
mod capture;
mod carrier;
mod layout;
mod shell;
mod stage;

/// Telegram Desktop's panel: `botWebViewPanelSize` 384x694 plus its 56 px
/// header.
const WINDOW_WIDTH: f64 = 384.0;
const WINDOW_HEIGHT: f64 = 694.0 + 56.0;
const MIN_WIDTH: f64 = 320.0;
const MIN_HEIGHT: f64 = 420.0;

fn send_to_shell(view: &WebView, queue: &mut ShellQueue, script: String) {
    if let Some(script) = queue.push_or_run(script) {
        let _ = view.evaluate_script(&script);
    }
}

/// Cached shell presentation so an unexpected `chrome` or `overlay` reload
/// does not wipe the active title, theme, menu, or bottom buttons.
#[derive(Default)]
struct ShellCache {
    title: String,
    theme: Option<ThemeColors>,
    menu: Vec<MenuItem>,
    main_button: Option<BottomButton>,
    secondary_button: Option<BottomButton>,
    back_visible: Option<bool>,
    header_color: Option<String>,
    background_color: Option<String>,
    bottom_bar_color: Option<String>,
}

impl ShellCache {
    fn replay_chrome_scripts(&self) -> Vec<String> {
        let mut scripts = Vec::new();
        if !self.title.is_empty() {
            scripts.push(shell_command_script(&HostCommand::SetTitle {
                title: self.title.clone(),
            }));
        }
        if let Some(theme) = &self.theme {
            scripts.push(shell_command_script(&HostCommand::SetTheme {
                theme: theme.clone(),
            }));
        }
        if let Some(color) = &self.header_color {
            scripts.push(shell_command_script(&HostCommand::HeaderColor {
                color: color.clone(),
            }));
        }
        if let Some(color) = &self.background_color {
            scripts.push(shell_command_script(&HostCommand::BackgroundColor {
                color: color.clone(),
            }));
        }
        if let Some(color) = &self.bottom_bar_color {
            scripts.push(shell_command_script(&HostCommand::BottomBarColor {
                color: color.clone(),
            }));
        }
        if let Some(button) = &self.main_button {
            scripts.push(shell_command_script(&HostCommand::MainButton {
                button: button.clone(),
            }));
        }
        if let Some(button) = &self.secondary_button {
            scripts.push(shell_command_script(&HostCommand::SecondaryButton {
                button: button.clone(),
            }));
        }
        if let Some(visible) = self.back_visible {
            scripts.push(shell_command_script(&HostCommand::BackButton { visible }));
        }
        scripts
    }

    fn replay_overlay_scripts(&self) -> Vec<String> {
        let mut scripts = Vec::new();
        if let Some(theme) = &self.theme {
            scripts.push(shell_command_script(&HostCommand::SetTheme {
                theme: theme.clone(),
            }));
        }
        if !self.menu.is_empty() {
            scripts.push(shell_command_script(&HostCommand::SetMenu {
                menu: self.menu.clone(),
            }));
        }
        scripts
    }
}

struct AppState {
    window: Window,
    containers: PlatformContainers,
    layout: WindowLayout,
    chrome: WebView,
    bot: WebView,
    overlay: WebView,
    chrome_queue: ShellQueue,
    overlay_queue: ShellQueue,
    bot_stage: BotStage,
    overlay_stage: OverlayStage,
    chrome_focus: ChromeFocus,
    capture_stage: CaptureStage,
    shell_cache: ShellCache,
    out: Output,
}

impl AppState {
    fn sync_bounds(&self) {
        let full = self.layout.full_rect();
        let _ = self.chrome.set_bounds(full);
        self.containers
            .sync_overlay_bounds(&self.window, &self.overlay, full);
        let _ = self.bot.set_bounds(self.layout.bot_rect());
    }

    fn send_viewport(&self) {
        let (w, h) = self.layout.bot_viewport();
        let _ = self.bot.evaluate_script(&receive_event_script(
            "viewport_changed",
            &viewport_json(w, h),
        ));
    }

    fn send_viewport_if_live(&self) {
        if self.bot_stage.accepts_live_events() {
            self.send_viewport();
        }
    }

    fn apply_bot_background(&self) {
        let color = self
            .shell_cache
            .background_color
            .as_deref()
            .filter(|c| !c.is_empty())
            .or_else(|| self.shell_cache.theme.as_ref().map(|t| t.bg_color.as_str()))
            .and_then(parse_hex_rgba);
        if let Some(rgba) = color {
            let _ = self.bot.set_background_color(rgba);
            let _ = self.chrome.set_background_color(rgba);
        }
    }

    fn flush_scripts(&self, scripts: Vec<String>) {
        for script in scripts {
            let _ = self.bot.evaluate_script(&script);
        }
    }

    fn sync_chrome_overlay(&mut self) {
        send_to_shell(
            &self.chrome,
            &mut self.chrome_queue,
            shell_chrome_overlay_script(self.overlay_stage, self.chrome_focus),
        );
    }

    fn set_overlay_stage(&mut self, stage: OverlayStage) {
        if self.overlay_stage == stage {
            return;
        }
        let visible = stage.is_visible();
        let visibility_changed = self.overlay_stage.is_visible() != visible;
        self.overlay_stage = stage;
        self.sync_chrome_overlay();
        if !visibility_changed {
            return;
        }
        self.containers.set_overlay_visible(
            &self.window,
            &self.overlay,
            visible,
            self.layout.full_rect(),
        );
        if visible {
            let _ = self.overlay.focus();
        } else {
            let _ = self.chrome.focus();
        }
    }

    fn hide_bot(&self) {
        self.containers
            .set_bot_visible(&self.bot, false, self.layout.bot_rect());
        if self.overlay_stage == OverlayStage::Hidden {
            let _ = self.chrome.focus();
        }
    }

    fn reveal_bot(&mut self) {
        self.apply_bot_background();
        self.containers
            .set_bot_visible(&self.bot, true, self.layout.bot_rect());
        self.send_viewport();
        send_to_shell(
            &self.chrome,
            &mut self.chrome_queue,
            shell_loading_script(false),
        );
        if self.overlay_stage == OverlayStage::Hidden {
            let _ = self.bot.focus();
        }
    }

    fn fail_bot(&mut self, message: &str, is_crash: bool, now: Instant) {
        let transitioned = if is_crash {
            self.bot_stage.on_renderer_terminated()
        } else {
            self.bot_stage.on_provisional_load_failed()
        };
        if transitioned {
            self.hide_bot();
            // Stop scripts executing invisibly behind `#error`.
            let _ = self.bot.load_url("about:blank");
            send_to_shell(
                &self.chrome,
                &mut self.chrome_queue,
                shell_load_error_script(message),
            );
            self.capture_stage.schedule_after(now, CAPTURE_ERROR_DELAY);
        }
    }

    fn trigger_reload(&mut self, now: Instant) {
        let Some(launch_url) = self.bot_stage.start_reload(now) else {
            return;
        };
        self.capture_stage.rearm();
        let reload_js = shell_command_script(&HostCommand::Reload);
        send_to_shell(&self.chrome, &mut self.chrome_queue, reload_js.clone());
        send_to_shell(&self.overlay, &mut self.overlay_queue, reload_js);
        self.hide_bot();
        if !is_safe_load_url(&launch_url) {
            self.fail_bot("Unsupported URL", false, now);
            return;
        }
        if let Err(err) = self.bot.load_url(&launch_url) {
            self.fail_bot(&err.to_string(), false, now);
        }
    }

    fn handle_command(&mut self, command: HostCommand, now: Instant) {
        match &command {
            HostCommand::Load {
                url,
                title,
                theme,
                menu,
            } => {
                self.window.set_title(title);
                self.shell_cache = ShellCache {
                    title: title.clone(),
                    theme: Some(theme.clone()),
                    menu: menu.clone(),
                    ..ShellCache::default()
                };
                self.apply_bot_background();
                let sanitized = HostCommand::Load {
                    url: String::new(),
                    title: title.clone(),
                    theme: theme.clone(),
                    menu: menu.clone(),
                };
                let js = shell_command_script(&sanitized);
                send_to_shell(&self.chrome, &mut self.chrome_queue, js.clone());
                send_to_shell(&self.overlay, &mut self.overlay_queue, js);
                self.hide_bot();
                self.capture_stage.rearm();
                let url = url.clone();
                self.bot_stage.start_load(url.clone(), now);
                if !is_safe_load_url(&url) {
                    self.fail_bot("Unsupported URL", false, now);
                    return;
                }
                if let Err(err) = self.bot.load_url(&url) {
                    self.fail_bot(&err.to_string(), false, now);
                }
            }
            HostCommand::SetTitle { title } => {
                self.window.set_title(title);
                self.shell_cache.title = title.clone();
                send_to_shell(
                    &self.chrome,
                    &mut self.chrome_queue,
                    shell_command_script(&command),
                );
            }
            HostCommand::SetTheme { theme } => {
                self.shell_cache.theme = Some(theme.clone());
                self.apply_bot_background();
                let js = shell_command_script(&command);
                send_to_shell(&self.chrome, &mut self.chrome_queue, js.clone());
                send_to_shell(&self.overlay, &mut self.overlay_queue, js);
                let theme_js = receive_event_script("theme_changed", &theme_params_json(theme));
                if let Some(script) = self.bot_stage.queue_or_run_emit(theme_js) {
                    let _ = self.bot.evaluate_script(&script);
                }
            }
            HostCommand::SetMenu { menu } => {
                self.shell_cache.menu = menu.clone();
                send_to_shell(
                    &self.overlay,
                    &mut self.overlay_queue,
                    shell_command_script(&command),
                );
            }
            HostCommand::ShowPopup { .. } => {
                send_to_shell(
                    &self.overlay,
                    &mut self.overlay_queue,
                    shell_command_script(&command),
                );
            }
            HostCommand::MainButton { button } => {
                self.shell_cache.main_button = Some(button.clone());
                send_to_shell(
                    &self.chrome,
                    &mut self.chrome_queue,
                    shell_command_script(&command),
                );
            }
            HostCommand::SecondaryButton { button } => {
                self.shell_cache.secondary_button = Some(button.clone());
                send_to_shell(
                    &self.chrome,
                    &mut self.chrome_queue,
                    shell_command_script(&command),
                );
            }
            HostCommand::BackButton { visible } => {
                self.shell_cache.back_visible = Some(*visible);
                send_to_shell(
                    &self.chrome,
                    &mut self.chrome_queue,
                    shell_command_script(&command),
                );
            }
            HostCommand::Toast { .. } => {
                send_to_shell(
                    &self.chrome,
                    &mut self.chrome_queue,
                    shell_command_script(&command),
                );
            }
            HostCommand::HeaderColor { color } => {
                self.shell_cache.header_color = Some(color.clone());
                send_to_shell(
                    &self.chrome,
                    &mut self.chrome_queue,
                    shell_command_script(&command),
                );
            }
            HostCommand::BackgroundColor { color } => {
                // Only `chrome` and `bot` take app-supplied background colors;
                // `overlay` stays strictly on Quill's theme so consent popups stay readable.
                self.shell_cache.background_color = Some(color.clone());
                self.apply_bot_background();
                send_to_shell(
                    &self.chrome,
                    &mut self.chrome_queue,
                    shell_command_script(&command),
                );
            }
            HostCommand::BottomBarColor { color } => {
                self.shell_cache.bottom_bar_color = Some(color.clone());
                send_to_shell(
                    &self.chrome,
                    &mut self.chrome_queue,
                    shell_command_script(&command),
                );
            }
            HostCommand::Emit { event, data } => {
                let script = receive_event_script(event, &data.to_string());
                if let Some(script) = self.bot_stage.queue_or_run_emit(script) {
                    let _ = self.bot.evaluate_script(&script);
                }
            }
            HostCommand::Reload => self.trigger_reload(now),
            HostCommand::ClosingConfirmation { .. } | HostCommand::Close => {}
        }
    }

    fn handle_bot_bridge(&mut self, msg: BotBridgeMessage, now: Instant) {
        if !self.bot_stage.is_active() {
            return;
        }
        let queued = self.bot_stage.on_bot_bridge_activity();
        self.flush_scripts(queued);
        match msg {
            BotBridgeMessage::IframeReady => {}
            BotBridgeMessage::RequestViewport | BotBridgeMessage::Expand => {
                self.send_viewport();
            }
            BotBridgeMessage::RequestSafeArea => {
                let _ = self
                    .bot
                    .evaluate_script(&receive_event_script("safe_area_changed", safe_area_json()));
            }
            BotBridgeMessage::RequestContentSafeArea => {
                let _ = self.bot.evaluate_script(&receive_event_script(
                    "content_safe_area_changed",
                    safe_area_json(),
                ));
            }
            BotBridgeMessage::RequestTheme => {
                if let Some(theme) = &self.shell_cache.theme {
                    let _ = self.bot.evaluate_script(&receive_event_script(
                        "theme_changed",
                        &theme_params_json(theme),
                    ));
                }
            }
            BotBridgeMessage::WebAppReady(event) => {
                if let Some(ready_queued) = self.bot_stage.on_web_app_ready() {
                    self.flush_scripts(ready_queued);
                    self.reveal_bot();
                    self.capture_stage.schedule_after(now, CAPTURE_READY_DELAY);
                }
                self.out.send(event);
            }
            BotBridgeMessage::Forward(event) => {
                self.out.send(event);
            }
        }
    }

    fn check_deadlines(&mut self, now: Instant) {
        if self.bot_stage.on_reveal_deadline(now) {
            self.reveal_bot();
        }
        if self.bot_stage.on_load_timeout(now) {
            self.hide_bot();
            let _ = self.bot.load_url("about:blank");
            send_to_shell(
                &self.chrome,
                &mut self.chrome_queue,
                shell_load_error_script("Timed out waiting for page to load"),
            );
            self.capture_stage.schedule_after(now, CAPTURE_ERROR_DELAY);
        }
        if let Some(path) = self.capture_stage.take_due(now) {
            let capture_out = self.out.clone();
            capture::capture(
                &[&self.chrome, &self.bot, &self.overlay],
                path.clone(),
                move |ok| {
                    debug(|| format!("capture {} -> {ok}", path.display()));
                    if !ok {
                        capture_out.send(HelperEvent::Error {
                            message: "capture failed".into(),
                        });
                    }
                },
            );
        }
    }

    fn next_deadline(&self) -> Option<Instant> {
        match (self.bot_stage.deadline(), self.capture_stage.deadline()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
}

struct RuntimeHandles {
    state: AppState,
    bot_context: WebContext,
    #[cfg(windows)]
    chrome_context: WebContext,
    hook_guard: LoadHookGuard,
}

fn build_runtime(
    event_loop: &EventLoop<Message>,
    options: Options,
    out: Output,
) -> Result<RuntimeHandles, String> {
    let builder = WindowBuilder::new()
        .with_title(&options.title)
        .with_inner_size(LogicalSize::new(WINDOW_WIDTH, WINDOW_HEIGHT))
        .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT));
    #[cfg(target_os = "linux")]
    let builder = {
        use tao::platform::unix::WindowBuilderExtUnix;
        builder.with_rgba_visual(true)
    };
    let window = builder
        .build(event_loop)
        .map_err(|error| format!("window: {error}"))?;

    let containers =
        PlatformContainers::new(&window, event_loop).map_err(|e| format!("web view: {e}"))?;
    let layout = WindowLayout::from_window(&window, WINDOW_WIDTH, WINDOW_HEIGHT);

    #[cfg(windows)]
    let mut chrome_context = WebContext::new(
        options
            .data_dir
            .as_ref()
            .and_then(|d| d.parent())
            .map(|p| p.join("chrome")),
    );
    let mut bot_context = WebContext::new(options.data_dir.clone());

    let chrome = build_chrome_webview(
        &window,
        &containers,
        &layout,
        event_loop.create_proxy(),
        out.clone(),
        #[cfg(windows)]
        &mut chrome_context,
    )
    .map_err(|e| format!("web view: {e}"))?;

    let bot = build_bot_webview(
        &window,
        &containers,
        &layout,
        &options,
        &mut bot_context,
        event_loop.create_proxy(),
    )
    .map_err(|e| format!("web view: {e}"))?;

    let overlay = build_overlay_webview(
        &window,
        &containers,
        &layout,
        event_loop.create_proxy(),
        out.clone(),
        #[cfg(windows)]
        &mut chrome_context,
    )
    .map_err(|e| format!("web view: {e}"))?;

    let finish_proxy = event_loop.create_proxy();
    let fail_proxy = event_loop.create_proxy();
    let crash_proxy = event_loop.create_proxy();
    let hook_guard = install_bot_load_error_hook(
        &bot,
        BotLoadCallbacks {
            on_finish: Arc::new(move |url| {
                let _ = finish_proxy.send_event(Message::BotLoadFinished(url));
            }),
            on_fail: Arc::new(move |message| {
                let _ = fail_proxy.send_event(Message::BotLoadFailed(message));
            }),
            on_crash: Arc::new(move |message| {
                let _ = crash_proxy.send_event(Message::BotRendererTerminated(message));
            }),
        },
    );

    let state = AppState {
        window,
        containers,
        layout,
        chrome,
        bot,
        overlay,
        chrome_queue: ShellQueue::Booting(Vec::new()),
        overlay_queue: ShellQueue::Booting(Vec::new()),
        bot_stage: BotStage::Unloaded,
        overlay_stage: OverlayStage::Hidden,
        chrome_focus: ChromeFocus::Unfocused,
        capture_stage: CaptureStage::from_option(options.capture),
        shell_cache: ShellCache::default(),
        out,
    };

    Ok(RuntimeHandles {
        state,
        bot_context,
        #[cfg(windows)]
        chrome_context,
        hook_guard,
    })
}

fn dispatch_event(state: &mut AppState, event: Event<'_, Message>, control_flow: &mut ControlFlow) {
    let now = Instant::now();
    let main_id = state.window.id();
    let overlay_id = state.containers.overlay_window_id();
    match event {
        Event::NewEvents(StartCause::ResumeTimeReached { .. }) | Event::MainEventsCleared => {
            state.check_deadlines(now);
        }
        Event::WindowEvent {
            window_id,
            event: WindowEvent::CloseRequested,
            ..
        } if window_id == main_id => state.out.send(HelperEvent::Shell {
            event: ShellEvent::Close { force: false },
        }),
        Event::WindowEvent {
            window_id,
            event: WindowEvent::Resized(size),
            ..
        } if window_id == main_id => {
            let logical = size.to_logical::<f64>(state.window.scale_factor());
            if state.layout.set_size(logical.width, logical.height) {
                state.sync_bounds();
                state.send_viewport_if_live();
            }
        }
        Event::WindowEvent {
            window_id,
            event:
                WindowEvent::ScaleFactorChanged {
                    scale_factor,
                    new_inner_size,
                },
            ..
        } if window_id == main_id => {
            let logical = new_inner_size.to_logical::<f64>(scale_factor);
            state.layout.set_size(logical.width, logical.height);
            state.sync_bounds();
            state.send_viewport_if_live();
        }
        Event::WindowEvent {
            window_id,
            event: WindowEvent::Moved(_),
            ..
        } if window_id == main_id => {
            state
                .containers
                .notify_moved(&state.window, &state.chrome, &state.bot);
        }
        Event::WindowEvent {
            window_id,
            event: WindowEvent::Focused(true),
            ..
        } => {
            if state.overlay_stage.is_visible()
                && (window_id == main_id || Some(window_id) == overlay_id)
            {
                let _ = state.overlay.focus();
            }
        }
        Event::UserEvent(Message::Command(command)) if matches!(*command, HostCommand::Close) => {
            *control_flow = ControlFlow::Exit;
            return;
        }
        Event::UserEvent(Message::Command(command)) => {
            state.handle_command(*command, now);
        }
        Event::UserEvent(Message::ChromeNavigated) => {
            state.chrome_focus = ChromeFocus::Unfocused;
            let was_ready = matches!(state.chrome_queue, ShellQueue::Ready);
            state.chrome_queue.on_navigated();
            if was_ready {
                for script in state.shell_cache.replay_chrome_scripts() {
                    let _ = state.chrome_queue.push_or_run(script);
                }
            }
        }
        Event::UserEvent(Message::ChromeReady) => {
            for script in state.chrome_queue.on_ready() {
                let _ = state.chrome.evaluate_script(&script);
            }
            if state.overlay_stage.is_visible() {
                state.sync_chrome_overlay();
            }
        }
        Event::UserEvent(Message::ChromeLayout { top, bottom }) => {
            if state.layout.set_chrome_insets(top, bottom) {
                let _ = state.bot.set_bounds(state.layout.bot_rect());
                state.send_viewport_if_live();
            }
        }
        Event::UserEvent(Message::ChromeFocus(focus)) => {
            state.chrome_focus = focus;
            if focus == ChromeFocus::Focused && state.overlay_stage.is_visible() {
                let _ = state.overlay.focus();
            }
        }
        Event::UserEvent(Message::ChromeInternal(kind)) => match kind {
            ChromeInternalKind::OpenMenu => {
                send_to_shell(
                    &state.overlay,
                    &mut state.overlay_queue,
                    shell_open_menu_script(),
                );
            }
            ChromeInternalKind::OpenExternal => {
                if let Some(url) = state.bot_stage.current_url()
                    && bot_navigation_allowed(url)
                {
                    let stripped = strip_url_fragment(url);
                    state.out.send(HelperEvent::OpenExternal {
                        url: stripped.to_string(),
                    });
                }
            }
            ChromeInternalKind::Reload => {
                state.trigger_reload(now);
            }
        },
        Event::UserEvent(Message::OverlayNavigated) => {
            let was_ready = matches!(state.overlay_queue, ShellQueue::Ready);
            state.overlay_queue.on_navigated();
            state.set_overlay_stage(OverlayStage::Hidden);
            if was_ready {
                for script in state.shell_cache.replay_overlay_scripts() {
                    let _ = state.overlay_queue.push_or_run(script);
                }
            }
        }
        Event::UserEvent(Message::OverlayReady) => {
            for script in state.overlay_queue.on_ready() {
                let _ = state.overlay.evaluate_script(&script);
            }
        }
        Event::UserEvent(Message::OverlayStage(stage)) => {
            state.set_overlay_stage(stage);
        }
        Event::UserEvent(Message::BridgeEvent(event_name)) => {
            let script = receive_event_script(&event_name, "{}");
            if let Some(script) = state.bot_stage.queue_or_run_emit(script) {
                let _ = state.bot.evaluate_script(&script);
            }
        }
        Event::UserEvent(Message::BotBridge(msg)) => {
            state.handle_bot_bridge(msg, now);
        }
        Event::UserEvent(Message::BotOpenExternal(url)) => {
            if state.bot_stage.is_active() {
                state.out.send(HelperEvent::OpenExternal { url });
            }
        }
        Event::UserEvent(Message::BotLoadStarted(url)) => {
            state.bot_stage.on_load_started(url);
        }
        Event::UserEvent(Message::BotLoadFinished(url)) => {
            if let Some(queued) = state.bot_stage.on_load_finished(&url, now) {
                state.flush_scripts(queued);
                state.send_viewport_if_live();
                state.out.send(HelperEvent::Shell {
                    event: ShellEvent::FrameLoaded,
                });
                state
                    .capture_stage
                    .schedule_after(now, CAPTURE_FINISHED_DELAY);
            }
        }
        Event::UserEvent(Message::BotLoadFailed(message)) => {
            state.fail_bot(&message, false, now);
        }
        Event::UserEvent(Message::BotRendererTerminated(message)) => {
            state.fail_bot(&message, true, now);
        }
        Event::LoopDestroyed => state.out.send(HelperEvent::Closed),
        _ => {}
    }
    *control_flow = match state.next_deadline() {
        Some(at) => ControlFlow::WaitUntil(at),
        None => ControlFlow::Wait,
    };
}

fn main() -> std::process::ExitCode {
    // `--carrier`: a hidden web view for a web proxy's relay page instead
    // of a mini-app window (`carrier` module).
    if std::env::args().skip(1).any(|arg| arg == "--carrier") {
        carrier::run();
        return std::process::ExitCode::SUCCESS;
    }
    let options = parse_args(std::env::args().skip(1));
    let out = Output::new();

    #[allow(unused_mut)]
    let mut event_loop = EventLoopBuilder::<Message>::with_user_event().build();
    #[cfg(target_os = "macos")]
    {
        use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
        // No second Dock icon: the window belongs to Quill in spirit.
        event_loop.set_activation_policy(ActivationPolicy::Accessory);
        event_loop.set_activate_ignoring_other_apps(true);
    }

    let mut handles = match build_runtime(&event_loop, options, out.clone()) {
        Ok(handles) => handles,
        Err(message) => {
            out.send(HelperEvent::Error { message });
            return std::process::ExitCode::FAILURE;
        }
    };

    let _ = handles.state.chrome.focus();
    let proxy = event_loop.create_proxy();
    std::thread::spawn(move || read_commands(proxy));
    out.send(HelperEvent::Ready);

    event_loop.run(move |event, _, control_flow| {
        let _keep = (&handles.bot_context, &handles.hook_guard);
        #[cfg(windows)]
        let _keep_chrome = &handles.chrome_context;
        dispatch_event(&mut handles.state, event, control_flow);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use builders::{parse_data_id, serve_shell};
    use std::path::PathBuf;
    use wry::http::header::CONTENT_TYPE;
    use wry::http::{Request, StatusCode};

    #[test]
    fn args_pick_data_dir_and_title() {
        let options = parse_args(
            ["--title", "Weather", "--data-dir", "/tmp/x", "--bogus"]
                .into_iter()
                .map(String::from),
        );
        assert_eq!(options.title, "Weather");
        assert_eq!(options.data_dir, Some(PathBuf::from("/tmp/x")));
        assert_eq!(parse_args(Vec::<String>::new()).title, "Mini App");
    }

    #[test]
    fn data_ids_are_32_hex_characters() {
        assert_eq!(
            parse_data_id("00112233445566778899aabbccddeeff"),
            Some([
                0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
                0xee, 0xff
            ])
        );
        assert_eq!(parse_data_id("abc"), None);
        assert_eq!(parse_data_id("zz112233445566778899aabbccddeeff"), None);
    }

    #[test]
    fn hex_rgba_parses_valid_colors() {
        assert_eq!(parse_hex_rgba("#1a2b3c"), Some((0x1a, 0x2b, 0x3c, 255)));
        assert_eq!(parse_hex_rgba("1a2b3c"), None);
        assert_eq!(parse_hex_rgba("#123"), None);
        assert_eq!(parse_hex_rgba("#zzzzzz"), None);
    }

    #[test]
    fn shell_assets_are_served_by_path() {
        let request = Request::builder()
            .uri(format!("{}index.html", shell::ORIGIN))
            .body(Vec::new())
            .unwrap();
        let response = serve_shell(request);
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[CONTENT_TYPE], "text/html; charset=utf-8");
        let request = Request::builder()
            .uri(format!("{}nope.txt", shell::ORIGIN))
            .body(Vec::new())
            .unwrap();
        assert_eq!(serve_shell(request).status(), StatusCode::NOT_FOUND);
    }
}
