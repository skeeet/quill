// The trusted shell around a Telegram mini app.
//
// This page runs in two modes inside one window:
// 1. Base chrome (`?overlay=1` absent): renders `#header`, `#stage` (`#loading`
//    and `#error`), `#footer`, and `#toast`. Reports header/footer layout
//    bounds (`{ t: "layout", top, bottom }`) so Rust places the sibling bot
//    WebView at `(0, top, W, H - top - bottom)`.
// 2. Transparent overlay (`?overlay=1`): renders only `#menu` and
//    `#popup-backdrop` over a transparent background and notifies Rust via
//    `{ t: "overlay", stage }` so Rust owns the native focus handoff.
//
// Rust drives both views through `window.__quillShell.command(cmd)`.
(function () {
  'use strict';

  const isOverlay = new URLSearchParams(window.location.search).get('overlay') === '1';

  const $ = (id) => document.getElementById(id);
  const shell = $('shell');
  const header = $('header');
  const stage = $('stage');
  const loading = $('loading');
  const errorEl = $('error');
  const errorMessageEl = $('error-message');
  const errorReloadButton = $('error-reload');
  const errorOpenButton = $('error-open');
  const titleEl = $('title');
  const subtitleEl = $('subtitle');
  const backButton = $('back');
  const menuButton = $('menu-button');
  const closeButton = $('close');
  const footer = $('footer');
  const buttonsEl = $('buttons');
  const menu = $('menu');
  const popupBackdrop = $('popup-backdrop');
  const popupDialog = $('popup');
  const popupTitle = $('popup-title');
  const popupMessage = $('popup-message');
  const popupButtons = $('popup-buttons');
  const toastEl = $('toast');

  const state = {
    theme: null,
    headerColor: '',
    backgroundColor: '',
    bottomBarColor: '',
    menu: [],
    overlay: { kind: 'hidden' },
    main: null,
    secondary: null,
    toastTimer: null,
    lastLayout: null,
  };

  if (isOverlay) {
    document.documentElement.classList.add('overlay-mode');
    header.hidden = true;
    stage.hidden = true;
    footer.hidden = true;
    toastEl.hidden = true;
  }

  function ipc(message) {
    if (window.ipc && typeof window.ipc.postMessage === 'function') {
      window.ipc.postMessage(JSON.stringify(message));
    }
  }

  function shellEvent(event) {
    ipc({ t: 'shell', event: event });
  }

  function shellInternal(kind) {
    ipc({ t: 'shell_internal', kind: kind });
  }

  function bridgeEvent(eventName) {
    ipc({ t: 'bridge_event', event: String(eventName) });
  }

  function reportLayout(onlyIfChanged) {
    if (isOverlay) {
      return;
    }
    const top = header.hidden ? 0 : Math.max(0, Math.round(header.getBoundingClientRect().bottom));
    const bottom = footer.hidden ? 0 : Math.max(0, Math.round(footer.getBoundingClientRect().height));
    if (onlyIfChanged && state.lastLayout && state.lastLayout.top === top && state.lastLayout.bottom === bottom) {
      return;
    }
    state.lastLayout = { top: top, bottom: bottom };
    ipc({ t: 'layout', top: top, bottom: bottom });
  }

  function setOverlay(next) {
    const changed = next.kind !== state.overlay.kind;
    state.overlay = next;
    if (changed) {
      ipc({ t: 'overlay', stage: next.kind });
    }
  }

  function focusActiveOverlay() {
    if (state.overlay.kind === 'popup') {
      state.overlay.focused.focus();
    } else if (state.overlay.kind === 'menu' && !menu.contains(document.activeElement)) {
      menu.querySelector('.menu-item')?.focus();
    }
  }

  function reportChromeFocus() {
    ipc({ t: 'focus', focus: document.hasFocus() ? 'focused' : 'unfocused' });
  }

  function updateChromeOverlay(kind, restorePriorFocus) {
    const previous = state.overlay;
    if (kind !== 'hidden') {
      if (previous.kind === 'hidden') {
        const target = kind === 'popup' && restorePriorFocus ? document.activeElement : menuButton;
        state.overlay = { kind, returnFocus: target };
      } else {
        state.overlay = { kind, returnFocus: previous.returnFocus };
      }
      shell.inert = true;
    } else {
      state.overlay = { kind };
      shell.inert = false;
      if (previous.kind !== 'hidden') {
        const target = previous.returnFocus;
        const canRestore = shell.contains(target);
        if (canRestore) {
          target.focus();
        }
        if (!canRestore || document.activeElement !== target) {
          menuButton.focus();
        }
      }
    }
    menuButton.setAttribute('aria-expanded', kind === 'menu' ? 'true' : 'false');
  }

  // Theme -------------------------------------------------------------------

  function isHex(color) {
    return typeof color === 'string' && /^#[0-9a-fA-F]{6}$/.test(color);
  }

  function applyTheme() {
    const t = state.theme;
    if (!t) {
      return;
    }
    const root = document.documentElement.style;
    const set = (name, value, fallback) => root.setProperty(name, isHex(value) ? value : fallback);
    set('--bg', state.backgroundColor || t.bg_color, '#ffffff');
    set('--secondary-bg', t.secondary_bg_color, '#f1f3f5');
    set('--header-bg', state.headerColor || t.header_bg_color, '#ffffff');
    set('--bottom-bar-bg', state.bottomBarColor || t.bottom_bar_bg_color, '#ffffff');
    set('--section-separator', t.section_separator_color, '#e1e4e8');
    set('--text', t.text_color, '#0f1419');
    set('--hint', t.hint_color, '#6b7280');
    set('--link', t.link_color, '#2563eb');
    set('--accent', t.accent_text_color, '#2563eb');
    set('--button', t.button_color, '#2563eb');
    set('--button-text', t.button_text_color, '#ffffff');
    set('--destructive', t.destructive_text_color, '#dc2626');
    const scheme = t.color_scheme === 'dark' ? 'dark' : 'light';
    if (isOverlay) {
      menu.style.colorScheme = scheme;
      popupBackdrop.style.colorScheme = scheme;
    } else {
      root.colorScheme = scheme;
    }
  }

  // Chrome ------------------------------------------------------------------

  function setTitle(title) {
    titleEl.textContent = title || '';
    document.title = title || 'Mini app';
  }

  function showLoadingState() {
    if (isOverlay) {
      return;
    }
    errorEl.hidden = true;
    loading.hidden = false;
  }

  function showErrorState(message) {
    if (isOverlay) {
      return;
    }
    loading.hidden = true;
    errorMessageEl.textContent = typeof message === 'string' ? message : '';
    errorEl.hidden = false;
  }

  // Menu (overlay mode) -----------------------------------------------------

  function renderMenu() {
    menu.replaceChildren();
    state.menu.forEach((item, index) => {
      if (item.id === '-') {
        const sep = document.createElement('div');
        sep.className = 'menu-separator';
        menu.appendChild(sep);
        return;
      }
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'menu-item' + (item.attention ? ' attention' : '');
      button.setAttribute('role', 'menuitem');
      button.textContent = item.label;
      button.dataset.index = String(index);
      button.addEventListener('click', function () {
        closeMenu();
        if (item.id === 'settings') {
          bridgeEvent('settings_button_pressed');
          return;
        }
        if (item.id === 'reload') {
          shellInternal('reload');
        }
        shellEvent({ kind: 'menu', id: item.id });
      });
      menu.appendChild(button);
    });
  }

  function openMenu() {
    if (!isOverlay || !state.menu.length || state.overlay.kind === 'popup') {
      return;
    }
    renderMenu();
    menu.hidden = false;
    setOverlay({ kind: 'menu' });
    focusActiveOverlay();
  }

  function closeMenu() {
    if (state.overlay.kind === 'menu') {
      menu.hidden = true;
      setOverlay({ kind: 'hidden' });
    }
  }

  menuButton.setAttribute('aria-expanded', 'false');

  menuButton.addEventListener('click', function () {
    if (!isOverlay) {
      shellInternal('open_menu');
    }
  });

  document.addEventListener('mousedown', function (event) {
    if (isOverlay && state.overlay.kind === 'menu' && !menu.contains(event.target)) {
      event.preventDefault();
      closeMenu();
    }
  });

  closeButton.addEventListener('click', function () {
    if (!isOverlay) {
      shellEvent({ kind: 'close', force: false });
    }
  });

  backButton.addEventListener('click', function () {
    if (!isOverlay) {
      bridgeEvent('back_button_pressed');
    }
  });

  errorReloadButton.addEventListener('click', function () {
    if (!isOverlay) {
      showLoadingState();
      shellInternal('reload');
    }
  });

  errorOpenButton.addEventListener('click', function () {
    if (!isOverlay) {
      shellInternal('open_external');
    }
  });

  // Bottom buttons (base mode) ----------------------------------------------

  function makeBottomButton(spec, id, eventName) {
    const button = document.createElement('button');
    button.type = 'button';
    button.id = id;
    button.className = 'bottom-button' + (spec.progress ? ' progress' : '') + (spec.shine ? ' shine' : '');
    button.disabled = !spec.active || !!spec.progress;
    if (isHex(spec.color)) {
      button.style.background = spec.color;
    }
    if (isHex(spec.text_color)) {
      button.style.color = spec.text_color;
    }
    const label = document.createElement('span');
    label.className = 'label';
    label.textContent = spec.text || '';
    button.appendChild(label);
    button.addEventListener('click', function () {
      if (!button.disabled) {
        bridgeEvent(eventName);
      }
    });
    return button;
  }

  function renderButtons() {
    if (isOverlay) {
      return;
    }
    buttonsEl.replaceChildren();
    const main = state.main && state.main.visible ? state.main : null;
    const secondary = state.secondary && state.secondary.visible ? state.secondary : null;
    if (!main && !secondary) {
      footer.hidden = true;
      reportLayout();
      return;
    }
    const position = secondary ? (secondary.position || 'left') : 'left';
    buttonsEl.className = position === 'top' || position === 'bottom' ? 'vertical' : '';
    const mainButton = main ? makeBottomButton(main, 'main-button', 'main_button_pressed') : null;
    const secondaryButton = secondary ? makeBottomButton(secondary, 'secondary-button', 'secondary_button_pressed') : null;
    const order = position === 'left' || position === 'top'
      ? [secondaryButton, mainButton]
      : [mainButton, secondaryButton];
    order.forEach((button) => button && buttonsEl.appendChild(button));
    footer.hidden = false;
    reportLayout();
  }

  // Popups (overlay mode) ---------------------------------------------------

  function showPopup(popup) {
    if (!isOverlay || !popup || typeof popup !== 'object') {
      return;
    }

    const title = (popup.title || '').trim();
    const message = popup.message || '';
    const hasMessage = Boolean(message.trim());
    popupTitle.textContent = title;
    popupMessage.textContent = message;
    popupDialog.setAttribute('aria-labelledby', title ? 'popup-title' : 'popup-message');
    if (!title && !hasMessage) {
      popupDialog.removeAttribute('aria-labelledby');
      popupDialog.setAttribute('aria-label', subtitleEl.textContent);
    } else {
      popupDialog.removeAttribute('aria-label');
    }
    if (title && hasMessage) {
      popupDialog.setAttribute('aria-describedby', 'popup-message');
    } else {
      popupDialog.removeAttribute('aria-describedby');
    }

    const previous = state.overlay;
    const menuFocus = previous.kind === 'menu' ? document.activeElement : previous.menuFocus;
    const active = { kind: 'popup', id: popup.id, focused: popupDialog, menuFocus };
    const actions = (popup.buttons || []).map((spec) => {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'popup-button' + (spec.kind === 'destructive' ? ' destructive' : '');
      button.textContent = spec.text;
      button.addEventListener('click', () => closePopup(active, spec.id));
      return { button, kind: spec.kind };
    });
    popupButtons.replaceChildren(...actions.map(({ button }) => button));

    const initial = actions.find(({ kind }) => kind === 'cancel')
      || actions.find(({ kind }) => kind === 'close')
      || actions.findLast(({ kind }) => kind !== 'destructive');
    active.focused = initial?.button || popupDialog;
    menu.hidden = true;
    popupBackdrop.hidden = false;
    setOverlay(active);
    focusActiveOverlay();
  }

  function closePopup(active, buttonId, resumeMenu = true) {
    if (active.kind !== 'popup' || active !== state.overlay) {
      return;
    }
    popupBackdrop.hidden = true;
    if (resumeMenu && active.menuFocus && state.menu.length) {
      menu.hidden = false;
      setOverlay({ kind: 'menu' });
      if (menu.contains(active.menuFocus)) {
        active.menuFocus.focus();
      } else {
        focusActiveOverlay();
      }
    } else {
      setOverlay({ kind: 'hidden' });
    }
    shellEvent({ kind: 'popup_closed', id: active.id, button: buttonId || '' });
  }

  function closeOverlays() {
    if (state.overlay.kind === 'popup') {
      closePopup(state.overlay, '', false);
    } else {
      closeMenu();
    }
  }

  function movePopupFocus(reverse) {
    const stops = Array.from(popupButtons.children);
    if (popupMessage.scrollHeight > popupMessage.clientHeight) {
      stops.unshift(popupMessage);
    }

    const index = stops.indexOf(document.activeElement);
    const next = index + (reverse ? -1 : 1);
    const edge = reverse ? stops.at(-1) : stops[0];
    const target = (index === -1 ? edge : stops.at(next) || edge) || popupDialog;
    target.focus();
  }

  popupDialog.addEventListener('focusin', function (event) {
    if (state.overlay.kind === 'popup') {
      state.overlay.focused = event.target;
    }
  });

  popupBackdrop.addEventListener('mousedown', function (event) {
    if (isOverlay && event.target === popupBackdrop) {
      event.preventDefault();
      closePopup(state.overlay, '');
    }
  });

  document.addEventListener('keydown', function (event) {
    if (isOverlay && state.overlay.kind === 'popup' && event.key === 'Tab') {
      event.preventDefault();
      movePopupFocus(event.shiftKey);
      return;
    }
    if (event.key !== 'Escape') {
      return;
    }
    event.preventDefault();
    if (event.repeat) {
      return;
    }
    if (isOverlay) {
      if (state.overlay.kind === 'popup') {
        closePopup(state.overlay, '');
      } else {
        closeMenu();
      }
    } else if (state.overlay.kind === 'hidden') {
      shellEvent({ kind: 'close', force: false });
    }
  });

  // Toast (base mode) -------------------------------------------------------

  function toast(text) {
    if (isOverlay || !text) {
      return;
    }
    toastEl.textContent = text;
    toastEl.hidden = false;
    clearTimeout(state.toastTimer);
    state.toastTimer = setTimeout(() => { toastEl.hidden = true; }, 2800);
  }

  // Commands from Quill / Rust ----------------------------------------------

  function command(cmd) {
    if (!cmd || typeof cmd !== 'object') {
      return;
    }
    switch (cmd.kind) {
      case 'load':
        state.theme = cmd.theme || state.theme;
        state.headerColor = '';
        state.backgroundColor = '';
        state.bottomBarColor = '';
        applyTheme();
        state.menu = Array.isArray(cmd.menu) ? cmd.menu : [];
        if (isOverlay) {
          closeOverlays();
        } else {
          state.main = null;
          state.secondary = null;
          renderButtons();
          backButton.hidden = true;
          clearTimeout(state.toastTimer);
          toastEl.hidden = true;
          setTitle(cmd.title);
          showLoadingState();
          reportLayout();
        }
        break;
      case 'set_title':
        if (!isOverlay) {
          setTitle(cmd.title);
        }
        break;
      case 'set_theme':
        state.theme = cmd.theme;
        applyTheme();
        break;
      case 'set_menu':
        state.menu = Array.isArray(cmd.menu) ? cmd.menu : [];
        if (isOverlay && (state.overlay.kind === 'menu' || state.overlay.menuFocus)) {
          renderMenu();
          if (state.overlay.kind === 'menu') {
            if (state.menu.length) {
              focusActiveOverlay();
            } else {
              closeMenu();
            }
          }
        }
        break;
      case 'main_button':
        state.main = cmd.button;
        renderButtons();
        break;
      case 'secondary_button':
        state.secondary = cmd.button;
        renderButtons();
        break;
      case 'back_button':
        if (!isOverlay) {
          backButton.hidden = !cmd.visible;
        }
        break;
      case 'header_color':
        state.headerColor = isHex(cmd.color) ? cmd.color : '';
        applyTheme();
        break;
      case 'background_color':
        state.backgroundColor = isHex(cmd.color) ? cmd.color : '';
        applyTheme();
        break;
      case 'bottom_bar_color':
        state.bottomBarColor = isHex(cmd.color) ? cmd.color : '';
        applyTheme();
        break;
      case 'closing_confirmation':
        // Quill keeps the flag; the close path asks it first.
        break;
      case 'show_popup':
        showPopup(cmd.popup);
        break;
      case 'toast':
        toast(cmd.text);
        break;
      case 'reload':
        if (isOverlay) {
          closeOverlays();
        } else {
          showLoadingState();
        }
        break;
      case 'loading':
        if (!isOverlay) {
          if (cmd.visible) {
            showLoadingState();
          } else {
            loading.hidden = true;
          }
        }
        break;
      case 'load_error':
        showErrorState(cmd.message);
        break;
      case 'open_menu':
        openMenu();
        break;
      case 'chrome_overlay':
        if (!isOverlay) {
          updateChromeOverlay(cmd.stage, cmd.restore_prior_focus);
        }
        break;
      default:
        break;
    }
  }

  let resizeRaf = 0;
  window.addEventListener('resize', function () {
    if (isOverlay) {
      return;
    }
    if (resizeRaf) {
      cancelAnimationFrame(resizeRaf);
    }
    resizeRaf = requestAnimationFrame(function () {
      resizeRaf = 0;
      reportLayout();
    });
  });

  window.addEventListener('load', function () {
    reportLayout(true);
  });

  document.addEventListener('contextmenu', function (event) {
    event.preventDefault();
  });

  if (isOverlay) {
    window.addEventListener('focus', focusActiveOverlay);
  } else {
    window.addEventListener('focus', reportChromeFocus);
    window.addEventListener('blur', reportChromeFocus);
  }

  window.__quillShell = { command: command };
  if (!isOverlay) {
    subtitleEl.textContent = 'Mini app';
    header.hidden = false;
  }
  ipc({ t: 'shell_ready' });
  reportLayout();
  if (!isOverlay) {
    reportChromeFocus();
  }
})();
