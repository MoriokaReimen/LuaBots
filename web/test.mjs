// Browser test of the web version (specs/web-version/requirement.md, AC-2 to
// AC-8): opens the built site in headless Chromium.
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

/** One page with the game, in a browser context (storage) of its own. */
class Page {
  /** Opens the site. `stored` is the code in the browser storage, if any. */
  static async open({ send, listen }, origin, stored) {
    const { browserContextId } = await send('Target.createBrowserContext');
    const { targetId } = await send('Target.createTarget', { url: 'about:blank', browserContextId, newWindow: true });
    const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
    const page = new Page();
    page.send = (command, params) => send(command, params, sessionId);
    page.errors = [];
    page.requests = new Map(); // request ID -> [URL, outcome]
    listen(sessionId, (method, params) => page.event(method, params));
    await send('Browser.grantPermissions', { origin, browserContextId, permissions: ['clipboardReadWrite', 'clipboardSanitizedWrite'] });
    for (const domain of ['Runtime', 'Page', 'Network', 'Log']) await page.send(`${domain}.enable`);
    await page.send('Emulation.setFocusEmulationEnabled', { enabled: true });
    await page.resize(WIDTH, HEIGHT);
    const store = stored === undefined ? '' : `localStorage.setItem(${JSON.stringify(KEY)}, ${JSON.stringify(stored)});`;
    await page.send('Page.addScriptToEvaluateOnNewDocument', { source: COUNT_DRAWS + store });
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

  save() { return this.button(1); }
  load() { return this.button(2); }
  play() { return this.button(3); }

  stored() { return this.eval(`localStorage.getItem(${JSON.stringify(KEY)})`); }
  async isStored(code) { await until('the stored code', () => this.stored(), code); }
  async isClipboard(text) {
    await until('the clipboard', () => this.eval('navigator.clipboard.readText()'), text);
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

/** AC-3: the template is saved. */
async function ac3(open) {
  const page = await open();
  equal('the code stored at the start', await page.stored(), null);
  await page.enter();
  await page.save();
  await page.isStored(TEMPLATE);
}

/** AC-4: the stored code is shown at the start and after Load. */
async function ac4(open) {
  const page = await open('-- mine');
  await page.enter();
  await page.selectAll();
  await page.copy();
  await page.isClipboard('-- mine');
  await page.eval(`localStorage.setItem(${JSON.stringify(KEY)}, '-- other')`);
  await page.load();
  await page.selectAll();
  await page.copy();
  await page.isClipboard('-- other');
}

/** AC-5: Escape does not end the game. */
async function ac5(open) {
  const page = await open();
  await page.escape();
  await page.stillDraws();
  await page.enter();
  await page.escape();
  await page.stillDraws();
  await page.save();
  await page.isStored(TEMPLATE);
}

/** FR-8: during a match Escape opens the Code editor. */
async function fr8(open) {
  const page = await open();
  await page.enter();
  await page.play();
  await page.save();
  equal('the code stored during the match', await page.stored(), null);
  await page.escape();
  await page.save();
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
  await page.save();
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
  // The match is shown: there is no Save button where the editor has it.
  await page.save();
  equal('the code stored during the match', await page.stored(), null);
  page.noErrors();
}

/** FR-5: the game goes on when the browser refuses to store the code. */
async function fr5(open) {
  const page = await open('-- mine');
  await page.enter();
  await page.eval(`{
    const setItem = Storage.prototype.setItem;
    Storage.prototype.setItem = () => {
      Storage.prototype.setItem = setItem;
      localStorage.removeItem(${JSON.stringify(KEY)});
      window.refused = true;
      throw new DOMException('full', 'QuotaExceededError');
    };
  }`);
  await page.save();
  equal('Save was refused', await page.eval('window.refused'), true);
  await page.stillDraws();
  await page.save();
  await page.isStored('-- mine');
}

/** FR-6: Load without stored code keeps the code, also outside of ASCII. */
async function fr6(open) {
  const code = '-- größe 日本 🤖';
  const page = await open(code);
  await page.enter();
  await page.eval('localStorage.clear()');
  await page.load();
  await page.save();
  await page.isStored(code);
}

/** Runs one check and prints its line; returns whether it holds. */
async function run([name, check], devtools, origin) {
  let page;
  const open = async (stored) => (page = await Page.open(devtools, origin, stored));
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
  const devtools = await connect(address);
  const one = (name, check) => run([name, check], devtools, origin);
  const results = await Promise.all([
    one('AC-2 the site loads', ac2),
    one('AC-3 Save stores the template', ac3),
    // One after the other: the pages share one clipboard.
    one('AC-4 the stored code is shown', ac4)
      .then(async (ok) => await one('AC-7 copy and cut', ac7) && ok),
    one('AC-5 Escape does nothing', ac5),
    one('AC-6 Quote and Slash', ac6),
    one('AC-8 a match runs', ac8),
    one('FR-5 the browser refuses to store', fr5),
    one('FR-6 Load without stored code', fr6),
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
