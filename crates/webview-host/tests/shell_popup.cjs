// Run with Node 22+ and Playwright: node --test crates/webview-host/tests/shell_popup.cjs
// Set QUILL_TEST_CHROMIUM to use an installed Chromium or Chrome executable.
const assert = require('node:assert/strict');
const { readFile } = require('node:fs/promises');
const { join } = require('node:path');
const { after, before, test } = require('node:test');
const { chromium } = require('playwright');

const shellRoot = join(__dirname, '../src/shell');
const shellUrl = 'https://quill-shell.test';
const botUrl = 'https://mini-app.test';
const cancel = { id: 'cancel', text: 'Cancel', kind: 'cancel' };
const discard = { id: 'close', text: 'Close anyway', kind: 'destructive' };
const allow = { id: 'allow', text: 'Paste', kind: 'default' };
const ok = { id: 'ok', text: 'OK', kind: 'ok' };

let browser;
before(async () => {
  browser = await chromium.launch({
    executablePath: process.env.QUILL_TEST_CHROMIUM,
    args: ['--host-resolver-rules=MAP * ~NOTFOUND'],
  });
});
after(async () => {
  await browser?.close();
});

async function shell(t) {
  const context = await browser.newContext();
  t.after(() => context.close());
  await context.addInitScript(() => {
    window.shellMessages = [];
    window.ipc = { postMessage: (message) => window.shellMessages.push(JSON.parse(message)) };
  });

  const assets = new Map([
    ['/', ['index.html', 'text/html']],
    ['/page.js', ['page.js', 'text/javascript']],
    ['/page.css', ['page.css', 'text/css']],
  ]);
  await context.route('**/*', async (route) => {
    const url = new URL(route.request().url());
    if (url.origin === botUrl) {
      await route.fulfill({
        contentType: 'text/html',
        body: '<button id="bot-trigger">Open from mini app</button>',
      });
      return;
    }
    const asset = url.origin === shellUrl && assets.get(url.pathname);
    if (!asset) {
      await route.abort();
      return;
    }
    const [filename, contentType] = asset;
    await route.fulfill({ contentType, body: await readFile(join(shellRoot, filename)) });
  });

  const chrome = await context.newPage();
  const page = await context.newPage();
  await chrome.goto(shellUrl);
  await page.goto(shellUrl + '/?overlay=1');
  let foreground;
  async function focusLayer(layer) {
    foreground = layer;
    await layer.bringToFront();
  }
  await focusLayer(chrome);

  const command = (cmd, layer = page) =>
    layer.evaluate((cmd) => window.__quillShell.command(cmd), cmd);

  // Mirror the host's visibility and focus handoffs between the two trusted pages.
  let seen = 0;
  async function syncLayers() {
    const messages = await page.evaluate((seen) => window.shellMessages.slice(seen), seen);
    seen += messages.length;
    for (const { t, stage } of messages) {
      if (t !== 'overlay') continue;
      await command({ kind: 'chrome_overlay', stage, restore_prior_focus: foreground === chrome }, chrome);
      await focusLayer(stage === 'hidden' ? chrome : page);
    }
  }

  return {
    page,
    chrome,
    syncLayers,
    openBot: async () => {
      const bot = await context.newPage();
      await bot.goto(botUrl);
      await focusLayer(bot);
      return bot;
    },
    openMenu: async () => {
      await chrome.locator('#menu-button').click();
      const request = await chrome.evaluate(() => window.shellMessages.at(-1));
      assert.deepEqual(request, { t: 'shell_internal', kind: 'open_menu' });
      await command({ kind: 'open_menu' });
      await syncLayers();
    },
    command,
    show: async (id, title, message, buttons) => {
      await command({ kind: 'show_popup', popup: { id, title, message, buttons } });
      await syncLayers();
    },
    events: async () => {
      await syncLayers();
      const messages = (layer) => layer.evaluate(() => window.shellMessages
        .filter(({ t }) => t === 'shell').map(({ event }) => event));
      return [...await messages(page), ...await messages(chrome)];
    },
  };
}

function popupReply(id, button = '') {
  return { kind: 'popup_closed', id, button };
}

async function focused(page, selector) {
  assert.equal(await page.locator(selector).evaluate((el) => document.activeElement === el), true, selector);
}

test('untitled one-action dialog is named and wraps Tab in both directions', async (t) => {
  const { page, chrome, show, events } = await shell(t);
  await chrome.locator('#close').focus();
  await show('one', '', 'Your settings were saved.', [ok]);
  const dialog = page.getByRole('dialog', { name: 'Your settings were saved.', exact: true });
  assert.equal(await dialog.count(), 1);
  assert.equal(await dialog.getAttribute('aria-modal'), 'true');
  for (const key of ['Tab', 'Shift+Tab', 'Tab']) {
    await page.keyboard.press(key);
    await focused(page, '.popup-button');
  }
  await page.keyboard.press('Enter');
  assert.deepEqual(await events(), [popupReply('one', 'ok')]);
  await focused(chrome, '#close');
});

test('discard defaults to Cancel and multiple actions wrap in visual order', async (t) => {
  const { page, chrome, show, events } = await shell(t);
  await show('discard', 'Close the mini app?', 'Changes may be lost.', [cancel, discard]);
  assert.equal(await page.getByRole('dialog', { name: 'Close the mini app?' }).count(), 1);
  await focused(page, '.popup-button:text-is("Cancel")');
  await page.keyboard.press('Enter');
  assert.deepEqual(await events(), [popupReply('discard', 'cancel')]);

  await show('several', 'Close the mini app?', 'Changes may be lost.', [cancel, ok, discard]);
  await focused(page, '.popup-button:text-is("Cancel")');
  assert.equal(await page.locator('.popup-button:text-is("Cancel")').evaluate((el) =>
    el.matches(':focus-visible')), true);
  for (const [key, label] of [
    ['Shift+Tab', 'Close anyway'],
    ['Tab', 'Cancel'],
    ['Tab', 'OK'],
    ['Tab', 'Close anyway'],
    ['Shift+Tab', 'OK'],
    ['Shift+Tab', 'Cancel'],
  ]) {
    await page.keyboard.press(key);
    await focused(page, '.popup-button:text-is("' + label + '")');
  }
  await page.keyboard.press('Enter');
  assert.deepEqual(await events(), [popupReply('discard', 'cancel'), popupReply('several', 'cancel')]);
  await focused(chrome, '#menu-button');
});

test('clipboard defaults to Cancel and stale actions cannot answer a replacement', async (t) => {
  const { page, chrome, show, events } = await shell(t);
  await chrome.locator('#close').focus();
  await show('old', 'Clipboard', 'Allow this app to paste?', [cancel, allow]);
  await focused(page, '.popup-button:text-is("Cancel")');
  const stale = await page.locator('.popup-button:text-is("Paste")').elementHandle();
  await show('new', 'Clipboard', 'Allow this app to paste?', [cancel, allow]);
  await focused(page, '.popup-button:text-is("Cancel")');
  await stale.evaluate((button) => button.click());
  assert.deepEqual(await events(), []);
  await page.keyboard.press('Tab');
  await focused(page, '.popup-button:text-is("Paste")');
  await page.evaluate(() => {
    document.activeElement.blur();
    window.dispatchEvent(new Event('focus'));
  });
  await focused(page, '.popup-button:text-is("Paste")');
  await page.keyboard.press('Enter');
  assert.deepEqual(await events(), [popupReply('new', 'allow')]);
  await focused(chrome, '#close');
});

test('Escape dismisses the popup before an open menu and ignores key repeat', async (t) => {
  const { page, chrome, command, show, events, openMenu, syncLayers } = await shell(t);
  await command({
    kind: 'set_menu',
    menu: [{ id: 'reload', label: 'Reload' }, { id: 'settings', label: 'Settings' }],
  });
  await openMenu();
  assert.equal(await chrome.locator('#menu-button').getAttribute('aria-expanded'), 'true');
  await page.locator('.menu-item:text-is("Settings")').focus();
  await show('over-menu', 'Continue?', 'Choose an action.', [cancel, ok]);
  await page.keyboard.down('Escape');
  await page.keyboard.down('Escape');
  await page.keyboard.up('Escape');
  assert.deepEqual(await events(), [popupReply('over-menu')]);
  await focused(page, '.menu-item:text-is("Settings")');

  await page.keyboard.down('Escape');
  await syncLayers();
  await focused(chrome, '#menu-button');
  assert.equal(await chrome.locator('#menu-button').getAttribute('aria-expanded'), 'false');
  await chrome.evaluate(() => document.dispatchEvent(new KeyboardEvent('keydown', {
    key: 'Escape', repeat: true, bubbles: true,
  })));
  await page.keyboard.up('Escape');
  assert.deepEqual(await events(), [popupReply('over-menu')]);
  await chrome.keyboard.press('Escape');
  assert.deepEqual(await events(), [popupReply('over-menu'), { kind: 'close', force: false }]);
});

test('a bot-layer origin falls back to Menu and chrome stays inert', async (t) => {
  const { page, chrome, openBot, command, show, events } = await shell(t);
  await chrome.locator('#close').focus();
  const bot = await openBot();
  await bot.locator('#bot-trigger').focus();

  await show('from-bot', '', 'Continue?', [cancel, ok]);
  assert.equal(await chrome.locator('#shell').evaluate((el) => el.inert), true);
  await page.keyboard.press('Tab');
  await chrome.locator('#close').evaluate((button) => button.focus());
  await focused(page, '.popup-button:text-is("OK")');
  await page.keyboard.press('Shift+Tab');
  await focused(page, '.popup-button:text-is("Cancel")');
  await page.keyboard.press('Escape');
  assert.deepEqual(await events(), [popupReply('from-bot')]);
  await focused(chrome, '#menu-button');
  await chrome.keyboard.press('Tab');
  await focused(chrome, '#close');

  await show('reloaded', '', 'Continue?', [cancel, ok]);
  await command({ kind: 'reload' });
  assert.deepEqual(await events(), [popupReply('from-bot'), popupReply('reloaded')]);
  await focused(chrome, '#close');
});

test('hidden return target falls back and a destructive-only popup requires deliberate focus', async (t) => {
  const { page, chrome, command, show, events } = await shell(t);
  await command({ kind: 'back_button', visible: true }, chrome);
  await chrome.locator('#back').focus();
  await show('delete', 'Delete?', 'This cannot be undone.', [discard]);
  await focused(page, '#popup');
  await page.keyboard.press('Enter');
  assert.deepEqual(await events(), []);
  await page.keyboard.press('Tab');
  await focused(page, '.popup-button');
  await command({ kind: 'back_button', visible: false }, chrome);
  await page.mouse.click(1, 1);
  assert.deepEqual(await events(), [popupReply('delete')]);
  await focused(chrome, '#menu-button');
});

test('an untitled empty message uses the shell name', async (t) => {
  const { page, show, events } = await shell(t);
  await show('empty', '', '', []);
  assert.equal(await page.getByRole('dialog', { name: 'Mini app', exact: true }).count(), 1);
  await page.keyboard.press('Tab');
  await focused(page, '#popup');
  await page.keyboard.press('Escape');
  assert.deepEqual(await events(), [popupReply('empty')]);
});

test('a scrollable message participates in the popup keyboard loop', async (t) => {
  const { page, show } = await shell(t);
  await page.setViewportSize({ width: 320, height: 260 });
  await show('long', 'Instructions', 'Read the next line.\n'.repeat(12), [ok]);
  await focused(page, '.popup-button');
  await page.keyboard.press('Shift+Tab');
  await focused(page, '#popup-message');
  await page.keyboard.press('Tab');
  await focused(page, '.popup-button');
});
