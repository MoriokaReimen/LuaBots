// Browser test of the web version (specs/web-version/requirement.md, the ACs
// marked "browser": AC-2 to AC-8, AC-13 to AC-17 and AC-20): opens the built site in
// headless Chromium. The status line is drawn on the canvas, so its texts are
// not checked here (AC-18, AC-19).
//
// usage: node web/test.mjs [site directory, default target/web]
// The environment variable CHROME names the browser (default: chromium).
// Needs Node 22 and no packages. Exits with 0 when every AC holds, else 1.
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';

const ROOT = path.resolve(import.meta.dirname, '..');
const SITE = path.resolve(process.argv[2] ?? path.join(ROOT, 'target/web'));
const TEMPLATE = fs.readFileSync(path.join(ROOT, 'bots/template.lua'), 'utf8');
const KEY = 'luabots/player.lua';
const [WIDTH, HEIGHT] = [1600, 900];
const CTRL = 2, SHIFT = 8; // modifier bits of Input.dispatchKeyEvent
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

function fail(message) {
  throw new Error(message);
}

function equal(what, got, want) {
  const show = (value) => String(JSON.stringify(value)).slice(0, 80);
  if (got !== want) fail(`${what} is ${show(got)}, not ${show(want)}`);
}

/** Waits until `get` gives `want`; fails with its last value after `ms`. */
async function until(what, get, want, ms = 5000) {
  const end = Date.now() + ms;
  let got = await get();
  while (got !== want && Date.now() < end) {
    await sleep(50);
    got = await get();
  }
  equal(what, got, want);
}

// --- The site, in the subdirectory /LuaBots/ as on GitHub Pages ---

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.wasm': 'application/wasm' };

function serve(request, response) {
  const name = new URL(request.url, 'http://localhost').pathname;
  const file = path.join(SITE, name.replace(/^\/LuaBots\//, '').replace(/^$/, 'index.html'));
  if (!name.startsWith('/LuaBots/') || !fs.statSync(file, { throwIfNoEntry: false })?.isFile()) {
    response.writeHead(404).end();
    return;
  }
  response.writeHead(200, { 'content-type': TYPES[path.extname(file)] ?? 'application/octet-stream' });
  fs.createReadStream(file).pipe(response);
}

// --- The browser, driven with the DevTools protocol ---

/** Starts the browser; returns its process and its DevTools address. */
async function startBrowser(profile) {
  const browser = spawn(process.env.CHROME ?? 'chromium', [
    '--headless=new', '--remote-debugging-port=0', `--user-data-dir=${profile}`, '--no-first-run',
    '--enable-unsafe-swiftshader', '--use-angle=swiftshader', `--window-size=${WIDTH},${HEIGHT}`,
    // The CI runner forbids the sandbox of Chromium.
    ...(process.env.CI ? ['--no-sandbox'] : []),
    'about:blank',
  ], { detached: true, stdio: ['ignore', 'ignore', 'pipe'] });
  // Its own process group, so that its child processes end with it.
  process.on('exit', () => {
    try { process.kill(-browser.pid, 'SIGKILL'); } catch { /* already gone */ }
  });
  const address = new Promise((done, failed) => {
    let log = '';
    browser.stderr.on('data', (data) => {
      log += data;
      const found = log.match(/DevTools listening on (ws:\S+)/);
      if (found) done(found[1]);
    });
    browser.on('error', failed);
    browser.on('exit', (code) => failed(new Error(`the browser ended with code ${code}: ${log}`)));
    setTimeout(() => failed(new Error(`the browser did not start: ${log}`)), 30000).unref();
  });
  return { browser, address: await address };
}

/** Connects to the DevTools address: `send` a command, `listen` to a session. */
async function connect(address) {
  const socket = new WebSocket(address);
  await new Promise((done, failed) => {
    socket.onopen = done;
    socket.onerror = () => failed(new Error('no DevTools connection'));
  });
  let last = 0;
  const waiting = new Map();
  const listeners = new Map();
  socket.onmessage = ({ data }) => {
    const { id, sessionId, method, params, result, error } = JSON.parse(data);
    if (!id) return listeners.get(sessionId)?.(method, params);
    const { done, failed, command } = waiting.get(id);
    waiting.delete(id);
    if (error) failed(new Error(`${command}: ${error.message}`));
    else done(result);
  };
  return {
    send: (command, params = {}, sessionId) => new Promise((done, failed) => {
      waiting.set(++last, { done, failed, command });
      socket.send(JSON.stringify({ id: last, method: command, params, sessionId }));
    }),
    listen: (sessionId, listener) => listeners.set(sessionId, listener),
  };
}

/** Runs in the page before its own scripts: counts the pictures it draws. */
const COUNT_DRAWS = `window.draws = 0;
  for (const type of [WebGLRenderingContext, WebGL2RenderingContext]) {
    const useProgram = type.prototype.useProgram;
    type.prototype.useProgram = function (...args) {
      window.draws++;
      return useProgram.apply(this, args);
    };
  }`;

/** Runs in the page before its own scripts: stands in for the save dialog,
 * which headless Chromium cannot show. `Page.answerSave` answers it. */
const SAVE_DIALOG = `{
  const real = window.showSaveFilePicker;
  window.showSaveFilePicker = async (options) => {
    // The real one refuses wrong options. It opens no dialog and gives an
    // AbortError, because of Page.setInterceptFileChooserDialog.
    await real.call(window, options).catch((error) => {
      if (error.name === 'AbortError') return;
      console.error(error);
      throw error;
    });
    return new Promise((choose, refuse) => { window.saveDialog = { options, choose, refuse }; });
  };
}`;

/** The same for a browser without the save dialog, like Firefox and Safari. */
const NO_SAVE_DIALOG = 'delete window.showSaveFilePicker;';

/** One page with the game, in a browser context (storage) of its own. */
class Page {
  /** Opens the site. `stored` is the code in the browser storage, if any. */
  static async open({ send, listen, profile }, origin, stored, saveDialog = SAVE_DIALOG) {
    const { browserContextId } = await send('Target.createBrowserContext');
    const { targetId } = await send('Target.createTarget', { url: 'about:blank', browserContextId, newWindow: true });
    const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
    const page = new Page();
    page.send = (command, params) => send(command, params, sessionId);
    page.close = () => send('Target.disposeBrowserContext', { browserContextId });
    page.errors = [];
    page.requests = new Map(); // request ID -> [URL, outcome]
    page.directory = fs.mkdtempSync(path.join(profile, 'files-')); // for Load and for downloads
    listen(sessionId, (method, params) => page.event(method, params));
    await send('Browser.grantPermissions', { origin, browserContextId, permissions: ['clipboardReadWrite', 'clipboardSanitizedWrite'] });
    await send('Browser.setDownloadBehavior', { behavior: 'allow', browserContextId, downloadPath: page.directory });
    for (const domain of ['Runtime', 'Page', 'Network', 'Log']) await page.send(`${domain}.enable`);
    await page.send('Emulation.setFocusEmulationEnabled', { enabled: true });
    await page.send('Page.setInterceptFileChooserDialog', { enabled: true });
    await page.resize(WIDTH, HEIGHT);
    const store = stored === undefined ? '' : `localStorage.setItem(${JSON.stringify(KEY)}, ${JSON.stringify(stored)});`;
    await page.send('Page.addScriptToEvaluateOnNewDocument', { source: COUNT_DRAWS + saveDialog + store });
    await page.send('Page.navigate', { url: `${origin}/LuaBots/` });
    await until('the game draws', () => page.eval('window.draws > 0'), true, 30000);
    // The keys go to the canvas; a player gives it the focus with a click.
    await page.eval(`document.querySelector('canvas').focus()`);
    await page.frames();
    return page;
  }

  event(method, params) {
    if (method === 'Runtime.exceptionThrown') {
      const { text, exception } = params.exceptionDetails;
      this.errors.push(exception?.description ?? text);
    } else if (method === 'Runtime.consoleAPICalled' && ['error', 'assert'].includes(params.type)) {
      this.errors.push(params.args.map((arg) => arg.value ?? arg.description).join(' '));
    } else if (method === 'Log.entryAdded' && params.entry.level === 'error') {
      this.errors.push(`${params.entry.text} ${params.entry.url ?? ''}`);
    } else if (method === 'Network.requestWillBeSent') {
      this.requests.set(params.requestId, [params.request.url, 'no answer']);
    } else if (method === 'Network.responseReceived') {
      this.requests.get(params.requestId)[1] = params.response.status;
    } else if (method === 'Network.loadingFailed') {
      this.requests.get(params.requestId)[1] = params.errorText;
    } else if (method === 'Page.fileChooserOpened') {
      this.chooser = params;
    }
  }

  noErrors() {
    if (this.errors.length) fail(`errors in the console: ${this.errors.join(' | ').slice(0, 600)}`);
  }

  async eval(expression) {
    const { result, exceptionDetails } = await this.send('Runtime.evaluate',
      { expression, awaitPromise: true, returnByValue: true, userGesture: true });
    if (exceptionDetails) fail(`${expression}: ${exceptionDetails.exception?.description ?? exceptionDetails.text}`);
    return result.value;
  }

  resize(width, height) {
    return this.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  }

  /** Waits for 3 frames, so that the game has seen the input before. */
  async frames() {
    await this.eval(`new Promise((done) => {
      let left = 3;
      const next = () => left-- ? requestAnimationFrame(next) : done();
      next();
    })`);
  }

  /** Presses a key: its `code` (place on the keyboard), the `key` it gives,
   * its Windows key code, the modifiers and the editing command it runs. */
  async key(code, key, windowsVirtualKeyCode, modifiers = 0, commands = []) {
    const event = { code, key, windowsVirtualKeyCode, modifiers };
    const text = key === 'Enter' ? '\r' : key.length === 1 && !(modifiers & CTRL) ? key : undefined;
    await this.send('Input.dispatchKeyEvent', { type: text ? 'keyDown' : 'rawKeyDown', text, commands, ...event });
    await this.send('Input.dispatchKeyEvent', { type: 'keyUp', ...event });
    await this.frames();
  }

  enter() { return this.key('Enter', 'Enter', 13); }
  escape() { return this.key('Escape', 'Escape', 27); }
  selectAll() { return this.key('KeyA', 'a', 65, CTRL, ['selectAll']); }
  copy() { return this.key('KeyC', 'c', 67, CTRL, ['copy']); }
  cut() { return this.key('KeyX', 'x', 88, CTRL, ['cut']); }

  /** Clicks button `n` of the Code editor: 0 Build, 1 Save, 2 Load, 3 Play, 4 Docs. */
  async button(n) {
    const size = 42 * Math.min(WIDTH / 2440, HEIGHT / 1440);
    const at = { x: size * (4 + 7 * n), y: size * 1.5 };
    await this.send('Input.dispatchMouseEvent', { type: 'mouseMoved', ...at });
    await this.frames();
    for (const type of ['mousePressed', 'mouseReleased']) {
      await this.send('Input.dispatchMouseEvent', { type, ...at, button: 'left', clickCount: 1 });
      await this.frames();
    }
  }

  play() { return this.button(3); }

  /** Presses Save, waits for the save dialog and checks what it offers. */
  async openSave(suggested) {
    await this.button(1);
    await until('the save dialog is open', () => this.eval('Boolean(window.saveDialog)'), true);
    const { suggestedName, types } = await this.eval('window.saveDialog.options');
    equal('the suggested file name', suggestedName, suggested);
    const filters = types?.map(({ description, accept }) => [description, ...Object.values(accept).flat()]);
    equal('the filter', JSON.stringify(filters), '[["Lua",".lua"]]');
  }

  /** Chooses the file `name` in the save dialog; closes it without a name. */
  async answerSave(name, writable = true) {
    await this.eval(`(async () => {
      const { choose, refuse } = window.saveDialog;
      window.saveDialog = undefined;
      const name = ${JSON.stringify(name)};
      if (!name) return refuse(new DOMException('closed', 'AbortError'));
      const directory = await navigator.storage.getDirectory();
      const file = await directory.getFileHandle(name, { create: true });
      // The file has a longer content already, which Save must replace.
      const old = await file.createWritable();
      await old.write('-- old'.repeat(999));
      await old.close();
      if (!${writable}) {
        file.createWritable = async () => { throw new DOMException('read-only', 'NoModificationAllowedError'); };
      }
      choose(file);
    })()`);
    await this.frames();
  }

  async save(suggested, name, writable) {
    await this.openSave(suggested);
    await this.answerSave(name, writable);
  }

  /** The match is shown: there is no Save button where the editor has it. */
  async noSaveButton() {
    await this.button(1);
    equal('the save dialog is open', await this.eval('Boolean(window.saveDialog)'), false);
  }

  /** Waits until the file `name`, chosen in the save dialog, holds `code`. */
  async isFile(name, code) {
    const text = `navigator.storage.getDirectory()
      .then((directory) => directory.getFileHandle(${JSON.stringify(name)}))
      .then((file) => file.getFile())
      .then((file) => file.text())
      .catch((error) => error.name)`; // the game replaces the file right now
    await until(`the file ${name}`, () => this.eval(text), code);
  }

  /** Presses Load, checks what its dialog offers and chooses a new file `name`
   * that holds `content`; closes the dialog without a name. */
  async load(name, content) {
    this.chooser = undefined;
    await this.button(2);
    await until('the dialog of Load is open', () => Boolean(this.chooser), true);
    const { mode, backendNodeId } = this.chooser;
    equal('the dialog of Load', mode, 'selectSingle');
    const { object: { objectId } } = await this.send('DOM.resolveNode', { backendNodeId });
    const call = (functionDeclaration) =>
      this.send('Runtime.callFunctionOn', { objectId, functionDeclaration, returnByValue: true });
    const { result: { value: accept } } = await call('function () { return this.accept; }');
    if (!accept.split(',').includes('.lua')) fail(`Load offers ${accept || 'all files'}, not .lua`);
    if (name) {
      const file = path.join(this.directory, name);
      fs.writeFileSync(file, content);
      await this.send('DOM.setFileInputFiles', { backendNodeId, files: [file] });
    } else {
      await call(`function () { this.dispatchEvent(new Event('cancel', { bubbles: true })); }`);
    }
    await this.frames();
  }

  stored() { return this.eval(`localStorage.getItem(${JSON.stringify(KEY)})`); }
  async isStored(code) { await until('the stored code', () => this.stored(), code); }
  async isClipboard(text) {
    await until('the clipboard', () => this.eval('navigator.clipboard.readText()'), text);
  }

  /** Copies all code until it is `code`: the game reads a file in its own time. */
  async isCode(code) {
    await this.eval(`navigator.clipboard.writeText('before')`);
    await until('the copied code', async () => {
      await this.selectAll();
      await this.copy();
      return this.eval('navigator.clipboard.readText()');
    }, code);
  }

  async stillDraws() {
    const before = await this.eval('window.draws');
    await this.frames();
    if (await this.eval('window.draws') <= before) fail('the game draws no new frames');
  }
}

// --- The acceptance criteria ---

/** AC-2: the requests, the canvas size and the console. */
async function ac2(open, origin) {
  const page = await open();
  equal('the title', await page.eval('document.title'), 'LuaBots');
  const size = `(() => {
    const canvas = document.querySelector('canvas');
    const { left, top, width, height } = canvas.getBoundingClientRect();
    return [left, top, width, height, canvas.width, canvas.height].join(' ');
  })()`;
  // The canvas fills the window and follows its size (FR-3).
  for (const [width, height] of [[WIDTH, HEIGHT], [1000, 700]]) {
    await page.resize(width, height);
    await until('the canvas', () => page.eval(size), `0 0 ${width} ${height} ${width} ${height}`);
  }
  await sleep(500);
  for (const [url, outcome] of page.requests.values()) {
    if (url.startsWith('data:')) continue; // part of the page, not a request
    if (!url.startsWith(`${origin}/LuaBots/`)) fail(`request outside of the site: ${url.slice(0, 200)}`);
    if (outcome !== 200) fail(`request ${url}: ${outcome}`);
  }
  page.noErrors();
}

/** AC-3: the template is saved to the chosen file, which Save suggests next. */
async function ac3(open) {
  const page = await open();
  equal('the code stored at the start', await page.stored(), null);
  await page.enter();
  await page.save('player.lua', 'mine.lua');
  await page.isFile('mine.lua', TEMPLATE);
  await page.isStored(TEMPLATE);
  await page.save('mine.lua');
}

/** AC-4: the code is the stored one at the start and the file's after Load. */
async function ac4(open) {
  const page = await open('-- mine');
  await page.enter();
  await page.selectAll();
  await page.copy();
  await page.isClipboard('-- mine');
  await page.load('hunter.lua', '-- other');
  await page.isCode('-- other');
  equal('the stored code', await page.stored(), '-- mine');
  await page.save('hunter.lua');
}

/** AC-5: Escape does not end the game. */
async function ac5(open) {
  const page = await open();
  await page.escape();
  await page.stillDraws();
  await page.enter();
  await page.escape();
  await page.stillDraws();
  await page.save('player.lua', 'mine.lua');
  await page.isFile('mine.lua', TEMPLATE);
  await page.isStored(TEMPLATE);
}

/** FR-8: during a match Escape opens the Code editor. */
async function fr8(open) {
  const page = await open();
  await page.enter();
  await page.play();
  await page.noSaveButton();
  await page.escape();
  await page.save('player.lua', 'mine.lua');
  await page.isStored(TEMPLATE);
}

/** AC-6: the keys Quote and Slash type what the keyboard layout gives. */
async function ac6(open) {
  const page = await open('old');
  await page.enter();
  await page.selectAll();
  await page.key('Quote', ':', 186);
  await page.key('Quote', '*', 186, SHIFT);
  await page.key('Quote', '"', 222, SHIFT);
  await page.key('Slash', '/', 191);
  await page.key('Slash', '?', 191, SHIFT);
  await page.save('player.lua', 'mine.lua');
  await page.isStored(':*"/?');
}

/** AC-7: the clipboard holds the text of the last copy or cut. */
async function ac7(open) {
  const page = await open('ab');
  await page.eval(`navigator.clipboard.writeText('before')`);
  await page.enter();
  await page.key('ArrowRight', 'ArrowRight', 39, SHIFT);
  await page.copy();
  await page.isClipboard('a');
  await page.key('End', 'End', 35);
  await page.key('ArrowLeft', 'ArrowLeft', 37, SHIFT);
  await page.cut();
  await page.isClipboard('b');
}

/** AC-8: a match runs. */
async function ac8(open) {
  const page = await open();
  await page.enter();
  await page.play();
  await sleep(3000);
  await page.stillDraws();
  await page.noSaveButton();
  page.noErrors();
}

/** AC-13: without the save dialog the code is downloaded, also outside of ASCII. */
async function ac13(open) {
  const code = '-- größe 日本 🤖';
  const page = await open(code, NO_SAVE_DIALOG);
  await page.enter();
  await page.eval('localStorage.clear()'); // only Save can bring the code back
  await page.button(1);
  const file = path.join(page.directory, 'player.lua');
  await until('the download', () => fs.existsSync(file) && fs.readFileSync(file, 'utf8'), code);
  await page.isStored(code);
}

/** AC-14: closing a dialog without a choice changes nothing. */
async function ac14(open) {
  const page = await open('-- mine');
  await page.enter();
  await page.key('KeyX', 'x', 88);
  await page.save('player.lua');
  equal('the stored code', await page.stored(), '-- mine');
  await page.load();
  await page.isCode('x-- mine');
  await page.save('player.lua');
}

/** AC-15: a file that cannot be written changes nothing. */
async function ac15(open) {
  const page = await open('-- mine');
  await page.enter();
  await page.key('KeyX', 'x', 88);
  await page.save('player.lua', 'locked.lua', false);
  equal('the stored code', await page.stored(), '-- mine');
  await page.save('player.lua');
  equal('the stored code', await page.stored(), '-- mine');
}

/** AC-16: a file that is not UTF-8 text changes nothing. */
async function ac16(open) {
  const page = await open('-- mine');
  await page.enter();
  await page.load('broken.lua', Buffer.from([0xff, 0xfe]));
  await page.isCode('-- mine');
  await page.save('player.lua', 'mine.lua');
  await page.isFile('mine.lua', '-- mine');
}

/** AC-17: the file is saved when the browser refuses to store the code. */
async function ac17(open) {
  const page = await open('-- mine');
  await page.enter();
  await page.eval(`Storage.prototype.setItem = () => {
    window.refused = true;
    throw new DOMException('full', 'QuotaExceededError');
  }`);
  await page.save('player.lua', 'full.lua');
  await page.isFile('full.lua', '-- mine');
  await until('the browser refused to store', () => page.eval('window.refused'), true);
  await page.stillDraws();
  await page.save('full.lua');
}

/** AC-20: Save writes the code as it was before its only dialog opened. */
async function ac20(open) {
  const page = await open();
  await page.enter();
  await page.openSave('player.lua');
  await page.stillDraws();
  await page.key('KeyX', 'x', 88);
  await page.eval('window.saveDialog.first = true');
  await page.button(1);
  equal('the first save dialog is the open one', await page.eval('window.saveDialog.first'), true);
  await page.answerSave('mine.lua');
  await page.isFile('mine.lua', TEMPLATE);
  await page.isStored(TEMPLATE);
}

/** Runs one check and prints its line; returns whether it holds. */
async function run([name, check], devtools, origin) {
  let page;
  const open = async (...how) => (page = await Page.open(devtools, origin, ...how));
  try {
    await Promise.race([
      check(open, origin),
      sleep(50000).then(() => fail('no result after 50 seconds')),
    ]);
    console.log(`ok   ${name}`);
    return true;
  } catch (error) {
    const errors = page?.errors.length ? ` (console: ${page.errors.join(' | ').slice(0, 300)})` : '';
    console.log(`FAIL ${name}: ${error.message}${errors}`);
    return false;
  } finally {
    await page?.close().catch(() => {}); // else it goes on drawing and slows down the others
  }
}

async function main() {
  if (!fs.existsSync(path.join(SITE, 'index.html'))) fail(`no site in ${SITE}: run web/build.sh first`);
  const server = http.createServer(serve).listen(0, '127.0.0.1');
  await once(server, 'listening');
  const origin = `http://127.0.0.1:${server.address().port}`;
  // Below target/: a Chromium that is a snap cannot see the /tmp of others.
  fs.mkdirSync(path.join(ROOT, 'target'), { recursive: true });
  const profile = fs.mkdtempSync(path.join(ROOT, 'target/web-test-'));
  process.on('exit', () => fs.rmSync(profile, { recursive: true, force: true, maxRetries: 5 }));
  const { browser, address } = await startBrowser(profile);
  const devtools = { ...await connect(address), profile };
  const one = (name, check) => run([name, check], devtools, origin);
  // One after the other: the pages share one clipboard.
  const clipboard = async () => {
    let ok = await one('AC-4 the stored code, then the one of Load', ac4);
    ok = await one('AC-7 copy and cut', ac7) && ok;
    ok = await one('AC-14 closing a dialog changes nothing', ac14) && ok;
    return await one('AC-16 Load of a file that is no text', ac16) && ok;
  };
  const results = await Promise.all([
    one('AC-2 the site loads', ac2),
    one('AC-3 Save writes the template', ac3),
    clipboard(),
    one('AC-5 Escape does nothing', ac5),
    one('AC-6 Quote and Slash', ac6),
    one('AC-8 a match runs', ac8),
    one('AC-13 Save without the save dialog', ac13),
    one('AC-15 Save to a file that cannot be written', ac15),
    one('AC-17 the browser refuses to store', ac17),
    one('AC-20 typing and Save while the save dialog is open', ac20),
    one('FR-8 Escape leaves a match', fr8),
  ]);
  const ended = once(browser, 'exit');
  devtools.send('Browser.close').catch(() => {});
  await Promise.race([ended, sleep(5000)]);
  process.exit(results.every(Boolean) ? 0 : 1);
}

for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => process.exit(1));
main().catch((error) => {
  console.error(`error: ${error.message}`);
  process.exit(1);
});
