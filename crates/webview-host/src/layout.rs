//! Window layout geometry, 3-layer WebView construction across macOS/Windows/Linux,
//! and platform-specific top-level load failure hooks for the bot WebView.

use std::sync::Arc;
use tao::event_loop::EventLoopWindowTarget;
use tao::window::{Window, WindowId};
use wry::dpi::{LogicalPosition, LogicalSize};
use wry::{Rect, WebView, WebViewBuilder};

/// Default CSS height of `#header` before `chrome` sends its first `layout` event.
pub const DEFAULT_HEADER_HEIGHT: i32 = 56;

/// Tracks the window's logical dimensions and the chrome header/footer insets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowLayout {
    width: f64,
    height: f64,
    top: i32,
    bottom: i32,
}

impl WindowLayout {
    pub fn from_window(window: &Window, fallback_width: f64, fallback_height: f64) -> Self {
        let size = window.inner_size().to_logical::<f64>(window.scale_factor());
        let (width, height) = if size.width.is_finite()
            && size.height.is_finite()
            && size.width > 0.0
            && size.height > 0.0
        {
            (size.width, size.height)
        } else {
            (fallback_width, fallback_height)
        };
        Self {
            width,
            height,
            top: DEFAULT_HEADER_HEIGHT,
            bottom: 0,
        }
    }

    pub fn full_rect(&self) -> Rect {
        Rect {
            position: LogicalPosition::new(0.0, 0.0).into(),
            size: LogicalSize::new(self.width.max(1.0), self.height.max(1.0)).into(),
        }
    }

    pub fn bot_rect(&self) -> Rect {
        let top = f64::from(self.top.max(0));
        let bottom = f64::from(self.bottom.max(0));
        let bot_height = (self.height - top - bottom).max(1.0);
        Rect {
            position: LogicalPosition::new(0.0, top).into(),
            size: LogicalSize::new(self.width.max(1.0), bot_height).into(),
        }
    }

    pub fn bot_viewport(&self) -> (i32, i32) {
        let w = self.width.round().max(1.0) as i32;
        let h = (self.height - f64::from(self.top.max(0)) - f64::from(self.bottom.max(0)))
            .round()
            .max(0.0) as i32;
        (w, h)
    }

    /// Updates logical window dimensions. Ignores zero-sized (e.g. minimized) events.
    pub fn set_size(&mut self, width: f64, height: f64) -> bool {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return false;
        }
        if (self.width - width).abs() < 0.01 && (self.height - height).abs() < 0.01 {
            return false;
        }
        self.width = width;
        self.height = height;
        true
    }

    /// Updates header (`top`) and footer (`bottom`) insets from `chrome`.
    pub fn set_chrome_insets(&mut self, top: i32, bottom: i32) -> bool {
        let top = top.max(0);
        let bottom = bottom.max(0);
        if self.top == top && self.bottom == bottom {
            return false;
        }
        self.top = top;
        self.bottom = bottom;
        true
    }
}

/// Platform container widgets / windows + Z-ordered WebView builder helpers.
pub struct PlatformContainers {
    #[cfg(target_os = "linux")]
    fixed: gtk::Fixed,
    #[cfg(windows)]
    overlay_window: Window,
}

impl PlatformContainers {
    pub fn new<T>(window: &Window, event_loop: &EventLoopWindowTarget<T>) -> Result<Self, String> {
        #[cfg(target_os = "linux")]
        {
            use gtk::prelude::*;
            use tao::platform::unix::WindowExtUnix;

            let _ = event_loop;
            let Some(vbox) = window.default_vbox() else {
                return Err("window has no default GTK box".into());
            };
            // Single GtkFixed holds chrome < bot < overlay in direct child
            // Z-order. Unlike GtkOverlay child containers, GtkFixed does not
            // wrap `bot` in a full-window input-eating GdkWindow.
            let fixed = gtk::Fixed::new();
            vbox.pack_start(&fixed, true, true, 0);
            fixed.show();

            Ok(Self { fixed })
        }
        #[cfg(windows)]
        {
            use tao::platform::windows::{WindowBuilderExtWindows, WindowExtWindows};
            use tao::window::WindowBuilder;

            let mut builder = WindowBuilder::new()
                .with_title("Mini App Overlay")
                .with_transparent(true)
                .with_decorations(false)
                .with_skip_taskbar(true)
                .with_visible(false)
                .with_owner_window(window.hwnd());
            if let Ok(pos) = window.inner_position() {
                builder = builder.with_position(pos);
            }
            let size = window.inner_size();
            if size.width > 0 && size.height > 0 {
                builder = builder.with_inner_size(size);
            }
            let overlay_window = builder
                .build(event_loop)
                .map_err(|e| format!("overlay window: {e}"))?;
            Ok(Self { overlay_window })
        }
        #[cfg(not(any(target_os = "linux", windows)))]
        {
            let _ = (window, event_loop);
            Ok(Self {})
        }
    }

    pub fn overlay_window_id(&self) -> Option<WindowId> {
        #[cfg(windows)]
        {
            Some(self.overlay_window.id())
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    #[cfg(target_os = "linux")]
    pub fn build_chrome(
        &self,
        _window: &Window,
        builder: WebViewBuilder<'_>,
    ) -> wry::Result<WebView> {
        use wry::WebViewBuilderExtUnix;
        let view = builder.build_gtk(&self.fixed)?;
        linux_hook::disable_context_menu(&view);
        Ok(view)
    }

    #[cfg(windows)]
    pub fn build_chrome(
        &self,
        window: &Window,
        builder: WebViewBuilder<'_>,
    ) -> wry::Result<WebView> {
        let view = builder.build_as_child(window)?;
        windows_hook::add_clipsiblings(&view);
        Ok(view)
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    pub fn build_chrome(
        &self,
        window: &Window,
        builder: WebViewBuilder<'_>,
    ) -> wry::Result<WebView> {
        builder.build_as_child(window)
    }

    #[cfg(target_os = "linux")]
    pub fn build_bot(&self, _window: &Window, builder: WebViewBuilder<'_>) -> wry::Result<WebView> {
        use wry::WebViewBuilderExtUnix;
        builder.build_gtk(&self.fixed)
    }

    #[cfg(windows)]
    pub fn build_bot(&self, window: &Window, builder: WebViewBuilder<'_>) -> wry::Result<WebView> {
        let view = builder.build_as_child(window)?;
        windows_hook::add_clipsiblings(&view);
        windows_hook::bring_to_top(&view);
        Ok(view)
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    pub fn build_bot(&self, window: &Window, builder: WebViewBuilder<'_>) -> wry::Result<WebView> {
        builder.build_as_child(window)
    }

    #[cfg(target_os = "linux")]
    pub fn build_overlay(
        &self,
        _window: &Window,
        builder: WebViewBuilder<'_>,
    ) -> wry::Result<WebView> {
        use wry::WebViewBuilderExtUnix;
        let view = builder.build_gtk(&self.fixed)?;
        linux_hook::disable_context_menu(&view);
        Ok(view)
    }

    #[cfg(windows)]
    pub fn build_overlay(
        &self,
        _window: &Window,
        builder: WebViewBuilder<'_>,
    ) -> wry::Result<WebView> {
        // Owned transparent top-level window composites alpha over WebView2
        // `bot` and `chrome` cleanly (sibling WS_CHILD WebView2s cannot).
        builder.build(&self.overlay_window)
    }

    #[cfg(not(any(target_os = "linux", windows)))]
    pub fn build_overlay(
        &self,
        window: &Window,
        builder: WebViewBuilder<'_>,
    ) -> wry::Result<WebView> {
        builder.build_as_child(window)
    }

    pub fn sync_overlay_bounds(&self, window: &Window, overlay: &WebView, rect: Rect) {
        #[cfg(windows)]
        {
            if let Ok(pos) = window.inner_position() {
                self.overlay_window.set_outer_position(pos);
            }
            let size = window.inner_size();
            if size.width > 0 && size.height > 0 {
                self.overlay_window.set_inner_size(size);
            }
            let _ = overlay.set_bounds(rect);
        }
        #[cfg(not(windows))]
        {
            let _ = window;
            let _ = overlay.set_bounds(rect);
        }
    }

    pub fn notify_moved(&self, window: &Window, chrome: &WebView, bot: &WebView) {
        #[cfg(windows)]
        {
            if let Ok(pos) = window.inner_position() {
                self.overlay_window.set_outer_position(pos);
            }
            windows_hook::notify_parent_moved(chrome);
            windows_hook::notify_parent_moved(bot);
        }
        #[cfg(not(windows))]
        let _ = (window, chrome, bot);
    }

    pub fn set_bot_visible(&self, bot: &WebView, visible: bool, rect: Rect) {
        let _ = bot.set_bounds(rect);
        let _ = bot.set_visible(visible);
        #[cfg(target_os = "linux")]
        if visible {
            let _ = bot.set_bounds(rect);
        }
    }

    pub fn set_overlay_visible(
        &self,
        window: &Window,
        overlay: &WebView,
        visible: bool,
        rect: Rect,
    ) {
        #[cfg(windows)]
        {
            if visible {
                self.sync_overlay_bounds(window, overlay, rect);
            }
            self.overlay_window.set_visible(visible);
            let _ = overlay.set_visible(visible);
        }
        #[cfg(not(windows))]
        {
            let _ = window;
            let _ = overlay.set_bounds(rect);
            let _ = overlay.set_visible(visible);
            #[cfg(target_os = "linux")]
            if visible {
                let _ = overlay.set_bounds(rect);
            }
        }
    }
}

/// Native top-level lifecycle callbacks wired to the `bot` WebView.
#[derive(Clone)]
pub struct BotLoadCallbacks {
    #[cfg_attr(not(windows), allow(dead_code))]
    pub on_finish: Arc<dyn Fn(String) + Send + Sync>,
    pub on_fail: Arc<dyn Fn(String) + Send + Sync>,
    pub on_crash: Arc<dyn Fn(String) + Send + Sync>,
}

/// Keeps platform load-failure hook objects alive for the lifetime of `bot`.
pub struct LoadHookGuard {
    #[cfg(target_os = "macos")]
    _delegate: Option<objc2::rc::Retained<macos_hook::BotNavigationDelegate>>,
}

/// Hooks native top-level load failure and renderer-crash events that `wry`'s
/// `on_page_load_handler` omits or flattens.
pub fn install_bot_load_error_hook(bot: &WebView, callbacks: BotLoadCallbacks) -> LoadHookGuard {
    #[cfg(target_os = "macos")]
    {
        LoadHookGuard {
            _delegate: macos_hook::install(bot, callbacks),
        }
    }
    #[cfg(target_os = "linux")]
    {
        linux_hook::install(bot, callbacks);
        LoadHookGuard {}
    }
    #[cfg(windows)]
    {
        windows_hook::install(bot, callbacks);
        LoadHookGuard {}
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    {
        let _ = (bot, callbacks);
        LoadHookGuard {}
    }
}

#[cfg(target_os = "macos")]
mod macos_hook {
    use super::BotLoadCallbacks;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2::{DeclaredClass, MainThreadOnly, define_class, msg_send, sel};
    use objc2_foundation::{MainThreadMarker, NSError, NSObject, NSObjectProtocol};
    use objc2_web_kit::{
        WKDownload, WKNavigation, WKNavigationAction, WKNavigationActionPolicy,
        WKNavigationDelegate, WKNavigationResponse, WKNavigationResponsePolicy, WKWebView,
    };
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use wry::WebViewExtMacOS;

    pub(super) struct BotNavigationDelegateIvars {
        inner: Option<Retained<ProtocolObject<dyn WKNavigationDelegate>>>,
        callbacks: BotLoadCallbacks,
    }

    define_class!(
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[ivars = BotNavigationDelegateIvars]
        pub(super) struct BotNavigationDelegate;

        unsafe impl NSObjectProtocol for BotNavigationDelegate {}

        unsafe impl WKNavigationDelegate for BotNavigationDelegate {
            #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
            unsafe fn decide_action(
                &self,
                web_view: &WKWebView,
                navigation_action: &WKNavigationAction,
                decision_handler: &block2::DynBlock<dyn Fn(WKNavigationActionPolicy)>,
            ) {
                if let Some(inner) = &self.ivars().inner
                    && inner.respondsToSelector(
                        sel!(webView:decidePolicyForNavigationAction:decisionHandler:),
                    )
                {
                    let _ = catch_unwind(AssertUnwindSafe(|| {
                        // SAFETY: `inner` responds to this exact `WKNavigationDelegate` selector.
                        unsafe {
                            inner.webView_decidePolicyForNavigationAction_decisionHandler(
                                web_view,
                                navigation_action,
                                decision_handler,
                            );
                        }
                    }));
                } else {
                    decision_handler.call((WKNavigationActionPolicy::Cancel,));
                }
            }

            #[unsafe(method(webView:decidePolicyForNavigationResponse:decisionHandler:))]
            unsafe fn decide_response(
                &self,
                web_view: &WKWebView,
                navigation_response: &WKNavigationResponse,
                decision_handler: &block2::DynBlock<dyn Fn(WKNavigationResponsePolicy)>,
            ) {
                if let Some(inner) = &self.ivars().inner
                    && inner.respondsToSelector(
                        sel!(webView:decidePolicyForNavigationResponse:decisionHandler:),
                    )
                {
                    let _ = catch_unwind(AssertUnwindSafe(|| {
                        // SAFETY: `inner` responds to this exact `WKNavigationDelegate` selector.
                        unsafe {
                            inner.webView_decidePolicyForNavigationResponse_decisionHandler(
                                web_view,
                                navigation_response,
                                decision_handler,
                            );
                        }
                    }));
                } else {
                    decision_handler.call((WKNavigationResponsePolicy::Cancel,));
                }
            }

            #[unsafe(method(webView:didCommitNavigation:))]
            unsafe fn did_commit(&self, web_view: &WKWebView, navigation: Option<&WKNavigation>) {
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    if navigation.is_some()
                        && let Some(inner) = &self.ivars().inner
                        && inner.respondsToSelector(sel!(webView:didCommitNavigation:))
                    {
                        // SAFETY: `navigation` is non-null and `inner` implements `didCommitNavigation:`.
                        unsafe { inner.webView_didCommitNavigation(web_view, navigation) };
                    }
                }));
            }

            #[unsafe(method(webView:didFinishNavigation:))]
            unsafe fn did_finish(&self, web_view: &WKWebView, navigation: Option<&WKNavigation>) {
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    if navigation.is_some()
                        && let Some(inner) = &self.ivars().inner
                        && inner.respondsToSelector(sel!(webView:didFinishNavigation:))
                    {
                        // SAFETY: `navigation` is non-null and `inner` implements `didFinishNavigation:`.
                        unsafe { inner.webView_didFinishNavigation(web_view, navigation) };
                    }
                }));
            }

            #[unsafe(method(webView:navigationAction:didBecomeDownload:))]
            unsafe fn action_download(
                &self,
                web_view: &WKWebView,
                navigation_action: &WKNavigationAction,
                download: &WKDownload,
            ) {
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    if let Some(inner) = &self.ivars().inner
                        && inner
                            .respondsToSelector(sel!(webView:navigationAction:didBecomeDownload:))
                    {
                        // SAFETY: `inner` responds to this exact `WKNavigationDelegate` selector.
                        unsafe {
                            inner.webView_navigationAction_didBecomeDownload(
                                web_view,
                                navigation_action,
                                download,
                            );
                        }
                    }
                }));
            }

            #[unsafe(method(webView:navigationResponse:didBecomeDownload:))]
            unsafe fn response_download(
                &self,
                web_view: &WKWebView,
                navigation_response: &WKNavigationResponse,
                download: &WKDownload,
            ) {
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    if let Some(inner) = &self.ivars().inner
                        && inner
                            .respondsToSelector(sel!(webView:navigationResponse:didBecomeDownload:))
                    {
                        // SAFETY: `inner` responds to this exact `WKNavigationDelegate` selector.
                        unsafe {
                            inner.webView_navigationResponse_didBecomeDownload(
                                web_view,
                                navigation_response,
                                download,
                            );
                        }
                    }
                }));
            }

            #[unsafe(method(webViewWebContentProcessDidTerminate:))]
            unsafe fn process_terminated(&self, web_view: &WKWebView) {
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    if let Some(inner) = &self.ivars().inner
                        && inner.respondsToSelector(sel!(webViewWebContentProcessDidTerminate:))
                    {
                        // SAFETY: `inner` responds to `webViewWebContentProcessDidTerminate:`.
                        unsafe { inner.webViewWebContentProcessDidTerminate(web_view) };
                    }
                    (self.ivars().callbacks.on_crash)("Page renderer terminated".to_string());
                }));
            }

            #[unsafe(method(webView:didFailProvisionalNavigation:withError:))]
            unsafe fn did_fail_provisional(
                &self,
                _web_view: &WKWebView,
                _navigation: Option<&WKNavigation>,
                error: &NSError,
            ) {
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    if !is_ignored_error(error) {
                        (self.ivars().callbacks.on_fail)(error.localizedDescription().to_string());
                    }
                }));
            }

            #[unsafe(method(webView:didFailNavigation:withError:))]
            unsafe fn did_fail_nav(
                &self,
                _web_view: &WKWebView,
                _navigation: Option<&WKNavigation>,
                error: &NSError,
            ) {
                let _ = catch_unwind(AssertUnwindSafe(|| {
                    if !is_ignored_error(error) {
                        (self.ivars().callbacks.on_fail)(error.localizedDescription().to_string());
                    }
                }));
            }
        }
    );

    fn is_ignored_error(error: &NSError) -> bool {
        let domain = error.domain().to_string();
        let code = error.code();
        // NSURLErrorCancelled (-999), WebKitErrorFrameLoadInterruptedByPolicyChange (102),
        // or WebKitErrorPlugInWillHandleLoad (204).
        (domain == "NSURLErrorDomain" && code == -999)
            || (domain == "WebKitErrorDomain" && matches!(code, 102 | 204))
    }

    pub(super) fn install(
        bot: &wry::WebView,
        callbacks: BotLoadCallbacks,
    ) -> Option<Retained<BotNavigationDelegate>> {
        let mtm = MainThreadMarker::new()?;
        let wk = bot.webview();
        // SAFETY: reading the WebKit preferences object on the main thread.
        let prefs = unsafe { wk.configuration().preferences() };
        if prefs.respondsToSelector(sel!(setElementFullscreenEnabled:)) {
            // SAFETY: checked via `respondsToSelector:` on the main thread.
            unsafe { prefs.setElementFullscreenEnabled(false) };
        }
        // SAFETY: reading and wrapping the existing WKNavigationDelegate on main thread.
        let inner = unsafe { wk.navigationDelegate() };
        let delegate = mtm
            .alloc::<BotNavigationDelegate>()
            .set_ivars(BotNavigationDelegateIvars { inner, callbacks });
        // SAFETY: initializing NSObject subclass allocated with `mtm`.
        let delegate: Retained<BotNavigationDelegate> = unsafe { msg_send![super(delegate), init] };
        let proto = ProtocolObject::from_ref(&*delegate);
        // SAFETY: `delegate` is returned to the caller and kept alive as `LoadHookGuard`.
        unsafe { wk.setNavigationDelegate(Some(proto)) };
        Some(delegate)
    }
}

#[cfg(target_os = "linux")]
mod linux_hook {
    use super::BotLoadCallbacks;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use webkit2gtk::{NetworkError, PolicyError, SettingsExt, WebViewExt};
    use wry::WebViewExtUnix;

    pub(super) fn disable_context_menu(view: &wry::WebView) {
        view.webview().connect_context_menu(|_, _, _, _| true);
    }

    pub(super) fn install(bot: &wry::WebView, callbacks: BotLoadCallbacks) {
        let view = bot.webview();
        if let Some(settings) = view.settings() {
            settings.set_enable_fullscreen(false);
        }
        view.connect_enter_fullscreen(|_| true);

        let on_fail = callbacks.on_fail;
        view.connect_load_failed(move |_, _, _, error| {
            let res = catch_unwind(AssertUnwindSafe(|| {
                if error.matches(NetworkError::Cancelled)
                    || error.matches(PolicyError::FrameLoadInterruptedByPolicyChange)
                {
                    return false;
                }
                on_fail(error.message().to_string());
                true
            }));
            res.unwrap_or(true)
        });

        let on_crash = callbacks.on_crash;
        view.connect_web_process_terminated(move |_, _| {
            let _ = catch_unwind(AssertUnwindSafe(|| {
                on_crash("Page renderer terminated".to_string());
            }));
        });
    }
}

#[cfg(windows)]
mod windows_hook {
    use super::BotLoadCallbacks;
    use crate::stage::bot_navigation_allowed;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_WEB_ERROR_STATUS, COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT,
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT,
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED,
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID,
        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED,
        COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS,
        COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED,
        COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET, COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED,
        COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED,
        COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED,
        COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE, COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT,
        ICoreWebView2NavigationCompletedEventArgs2,
    };
    use webview2_com::{
        ContainsFullScreenElementChangedEventHandler, NavigationCompletedEventHandler,
        NavigationStartingEventHandler, ProcessFailedEventHandler, take_pwstr,
    };
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, GetWindowLongW, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SetWindowLongW, SetWindowPos, WS_CLIPSIBLINGS,
    };
    use windows::core::{BOOL, Interface, PWSTR, w};
    use wry::WebViewExtWindows;

    fn status_message(status: COREWEBVIEW2_WEB_ERROR_STATUS) -> &'static str {
        match status {
            COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT
            | COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE
            | COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED
            | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET
            | COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED => "Could not connect to the server",
            COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => "Host not found",
            COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "Connection timed out",
            COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT
            | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED
            | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID
            | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED
            | COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS => {
                "Certificate validation failed"
            }
            _ => "Page failed to load",
        }
    }

    pub(super) fn add_clipsiblings(view: &wry::WebView) {
        let mut hwnd = HWND::default();
        // SAFETY: plain Win32 container style update on WebView2's UI thread.
        unsafe {
            if view.controller().ParentWindow(&mut hwnd).is_ok() && !hwnd.is_invalid() {
                let style = GetWindowLongW(hwnd, GWL_STYLE);
                SetWindowLongW(hwnd, GWL_STYLE, style | (WS_CLIPSIBLINGS.0 as i32));
            }
        }
    }

    pub(super) fn bring_to_top(view: &wry::WebView) {
        let mut hwnd = HWND::default();
        // SAFETY: raises child HWND above `chrome` so it isn't hidden beneath it.
        unsafe {
            if view.controller().ParentWindow(&mut hwnd).is_ok() && !hwnd.is_invalid() {
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOP),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    pub(super) fn notify_parent_moved(view: &wry::WebView) {
        // SAFETY: informs WebView2 child controllers when the owner window moves.
        unsafe {
            let _ = view.controller().NotifyParentWindowPositionChanged();
        }
    }

    pub(super) fn install(bot: &wry::WebView, callbacks: BotLoadCallbacks) {
        let core = bot.webview();
        let mut token = 0i64;
        // SAFETY: plain COM registrations on WebView2's UI thread.
        unsafe {
            let on_finish = callbacks.on_finish;
            let on_fail = callbacks.on_fail;
            let _ = core.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                    let _ = catch_unwind(AssertUnwindSafe(|| {
                        let Some(args) = args else {
                            return;
                        };
                        let mut ok = BOOL::default();
                        if args.IsSuccess(&mut ok).is_err() {
                            return;
                        }
                        let http_status = args
                            .cast::<ICoreWebView2NavigationCompletedEventArgs2>()
                            .ok()
                            .and_then(|a2| {
                                let mut code = 0i32;
                                a2.HttpStatusCode(&mut code).ok().map(|()| code)
                            })
                            .unwrap_or(0);
                        let mut status = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                        let _ = args.WebErrorStatus(&mut status);

                        if ok.as_bool() || http_status >= 400 {
                            let mut uri_ptr = PWSTR::null();
                            let url = if let Some(sender) = sender
                                && sender.Source(&mut uri_ptr).is_ok()
                            {
                                take_pwstr(uri_ptr)
                            } else {
                                String::new()
                            };
                            on_finish(url);
                        } else if status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                            on_fail(status_message(status).to_string());
                        }
                    }));
                    Ok(())
                })),
                &mut token,
            );

            // Prevent nested `<iframe src="file://...">` or custom OS schemes from
            // bypassing wry's top-level `navigation_handler` on WebView2.
            let _ = core.add_FrameNavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    let _ = catch_unwind(AssertUnwindSafe(|| {
                        if let Some(args) = args {
                            let mut uri = PWSTR::null();
                            if args.Uri(&mut uri).is_ok() {
                                let url = take_pwstr(uri);
                                if !bot_navigation_allowed(&url) {
                                    let _ = args.SetCancel(true);
                                }
                            }
                        }
                    }));
                    Ok(())
                })),
                &mut token,
            );

            // Exit fullscreen immediately if untrusted content triggers it via native gesture.
            let _ = core.add_ContainsFullScreenElementChanged(
                &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |sender, _| {
                    let _ = catch_unwind(AssertUnwindSafe(|| {
                        if let Some(sender) = sender {
                            let _ = sender.ExecuteScript(
                                w!("try { if (document.fullscreenElement) document.exitFullscreen().catch(function(){}); } catch(_) {}"),
                                None,
                            );
                        }
                    }));
                    Ok(())
                })),
                &mut token,
            );

            let on_crash = callbacks.on_crash;
            let _ = core.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, _| {
                    let _ = catch_unwind(AssertUnwindSafe(|| {
                        on_crash("Page renderer terminated".to_string());
                    }));
                    Ok(())
                })),
                &mut token,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_layout() -> WindowLayout {
        WindowLayout {
            width: 384.0,
            height: 750.0,
            top: DEFAULT_HEADER_HEIGHT,
            bottom: 0,
        }
    }

    #[test]
    fn bot_rect_subtracts_header_and_footer() {
        let mut layout = test_layout();
        layout.set_chrome_insets(56, 68);
        assert_eq!(layout.bot_viewport(), (384, 626));
        let rect = layout.bot_rect();
        assert_eq!(rect.position.to_logical::<i32>(1.0), (0, 56).into());
        assert_eq!(rect.size.to_logical::<i32>(1.0), (384, 626).into());
    }

    #[test]
    fn resize_ignores_zero_sizes_and_clamps_insets() {
        let mut layout = test_layout();
        assert!(!layout.set_size(0.0, 400.0));
        assert!(!layout.set_size(400.0, 0.0));
        assert!(!layout.set_size(f64::NAN, 400.0));
        assert!(!layout.set_size(f64::INFINITY, 400.0));
        assert!(layout.set_size(500.0, 800.0));
        assert!(layout.set_chrome_insets(-10, 80));
        assert_eq!(layout.bot_viewport(), (500, 720));
        assert!(layout.set_chrome_insets(400, 500));
        assert_eq!(layout.bot_viewport(), (500, 0));
    }
}
