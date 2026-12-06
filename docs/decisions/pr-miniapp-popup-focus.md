# Keep keyboard focus inside mini-app confirmation and popup dialogs

Keep the upstream top-level bot WebView, layered shell and initial
command queue. Open dialogs move focus to a safe control, contain Tab
and Shift-Tab, and dismiss once with Escape. Closing restores a valid
focus destination in the trusted shell. The headless shell cases cover
the layered dialog lifecycle without opening a live webview.
