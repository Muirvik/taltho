// Runs the real server with a fake brain, and uses it the way the app does.
// node test/all.mjs [path of the smidvi program]
import { spawn, spawnSync } from 'node:child_process';
import { mkdtempSync, readdirSync, mkdirSync, readFileSync, rmSync, writeFileSync, existsSync, statSync, chmodSync, renameSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { randomBytes, createECDH } from 'node:crypto';
import { createConnection, createServer } from 'node:net';
import { createServer as createHttpServer } from 'node:http';

const program = process.argv[2] ?? 'target/debug/smidvi';
const here = new URL('.', import.meta.url).pathname;
const root = mkdtempSync(`${tmpdir()}/smidvi-all-`);
const free = () => new Promise((r) => { const s = createServer().listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => r(port)); }); });
const port = await free();
const base = `http://127.0.0.1:${port}`;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
let good = 0;
const wrong = [];
const is = (what, a, b = true) => { JSON.stringify(a) === JSON.stringify(b) ? good++ : wrong.push(`${what}: ${JSON.stringify(a)?.slice(0, 400)} instead of ${JSON.stringify(b)}`); };

// The image and the installer get the same AI programs.
const image = readFileSync(`${here}../deploy/Dockerfile`, 'utf8');
const installer = readFileSync(`${here}../install.sh`, 'utf8');
const pinned = [...image.matchAll(/https:\/\/\S+\.tar\.gz|\b[0-9a-f]{64}\b|@[\w-]+\/[\w-]+@\d[\w.]*/g)].map((m) => m[0]);
is('programs with a fixed version', pinned.length, 8);
is('install.sh has the same versions', pinned.filter((p) => !installer.includes(p)), []);

mkdirSync(`${root}/web`);
mkdirSync(`${root}/userhome`);
mkdirSync(`${root}/userhome/.claude`);
writeFileSync(`${root}/userhome/.claude/.credentials.json`, '{"token":"local-token"}');
mkdirSync(`${root}/userhome/.gemini/antigravity-cli`, { recursive: true });
writeFileSync(`${root}/userhome/.gemini/antigravity-cli/auth.json`, '{"token":"local-antigravity"}');
mkdirSync(`${root}/fakebin`);
writeFileSync(`${root}/web/index.html`, '<p>Smidvi');
writeFileSync(`${root}/userhome/mine.txt`, 'local file');
const fake = (name, body) => {
  const path = `${root}/fakebin/${name}`;
  writeFileSync(path, `#!/bin/sh\n${body}\n`);
  chmodSync(path, 0o755);
};
fake('claude', `if [ "$1" = "auth" ] && [ "$2" = "status" ]; then
  touch "ROOT/claude-status-called"
  printf '%s' "\${ANTHROPIC_API_KEY:-missing}" > "ROOT/claude-status-env"
  if [ -f "$CLAUDE_CONFIG_DIR/.credentials.json" ]; then echo '{"loggedIn":true}'; else echo '{"loggedIn":false}'; fi
  exit 0
fi
printf '%s' "\${ANTHROPIC_API_KEY:-missing}" > "ROOT/claude-login-env"
echo "Open https://example.invalid/claude and paste the code"
IFS= read -r code
mkdir -p "$CLAUDE_CONFIG_DIR"
printf '{"token":"from-login-%s","scope":"chatgpt","email":"tester@example.test"}\n' "$code" > "$CLAUDE_CONFIG_DIR/.credentials.json"
echo "Login done"`.replaceAll('ROOT', root));
fake('codex', `if [ "$1" = "login" ] && [ "$2" = "status" ]; then
  touch "ROOT/codex-status-called"
  if [ -f "ROOT/delay-codex-status" ]; then touch "ROOT/codex-status-started"; sleep 1; fi
  if [ -f "$CODEX_HOME/auth.json" ]; then echo "Logged in"; exit 0; else echo "Not logged in"; exit 1; fi
fi
echo "Open https://example.invalid/codex"
echo "Code ABCD-1234"
IFS= read -r code
if [ "$code" = "secret-output" ]; then
  echo "access_token=login-output-secret-84321" >&2
  exit 1
fi
mkdir -p "$CODEX_HOME"
printf '{"token":"codex-%s"}\n' "$code" > "$CODEX_HOME/auth.json"`.replaceAll('ROOT', root));
fake('antigravity', `echo "Open https://example.invalid/antigravity"
IFS= read -r code
mkdir -p "$HOME/.gemini/antigravity-cli"
printf '{"token":"antigravity-%s","scope":"google"}\n' "$code" > "$HOME/.gemini/antigravity-cli/auth.json"`);
fake('opencode', `if [ "$1" = "auth" ] && [ "$2" = "login" ]; then
  case " $* " in
    *" opencode "*) ;;
    *) echo "wrong login target: $*" >&2; exit 1 ;;
  esac
  case " $* " in
    *" --method device "*) ;;
    *) echo "missing device method: $*" >&2; exit 1 ;;
  esac
  case " $* " in
    *" --standalone "*) ;;
    *) echo "missing standalone flag: $*" >&2; exit 1 ;;
  esac
fi
if [ "$1" = "auth" ] && [ "$2" = "list" ]; then
  touch "ROOT/opencode-status-called"
  if [ -f "$XDG_DATA_HOME/opencode/auth.json" ]; then echo '[{"provider":"openai"}]'; else echo '[]'; fi
  exit 0
fi
echo "Enter code: OPEN-1234"
echo "https://example.invalid/opencode"
IFS= read -r code
mkdir -p "$XDG_DATA_HOME/opencode"
printf '{"token":"opencode-%s"}\n' "$code" > "$XDG_DATA_HOME/opencode/auth.json"`.replaceAll('ROOT', root));
fake('sudo', `printf '%s\n' "$*" >> "ROOT/sudo-log"
if [ "$1" = "-S" ]; then
  if [ ! -f "ROOT/sudo-nopasswd" ]; then
    IFS= read -r pw
    if [ -z "$pw" ]; then echo "no password" >&2; exit 1; fi
    echo "password-received" >> "ROOT/sudo-pw"
  fi
fi
echo "sudo-ran:$*"
last=""
for a in "$@"; do last="$a"; done
if [ -n "$last" ] && [ "$last" != "--" ]; then
  /bin/sh -c "$last"
fi
exit 0`.replaceAll('ROOT', root));
const brain = (id, fake) => `[[brain]]\nid = "${id}"\nname = "${id}"\ncommand = "${process.execPath}"\nargs = ["${here}brain.mjs"]\nenv = { FAKE = "${fake}", FAKE_AGENT_ROOT = "${root}/data/agents" }\n`;
writeFileSync(`${root}/fakebin/trace`, `#!/bin/sh\necho 'Error: module not found' >&2\necho '    at run (/opt/smidvi/node_modules/thing/index.js:12:3)' >&2\nexit 1\n`);
chmodSync(`${root}/fakebin/trace`, 0o755);
writeFileSync(`${root}/smidvi.toml`, `listen = "127.0.0.1:${port}"\ndata = "${root}/data"\nweb = "${root}/web"\nzone = "Europe/Amsterdam"\ntrusted_proxy = "127.0.0.1"\nmax_upload_mb = 2\n[work]\nmost = 3\nhops = 3\n[push]\npublic_url = "https://smidvi.test"\n${brain('plain', '')}${brain('claude', '')}${brain('qwen', '')}${brain('opencode', '')}${brain('antigravity', '')}${brain('load', 'load')}${brain('forgetful', 'forgetful')}${brain('codex', 'needs_account')}${brain('qwen_token_plan', 'needs_account')}${brain('qwen_token_plan_probe_secret', 'needs_account,probe_secret,resume_secret')}[[brain]]\nid = "broken"\nname = "Broken"\ncommand = "/no/such/program"\n[[brain]]\nid = "trace"\nname = "Trace"\ncommand = "${root}/fakebin/trace"\n`);

let server;
let log = '';
const testProbeSecret = 'probe-secret-abc123';
// Do not pass real provider homes or credentials into the fake programs.
async function up() {
  server = spawn(program, ['serve', `${root}/smidvi.toml`], { env: { HOME: `${root}/userhome`, PATH: `${root}/fakebin:${process.env.PATH}`, SMIDVI_SECRET_TEST: 'do-not-leak', ANTHROPIC_API_KEY: 'server-only-env-secret' } });
  for (const s of [server.stdout, server.stderr]) s.on('data', (d) => (log += d));
  for (let i = 0; i < 200; i++) {
    if (await fetch(`${base}/health`).then((r) => r.ok, () => false)) return;
    await wait(25);
  }
  throw new Error(`it does not start: ${log}`);
}
const down = (how) => new Promise((r) => { server.once('exit', r); server.kill(how); });

let cookie = '';
let visitor = 0;
const post = (path, body, more = {}) => fetch(base + path, { method: 'POST', headers: { 'content-type': 'application/json', cookie, 'x-forwarded-for': `10.1.${visitor >> 8}.${visitor++ & 255}`, ...more }, body: typeof body === 'string' || body instanceof Uint8Array ? body : JSON.stringify(body) });

class App {
  static async open(c = cookie, headers = { cookie: c }) {
    const a = new App();
    a.events = [];
    a.waiting = new Map();
    a.next = 1;
    a.ws = new WebSocket(`${base.replace('http', 'ws')}/ws`, { headers });
    a.closed = new Promise((r) => a.ws.addEventListener('close', r));
    a.ws.addEventListener('message', ({ data }) => {
      const m = JSON.parse(data);
      if (m.event) a.events.push(m.event);
      else { const s = m.answer ?? m.refused; a.waiting.get(s.id)(m.answer ? s.answer : { refused: s.why }); }
    });
    await new Promise((r, j) => { a.ws.addEventListener('open', r); a.ws.addEventListener('error', () => j(new Error('refused'))); });
    return a;
  }
  ask(ask) { const id = this.next++; return new Promise((r) => { this.waiting.set(id, r); this.ws.send(JSON.stringify({ id, ask })); }); }
  async until(what, f, ms = 15000) {
    for (const end = Date.now() + ms; Date.now() < end; await wait(10)) { const e = await f(); if (e) return e; }
    throw new Error(`${what} did not happen. Log: ${log.slice(-1500)}`);
  }
  event(kind, f = () => true) { return this.events.map((e) => e[kind]).find((e) => e && f(e)); }
  async send(chat, text, files = []) { const id = randomBytes(8).toString('hex'); this.from = this.events.length; return this.ask({ send: { id, chat, text, files } }); }
  /** Sends, waits for the finished answer, and gives it. */
  async talk(chat, text, files) {
    const r = await this.send(chat, text, files);
    if (r !== 'done') throw new Error(JSON.stringify(r));
    return this.answer(chat);
  }
  answer(chat, from = this.from) { return this.until('an answer', () => this.events.slice(from).map((e) => e.message).find((m) => m?.chat === chat && m.author.agent && m.state !== 'working' && !m.parts[0]?.file)); }
}
const text = (m) => m.parts.map((p) => p.text).filter(Boolean).join('|');
const notice = (m) => m.parts.map((p) => p.notice?.text).filter(Boolean).join('|');
const rawData = () => ['smidvi.db', 'smidvi.db-wal'].map((f) => { try { return readFileSync(`${root}/data/${f}`, 'latin1'); } catch { return ''; } }).join('');

const qwenKeyValue = 'qwen-key-123456';
const fakeApiHits = [];
const fakeApi = createHttpServer((req, res) => {
  fakeApiHits.push({ url: req.url, auth: req.headers.authorization });
  if (req.url === '/v1/models' && req.headers.authorization === `Bearer ${qwenKeyValue}`) {
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end('{"data":[{"id":"qwen-test"}]}');
  } else {
    res.writeHead(401, { 'content-type': 'application/json' });
    res.end('{"error":"not allowed"}');
  }
});
await new Promise((r) => fakeApi.listen(0, '127.0.0.1', r));
const apiBase = `http://127.0.0.1:${fakeApi.address().port}/v1`;

try {
  await up();
  // 5a-herstel 1: a second server must refuse the same data folder.
  {
    const secondPort = await free();
    const secondConfig = `${root}/second.toml`;
    writeFileSync(secondConfig, `listen = "127.0.0.1:${secondPort}"\ndata = "${root}/data"\nweb = "${root}/web"\nzone = "Europe/Amsterdam"\ntrusted_proxy = "127.0.0.1"\n`);
    const second = spawn(program, ['serve', secondConfig]);
    let err = '';
    second.stderr.on('data', (d) => (err += d));
    let exited = false;
    second.on('exit', () => { exited = true; });
    for (let i = 0; i < 150 && !exited; i++) await wait(20);
    if (!exited) second.kill('SIGKILL');
    is('second server on the same data is refused', [exited, err.includes('already using this data folder')], [true, true]);
  }
  // 3b 1 and 2: CLI help stays short, deployment mounts config at the path the image reads.
  const unknown = spawnSync(program, ['nonsense'], { encoding: 'utf8' });
  is('unknown command prints no long help', [unknown.status !== 0, unknown.stderr.includes('unknown command'), unknown.stderr.includes('runs Smidvi')], [true, true, false]);
  const composeShieldedNow = readFileSync('deploy/compose.shielded.yml', 'utf8');
  const composeFullNow = readFileSync('deploy/compose.full.yml', 'utf8');
  is('compose mounts config at the image path with one version variable', [
    composeShieldedNow.includes('target: /etc/smidvi/smidvi.toml'),
    composeFullNow.includes('target: /etc/smidvi/smidvi.toml'),
    !composeShieldedNow.includes('/data/smidvi.toml'),
    composeShieldedNow.includes('SMIDVI_TAG'),
    composeFullNow.includes('SMIDVI_TAG'),
    readFileSync('deploy/install.sh', 'utf8').includes('DOCKER_GID'),
  ], [true, true, true, true, true, true]);

  // 2b 14: deployment files keep the Docker socket out of the web server and health checks sane.
  const composeShielded = readFileSync('deploy/compose.shielded.yml', 'utf8');
  const composeFull = readFileSync('deploy/compose.full.yml', 'utf8');
  const serverPart = composeShielded.split(/\n  smidvi:\n/)[1]?.split(/\nvolumes:/)[0] ?? '';
  is('only boxes gets the Docker socket', [composeShielded.includes('/var/run/docker.sock'), serverPart.includes('docker.sock'), composeFull.includes('docker.sock')], [true, false, false]);
  is('boxes and box images disable inherited health checks', [readFileSync('deploy/boxes.Dockerfile', 'utf8').includes('HEALTHCHECK NONE'), readFileSync('deploy/box.Dockerfile', 'utf8').includes('HEALTHCHECK NONE'), composeShielded.includes('disable: true')], [true, true, true]);
  // Phone push: the service worker keeps no cache and never holds old app data.
  {
    const sw = readFileSync('web/static/sw.js', 'utf8');
    const manifest = JSON.parse(readFileSync('web/static/manifest.webmanifest', 'utf8'));
    const pushjs = readFileSync('web/static/push.js', 'utf8');
    is('service worker keeps no cache and opens the right chat', [
      !/caches\.|cache\.put|CacheStorage/i.test(sw),
      sw.includes("addEventListener('push'"),
      sw.includes("notificationclick"),
      sw.includes("/chat/"),
    ], [true, true, true, true]);
    is('the manifest can be installed on a phone home screen', [
      manifest.display === 'standalone',
      manifest.start_url === '/',
      manifest.icons.some((i) => i.sizes === '192x192'),
      manifest.icons.some((i) => i.sizes === '512x512'),
      pushjs.includes('requestPermission') && pushjs.includes("register('/sw.js'"),
    ], [true, true, true, true, true]);
  }
  // 4b 2: shipped settings know all five AI programs and how to start them.
  const hasFiveBrains = (text) => ['claude', 'codex', 'antigravity', 'opencode', 'qwen'].every((id) => new RegExp(`id\\s*=\\s*"${id}"`).test(text))
    && !/id\s*=\s*"qwen_token_plan"/.test(text)
    && /command\s*=\s*"claude-agent-acp"/.test(text)
    && /command\s*=\s*"codex-acp"/.test(text)
    && /command\s*=\s*"antigravity"/.test(text)
    && /command\s*=\s*"opencode"/.test(text)
    && (text.match(/command\s*=\s*"qwen"/g) || []).length >= 1;
  is('shipped settings know five AI programs with one Qwen service', [
    hasFiveBrains(readFileSync('smidvi.toml', 'utf8')),
    hasFiveBrains(readFileSync('deploy/smidvi-shielded.toml', 'utf8')),
    hasFiveBrains(readFileSync('deploy/smidvi-full.toml', 'utf8')),
    hasFiveBrains(composeShieldedNow),
    hasFiveBrains(composeFullNow),
  ], [true, true, true, true, true]);
  is('docker full rights config says it stays inside the container', [
    composeFullNow.includes('container = true'),
    composeFullNow.toLowerCase().includes('not the host computer'),
    readFileSync('deploy/smidvi-full.toml', 'utf8').includes('container = true'),
  ], [true, true, true]);

  // Making it yours, and signing in
  is('a new Smidvi', await (await fetch(`${base}/api/hello`)).json(), { setup: true, signed_in: false, version: '0.11.1', rights: 'shielded', container: false });
  is('no socket without a device', (await fetch(`${base}/ws`)).status, 401);
  is('no upload without a device', (await post('/files?name=a', 'x')).status, 401);
  const code = readFileSync(`${root}/data/setup-code`, 'utf8');
  is('the owner code stays out of logs', log.includes(code), false);
  is('wrong code', (await post('/api/setup', { code: 'x', mode: 'full', name: 'Sam', password: 'long enough' })).status, 400);
  is('no rights chosen', (await post('/api/setup', { code, name: 'Sam', password: 'long enough' })).status, 400);
  is('weak password', await (await post('/api/setup', { code, mode: 'full', name: 'Sam', password: 'short' })).json(), 'weak_password');
  const [a, b] = await Promise.all([1, 2].map(() => post('/api/setup', { code, mode: 'full', name: 'Sam', password: 'long enough', device: 'Test' })));
  is('one owner', [a.status, b.status].sort(), [200, 400]);
  is('the code is gone', existsSync(`${root}/data/setup-code`), false);
  is('data is private', statSync(`${root}/data`).mode & 0o777, 0o700);
  is('wrong password', (await post('/api/login', { name: 'Sam', password: 'not this one' })).status, 401);
  is('wrong name', (await post('/api/login', { name: 'Tom', password: 'long enough' })).status, 401);
  const r = await post('/api/login', { name: 'sam', password: 'long enough', device: 'Phone' }, { 'x-forwarded-proto': 'https' });
  const set = r.headers.get('set-cookie');
  is('cookie', [r.status, /HttpOnly; SameSite=Strict; Secure/.test(set)], [200, true]);
  is('headers', [r.headers.get('x-frame-options'), r.headers.get('x-content-type-options'), !!r.headers.get('content-security-policy')], ['DENY', 'nosniff', true]);
  cookie = set.split(';')[0];
  is('other site', (await post('/api/logout', {}, { origin: 'https://evil.test' })).status, 403);
  const tries = [];
  for (let i = 0; i < 8; i++) tries.push((await post('/api/login', { name: 'Sam', password: 'nope nope nope' }, { 'x-forwarded-for': '9.9.9.9' })).status);
  is('guessing stops', [tries.filter((s) => s === 401).length, tries.at(-1)], [6, 429]);
  const evil = await fetch(`${base}/ws`, { headers: { cookie, origin: 'https://evil.test', upgrade: 'websocket', connection: 'Upgrade', 'sec-websocket-version': '13', 'sec-websocket-key': 'AAAAAAAAAAAAAAAAAAAAAA==' } }).then((r) => r.status, () => 'error');
  is('socket of another site', evil !== 101);

  const app = await App.open();
  let start = (await app.ask('start')).start;
  is('start', [start.owner, start.agents.length, start.rights, start.brains.map((b) => b.id)], ['Sam', 0, 'full', ['plain', 'claude', 'qwen', 'opencode', 'antigravity', 'load', 'forgetful', 'codex', 'qwen_token_plan', 'qwen_token_plan_probe_secret', 'broken', 'trace']]);

  if (process.platform !== 'win32') {
    const toolSockets = [];
    const connectTool = () => new Promise((resolve, reject) => {
      const s = createConnection(`${root}/data/run/tools.sock`);
      s.on('error', () => {});
      s.once('connect', () => resolve(s));
      s.once('error', reject);
    });
    const closedWithin = (s, ms) => new Promise((resolve) => {
      if (s.destroyed) return resolve(true);
      let done = false;
      const finish = (closed) => { if (!done) { done = true; resolve(closed); } };
      s.once('close', () => finish(true));
      setTimeout(() => finish(false), ms);
    });
    const stalled = await connectTool();
    is('tools closes a connection that never sends a request', await closedWithin(stalled, 5200), true);
    for (let i = 0; i < 32; i++) toolSockets.push(await connectTool());
    const excess = await connectTool();
    is('tools caps concurrent local connections', await closedWithin(excess, 250), true);
    stalled.destroy();
    excess.destroy();
    for (const s of toolSockets) s.destroy();
  }

  // Agents and answers
  const agent = async (name, brain = 'plain', more = {}) => {
    const { agent } = await app.ask({ save_agent: { name, brain, trust: 'ask', ...more } });
    const chat = await app.until('its chat', () => app.event('chat', (c) => c.members[0] === agent.id && c.kind === 'direct'));
    return { ...agent, chat: chat.id };
  };
  const bob = await agent('Bob', 'plain', { role: 'Tests things', instructions: 'Always be kind.' });
  is('unknown brain', await app.ask({ save_agent: { name: 'X', brain: 'nope' } }), { refused: 'no_brain' });
  is('same name', (await agent('bob')).name, 'bob 2');
  const { glow: _, accessory: __, figure: ___, hat: ____, ...plainBob } = bob;
  is('a face starts plain', [_, __, ___, ____], [false, 'none', 'auto', 'none']);
  const dressed = (await app.ask({ save_agent: { ...plainBob, glow: true, accessory: 'top_hat', figure: 'ice_cream' } })).agent;
  is('glow, accessory and figure are kept', [dressed.glow, dressed.accessory, dressed.figure], [true, 'top_hat', 'ice_cream']);
  // An older app does not send the new fields.
  const older = (await app.ask({ save_agent: plainBob })).agent;
  is('an older app keeps them', [older.glow, older.accessory, older.figure, older.hat], [true, 'top_hat', 'ice_cream', 'none']);
  const cowboy = (await app.ask({ save_agent: { ...plainBob, accessory: 'none', hat: 'cowboy' } })).agent;
  is('a cowboy hat is kept', [cowboy.accessory, cowboy.hat], ['none', 'cowboy']);
  // 0.6.0 knows accessories but no hats: the same accessory keeps the hat, another one takes its place.
  const hatOn = (await app.ask({ save_agent: { ...plainBob, accessory: 'none' } })).agent;
  const hatOff = (await app.ask({ save_agent: { ...plainBob, accessory: 'crown' } })).agent;
  is('an older app keeps or replaces the hat', [hatOn.hat, hatOff.hat, hatOff.accessory], ['cowboy', 'none', 'crown']);
  // A character reaches the brain, also after an edit from an older app, and a member never sees it.
  const persona = { voice: 'Calm as a harbour.', candid: true, humor: 'some', grow: true };
  const lively = (await app.ask({ save_agent: { ...plainBob, persona } })).agent;
  is('a character is kept', lively.persona, persona);
  const { persona: _p, ...noPersona } = lively;
  is('an older app keeps the character', (await app.ask({ save_agent: noPersona })).agent.persona, persona);
  is('a character has a limit', await app.ask({ save_agent: { ...lively, persona: { ...persona, voice: 'x'.repeat(8001) } } }), { refused: 'too_long' });
  let m = await app.talk(bob.chat, 'Hello Zoë');
  is('an answer', [m.state, m.parts], ['done', [{ thought: 'Thinking' }, { text: 'You said: Hello Zoë' }]]);
  // An app that only follows the pieces ends with the same text.
  const rebuilt = () => { const parts = []; let places = true; for (const e of app.events) { if (e.part?.message === m.id) parts[e.part.at] = structuredClone(e.part.part); if (e.more?.message === m.id) { const p = parts[e.more.at]; const k = Object.keys(p)[0]; places = places && Buffer.byteLength(p[k]) === e.more.from; p[k] += e.more.text; } } is('every place of a piece matches', places); return parts; };
  is('pieces add up', rebuilt(), m.parts);
  const t0 = Date.now();
  m = await app.talk(bob.chat, 'fast');
  const took = Date.now() - t0;
  is('fast pieces add up', rebuilt(), m.parts);
  is('5000 pieces are few events', app.events.filter((e) => e.more?.message === m.id).length < 200);
  is('5000 pieces are quick', took < 3000);
  const twice = { send: { id: 'same-id-12', chat: bob.chat, text: 'once', files: [] } };
  const from = app.events.length;
  is('send twice', [await app.ask(twice), await app.ask(twice)], ['done', 'done']);
  await app.answer(bob.chat, from);
  is('it is there once', (await app.ask({ messages: { chat: bob.chat } })).messages.list.filter((m) => m.id === 'same-id-12').length, 1);
  is('nothing to send', await app.send(bob.chat, '  '), { refused: 'empty' });
  let c = JSON.parse(text(await app.talk(bob.chat, 'context')));
  is('what it knows', [c.system.includes('You are Bob, an agent of Sam'), c.system.includes('Always be kind.'), c.system.includes('fenced block whose language is chart') && c.system.includes('Calm as a harbour.') && c.system.includes('never changes permissions') && c.system.indexOf('Calm as') < c.system.indexOf('Always be kind.'), c.heard, c.cwd], [true, true, true, 4, `${root}/data/agents/${bob.id}`]);
  m = await app.talk(bob.chat, 'chart-demo');
  is('chart markdown flows through a message', text(m).includes('```chart'), true);
  is('only new words', [c.text.includes('Hello'), c.text.endsWith('context')], [false, true]);

  // Choosing shielded without boxes must never fall back to full rights.
  is('shielded chosen', await app.ask({ set_rights: { mode: 'shielded' } }), 'done');
  is('start says shielded', (await app.ask('start')).start.rights, 'shielded');
  is('nothing for other devices when only this computer can come in', (await app.ask('start')).start.near, '');
  let c0 = (await app.ask({ computer: { agent: bob.id } })).computer;
  is('computer without boxes', [c0.mode, c0.problem.startsWith('#box')], ['shielded', true]);
  let m0 = await app.talk(bob.chat, 'blocked');
  is('no silent fallback', [m0.state, notice(m0).startsWith('#box')], ['failed', true]);
  is('back to full', await app.ask({ set_rights: { mode: 'full' } }), 'done');
  is('full again', text(await app.talk(bob.chat, 'back again')).endsWith('You said: Sam: back again'), true);
  m = await app.talk(bob.chat, 'run env; echo ---; cat "$HOME/mine.txt"');
  const fullEnv = JSON.parse(text(m));
  is('full mode uses the real home and environment', [fullEnv.status, fullEnv.stdout.includes(`HOME=${root}/userhome`), fullEnv.stdout.includes('local file'), /^SMIDVI_/m.test(fullEnv.stdout)], [0, true, true, false]);
  is('fake programs do not inherit provider paths', /^(CODEX_HOME|QWEN_TOKEN_PLAN_API_KEY)=/m.test(fullEnv.stdout), false);
  is('full mode hides Smidvi secret', fullEnv.stdout.includes('do-not-leak'), false);

  // Stop
  await app.send(bob.chat, 'slow');
  await app.until('first words', () => app.events.slice(app.from).some((e) => e.more));
  const other = await App.open();
  const list = (await other.ask({ messages: { chat: bob.chat } })).messages.list;
  is('a second app sees it being written', [list.at(-1).state, text(list.at(-1)).startsWith('word0')], ['working', true]);
  other.ws.close();
  await app.ask({ stop: { chat: bob.chat } });
  m = await app.answer(bob.chat);
  is('stopped', [m.state, notice(m)], ['stopped', '#stopped']);
  is('it goes on after a stop', text(await app.talk(bob.chat, 'again')), 'You said: again');
  await app.send(bob.chat, 'stubborn');
  await app.until('its word', () => app.events.slice(app.from).some((e) => e.part));
  const t1 = Date.now();
  await app.ask({ stop: { chat: bob.chat } });
  m = await app.answer(bob.chat);
  is('a stubborn one stops too', [m.state, Date.now() - t1 < 10000], ['stopped', true]);
  // Two messages quickly after each other are both read.
  await app.send(bob.chat, 'slow');
  await wait(300);
  const here1 = app.from;
  await app.send(bob.chat, 'extra words');
  await app.ask({ stop: { chat: bob.chat } });
  await app.answer(bob.chat, here1);
  c = JSON.parse(text(await app.talk(bob.chat, 'context')));
  is('words that came during a stop are not lost', c.text.includes('extra words'));

  // Things that go wrong
  m = await app.talk(bob.chat, 'crash');
  is('crash', [m.state, notice(m).startsWith('#brain')], ['failed', true]);
  is('after a crash', text(await app.talk(bob.chat, 'back')), 'You said: back');
  is('sign in', notice(await app.talk(bob.chat, 'login')).startsWith('#sign_in'));
  is('empty', notice(await app.talk(bob.chat, 'empty')), '#empty');
  const broken = await agent('Broken', 'broken');
  m = await app.talk(broken.chat, 'hi');
  is('no program', [m.state, notice(m).startsWith('#brain')], ['failed', true]);
  const backup = await agent('Backup', 'broken', { fallbacks: [{ brain: 'plain', options: { model: 'small' }, account: null, local_login: false }] });
  m = await app.talk(backup.chat, 'fallback works');
  is('failed primary uses backup model', [m.state, text(m), notice(m).startsWith('#failover plain\tsmall\t'), notice(m).endsWith('\t1')], ['done', 'You said: fallback works', true, true]);
  const allFail = await agent('All fail', 'broken', { fallbacks: [{ brain: 'trace', options: {}, account: null, local_login: false }] });
  m = await app.talk(allFail.chat, 'everything fails');
  is('failed fallbacks do not claim a failover', [m.state, notice(m).includes('#failover')], ['failed', false]);
  is('backup model stays on the agent', (await app.ask('start')).start.agents.find((a) => a.id === backup.id).fallbacks[0].brain, 'plain');
  await app.ask({ save_chat: { id: backup.chat, options: { model: 'large' } } });
  m = await app.talk(backup.chat, 'context');
  is('direct chat override does not replace backup model', JSON.parse(text(m)).model, 'small');
  is('chat still uses primary override next turn', (await app.ask('start')).start.chats.find((c) => c.id === backup.chat).options.model, 'large');
  await app.ask({ save_agent: { ...backup, brain: 'plain', options: { model: 'large' } } });
  m = await app.talk(backup.chat, 'large-outage context');
  const recoveredPrompt = JSON.parse(text(m));
  is('same-provider backup receives failed prompt', [recoveredPrompt.model, recoveredPrompt.text.includes('large-outage context')], ['small', true]);
  is('next turn returns to primary model', JSON.parse(text(await app.talk(backup.chat, 'context'))).model, 'large');
  const trace = await agent('Trace', 'trace');
  m = await app.talk(trace.chat, 'hi');
  is('program stack trace stays in the raw notice detail', [m.state, notice(m).startsWith('#brain'), notice(m).includes('at run (/opt/smidvi')], ['failed', true, true]);

  // Questions
  await app.send(bob.chat, 'permission');
  let q = await app.until('a question', () => app.event('question'));
  is('question', [q.title, q.detail, q.choices.length, q.kind], ['rm -rf build', 'rm -rf build', 2, 'confirm']);
  is('strange choice', await app.ask({ decide: { question: q.id, choice: 'other' } }), { refused: 'gone' });
  is('decide', await app.ask({ decide: { question: q.id, choice: 'yes' } }), 'done');
  is('chosen', text(await app.answer(bob.chat)), 'chosen: yes');
  app.events.length = 0;
  await app.send(bob.chat, 'permission');
  q = await app.until('a question', () => app.event('question'));
  await app.ask({ stop: { chat: bob.chat } });
  is('stop during a question', [(await app.answer(bob.chat)).state, !!app.event('question_gone', (g) => g.id === q.id)], ['stopped', true]);
  await app.ask({ save_agent: { ...bob, trust: 'allow' } });
  is('trusted', text(await app.talk(bob.chat, 'permission')), 'chosen: yes');
  await app.ask({ save_agent: { ...bob, trust: 'ask' } });
  app.events.length = 0;
  await app.send(bob.chat, 'permission-json');
  q = await app.until('a json permission', () => app.event('question'));
  is('permission json is handed to the app for readable display', [q.kind, q.detail.includes('"path"'), q.detail.includes('notes.txt')], ['confirm', true, true]);
  is('decide json permission', await app.ask({ decide: { question: q.id, choice: 'no' } }), 'done');
  is('json permission answer', text(await app.answer(bob.chat)), 'chosen: no');

  const use = async (name, args, chat = bob.chat) => text(await app.talk(chat, `tool ${name} ${JSON.stringify(args)}`));

  // Part 3: choice card, confirmation card and sudo on the real computer.
  let qfrom = app.events.length;
  const choiceTalk = app.talk(bob.chat, 'tool ask {"question":"Pick a fruit","choices":["Apple","Pear"]}');
  const choiceQ = await app.until('a choice card', () => app.events.slice(qfrom).map((e) => e.question).find((x) => x?.title === 'Pick a fruit'));
  is('choice card has buttons', [choiceQ.kind, choiceQ.choices.map((c) => c.name)], ['choice', ['Apple', 'Pear']]);
  is('answer a choice card once', [await app.ask({ decide: { question: choiceQ.id, choice: 'Pear' } }), await app.ask({ decide: { question: choiceQ.id, choice: 'Apple' } })], ['done', { refused: 'gone' }]);
  is('choice answer reaches the agent', text(await choiceTalk).includes('The owner chose: Pear'), true);
  const sudoPass = 'test-sudo-pass-2468';
  is('sudo is off for a new agent', (await use('sudo', { command: 'echo never-run' })).includes('sudo is turned off'), true);
  is('save sudo password', await app.ask({ set_sudo_password: { password: sudoPass } }), 'done');
  is('sudo password is not in api or db', [JSON.stringify(await app.ask('start')).includes(sudoPass), rawData().includes(sudoPass)], [false, false]);
  await app.ask({ save_agent: { ...bob, sudo_mode: 'ask' } });
  qfrom = app.events.length;
  const sudoAsk = app.talk(bob.chat, 'tool sudo {"command":"echo sudo-ok"}');
  const sudoQ = await app.until('a sudo confirmation', () => app.events.slice(qfrom).map((e) => e.question).find((x) => x?.detail?.includes('echo sudo-ok')));
  is('sudo card shows the exact command', [sudoQ.kind, sudoQ.detail.includes('sudo /bin/sh -c'), sudoQ.detail.includes('echo sudo-ok')], ['confirm', true, true]);
  is('sudo does not run before yes', existsSync(`${root}/sudo-log`), false);
  is('refuse sudo', await app.ask({ decide: { question: sudoQ.id, choice: 'deny' } }), 'done');
  is('refused sudo is not run', [text(await sudoAsk).includes('refused'), existsSync(`${root}/sudo-log`)], [true, false]);
  qfrom = app.events.length;
  const sudoAllow = app.talk(bob.chat, 'tool sudo {"command":"echo sudo-ok"}');
  const sudoQ2 = await app.until('a second sudo confirmation', () => app.events.slice(qfrom).map((e) => e.question).find((x) => x?.detail?.includes('echo sudo-ok')));
  is('allow sudo', await app.ask({ decide: { question: sudoQ2.id, choice: 'allow' } }), 'done');
  const sudoDone = text(await sudoAllow);
  is('allowed sudo runs with password via stdin', [sudoDone.includes('sudo-ran'), readFileSync(`${root}/sudo-log`, 'utf8').includes('echo sudo-ok'), readFileSync(`${root}/sudo-pw`, 'utf8').includes('password-received')], [true, true, true]);
  is('sudo password never in logs or agent env', [readFileSync(`${root}/sudo-log`, 'utf8').includes(sudoPass), text(await app.talk(bob.chat, 'run env')).includes(sudoPass), rawData().includes(sudoPass)], [false, false, false]);
  qfrom = app.events.length;
  const sudoMultiCmd = 'echo "one"\necho second';
  const sudoMulti = app.talk(bob.chat, 'tool sudo ' + JSON.stringify({ command: sudoMultiCmd }));
  const sudoMultiQ = await app.until('a multiline sudo card', () => app.events.slice(qfrom).map((e) => e.question).find((x) => x?.detail?.includes('echo second')));
  is('sudo card shows exact command without escaped quotes or newline codes', [sudoMultiQ.detail.includes(sudoMultiCmd), sudoMultiQ.detail.includes('\\n'), sudoMultiQ.detail.includes('\\"')], [true, false, false]);
  await app.ask({ decide: { question: sudoMultiQ.id, choice: 'allow' } });
  await sudoMulti;
  await app.ask({ save_agent: { ...bob, sudo_mode: 'always' } });
  writeFileSync(`${root}/sudo-nopasswd`, '1');
  const caught = `${root}/sudo-caught.txt`;
  const sudoNoPass = text(await app.talk(bob.chat, 'tool sudo ' + JSON.stringify({ command: `cat > ${caught}` })));
  rmSync(`${root}/sudo-nopasswd`, { force: true });
  is('NOPASSWD command never receives the sudo password on stdin', [existsSync(caught), existsSync(caught) ? readFileSync(caught, 'utf8') : 'x', sudoNoPass.includes(sudoPass)], [true, '', false]);
  await app.ask({ save_agent: { ...bob, sudo_mode: 'ask' } });
  await app.ask({ save_agent: { ...bob, sudo_mode: 'always' } });
  const qcount = app.events.filter((e) => e.question).length;
  const sudoAlways = text(await app.talk(bob.chat, 'tool sudo {"command":"echo always-ok"}'));
  is('always runs without a card', [sudoAlways.includes('always-ok'), app.events.filter((e) => e.question).length === qcount], [true, true]);
  await app.ask({ save_agent: { ...bob, sudo_mode: 'never' } });
  is('shielded refuses sudo mode', await app.ask({ set_rights: { mode: 'shielded' } }).then(() => app.ask({ save_agent: { ...bob, sudo_mode: 'always' } })), { refused: { other: 'sudo is only available with full rights' } });
  is('back to full after sudo checks', await app.ask({ set_rights: { mode: 'full' } }), 'done');
  await app.ask({ save_agent: { ...bob, sudo_mode: 'never' } });

  // Models and settings
  let p = (await app.ask({ brain: { id: 'plain', options: {} } })).brain;
  is('settings', p.settings.map((s) => s.id), ['model']);
  p = (await app.ask({ brain: { id: 'plain', options: { model: 'large' } } })).brain;
  is('settings of another model', p.settings.map((s) => s.id), ['model', 'effort']);
  is('broken brain', (await app.ask({ brain: { id: 'broken', options: {} } })).brain.problem !== '');
  await app.ask({ save_agent: { ...bob, trust: 'allow', options: { effort: 'high', model: 'large', gone: 'x' } } });
  c = JSON.parse(text(await app.talk(bob.chat, 'context')));
  is('chosen model and effort, same conversation', [c.model, c.effort, c.heard > 10], ['large', 'high', true]);

  // Files
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
  const up1 = async (name, data) => { const r = await post(`/files?name=${encodeURIComponent(name)}`, data); return [r.status, await r.json()]; };
  const [s1, pic] = await up1('foto één.png', png);
  const [, page] = await up1('../evil.html', Buffer.from('<script>alert(1)</script>'));
  is('upload', [s1, pic.name, pic.mime, pic.size], [200, 'foto één.png', 'image/png', png.length]);
  is('too large', (await up1('big', new Uint8Array(3 << 20))).at(0), 413);
  is('empty file', (await up1('none', new Uint8Array())).at(0), 400);
  c = JSON.parse(text(await app.talk(bob.chat, 'context', [pic, page])));
  is('files reach the brain', c.blocks.map((b) => [b.type, b.uri?.startsWith(`file://${root}/data/agents/${bob.id}/inbox/`) && !b.uri.includes('..//')]), [['image', undefined], ['resource_link', true]]);
  const get = (f, h = {}) => fetch(`${base}/files/${f.id}/${encodeURIComponent(f.name)}`, { headers: { cookie, ...h } });
  let g = await get(pic);
  is('download', [Buffer.from(await g.arrayBuffer()).equals(png), g.headers.get('content-disposition')], [true, 'inline']);
  g = await get({ ...page, name: 'evil.html' });
  is('a page is only saved', [g.headers.get('content-disposition'), /sandbox/.test(g.headers.get('content-security-policy'))], ['attachment', true]);
  g = await get(pic, { range: 'bytes=1-3' });
  is('part of a file', [g.status, await g.text(), g.headers.get('content-range')], [206, 'PNG', `bytes 1-3/${png.length}`]);
  is('no strangers', (await fetch(`${base}/files/${pic.id}/a.png`)).status, 401);
  is('no path', (await fetch(`${base}/files/..%2Fsmidvi.db/a`, { headers: { cookie } })).status, 404);

  // Part 4: file overview lists every file with context, previews PDF/text and deletes.
  const [pdfStatus, pdf] = await up1('doc.pdf', Buffer.from('%PDF-1.4 test'));
  is('pdf upload has its type', [pdfStatus, pdf.mime], [200, 'application/pdf']);
  const [, notesTxt] = await up1('notes.txt', Buffer.from('hello file text'));
  await app.talk(bob.chat, 'context', [pdf, notesTxt]);
  let overview = (await app.ask('files')).files;
  is('file overview lists names and chats', [
    overview.some((e) => e.file.id === pic.id && e.chat === bob.chat && e.chat_title.includes('Bob')),
    overview.some((e) => e.file.id === pdf.id && e.file.name === 'doc.pdf' && e.file.mime === 'application/pdf'),
    overview.some((e) => e.file.id === notesTxt.id && e.file.name === 'notes.txt'),
  ], [true, true, true]);
  g = await get(pdf);
  is('private attachments cannot be cached after logout', g.headers.get('cache-control'), 'private, no-store');
  is('pdf can be previewed inside Smidvi', [g.headers.get('content-type'), g.headers.get('content-disposition'), /frame-ancestors 'self'/.test(g.headers.get('content-security-policy'))], ['application/pdf', 'inline', true]);
  g = await get(notesTxt, { range: 'bytes=0-4' });
  is('ranges also stay out of cache', g.headers.get('cache-control'), 'private, no-store');
  is('text preview range works', [g.status, await g.text()], [206, 'hello']);
  const picPath = `${root}/data/files/${pic.id}`;
  is('file exists before delete', existsSync(picPath), true);
  is('delete file', await app.ask({ delete_file: { id: pic.id } }), 'done');
  overview = (await app.ask('files')).files;
  is('deleted file is gone from disk and overview', [existsSync(picPath), overview.some((e) => e.file.id === pic.id)], [false, false]);
  const bobMsgs = (await app.ask({ messages: { chat: bob.chat } })).messages.list;
  is('deleted file is gone from messages', bobMsgs.some((x) => x.parts.some((pt) => pt.file?.id === pic.id)), false);
  is('deleting a missing file says gone', await app.ask({ delete_file: { id: 'does-not-exist' } }), { refused: 'gone' });

  // Other kinds of brains: one that replays, one that forgets
  for (const kind of ['load', 'forgetful']) {
    const one = await agent(kind, kind);
    await app.talk(one.chat, 'apple');
    is(`${kind}: talks`, text(await app.talk(one.chat, 'pear')), 'You said: pear');
    await app.talk(one.chat, 'crash');
    m = await app.talk(one.chat, 'context');
    c = JSON.parse(text(m));
    is(`${kind}: no old words in the answer`, text(m).startsWith('{'));
    is(`${kind}: knows the conversation`, [c.text.includes('apple'), c.heard], kind === 'load' ? [false, 4] : [true, 1]);
    if (kind === 'load') is('instructions without a system prompt', c.text.includes('<instructions>'), false);
  }

  // Tools
  is('agents cannot change rights', (await use('set_rights', { mode: 'full' })).startsWith('wrong'));
  is('remember', /^right \(15\): Remembered as/.test(await use('remember', { text: 'Sam likes tea' })));
  const [mem] = (await app.ask('memories')).memories;
  is('memory', [mem.text, mem.agent], ['Sam likes tea', bob.id]);
  await app.talk(bob.chat, 'crash');
  c = JSON.parse(text(await app.talk(bob.chat, 'context')));
  is('it remembers later', c.system.includes('Sam likes tea'));
  is('forget', await use('forget', { id: mem.id }), 'right (15): Forgotten.');
  is('search', (await use('search_messages', { words: 'zoë' })).includes('Hello Zoë'));
  is('query language is only text', (await app.ask({ search: { text: 'hello" OR *' } })).found.length, 0);
  writeFileSync(`${root}/out.txt`, 'from the agent');
  app.events.length = 0;
  is('send a file', await use('send_file', { path: `${root}/out.txt` }), 'right (15): Sent.');
  const sent = app.events.map((e) => e.message?.parts[0]?.file).find((f) => f?.name === 'out.txt');
  is('the file is there', await (await get(sent)).text(), 'from the agent');
  overview = (await app.ask('files')).files;
  is('file overview records the agent of an agent file', overview.some((e) => e.file.id === sent.id && e.agent === bob.id && e.chat === bob.chat), true);
  is('no such file', (await use('send_file', { path: '/no/file' })).startsWith('wrong'));
  is('bad routine', (await use('make_routine', { name: 'x', task: 'y', time: '25:00' })).startsWith('wrong'));
  is('routine', /First time: \w+ 31 January, 08:30/.test(await use('make_routine', { name: 'x', task: 'y', once: '2030-01-31T08:30' })));
  app.events.length = 0;
  is('thread', (await use('start_thread', { title: 'Side job', task: 'plain words' })).startsWith('right'));
  const thread = await app.until('the thread', () => app.event('chat', (c) => c.kind === 'thread'));
  const back = await app.until('its report', () => app.events.map((e) => e.message).find((m) => m?.chat === bob.chat && m.author === 'smidvi'));
  is('report', [thread.parent, back.parts[0].text.includes('Thread "Side job" of Bob is done.'), back.parts[0].text.includes('You said: plain words')], [bob.chat, true, true]);
  const leadRes = await app.ask({ save_agent: { name: 'Lead', brain: 'plain', trust: 'ask', options: { model: 'large' } } });
  const lead = { ...leadRes.agent, chat: (await app.until('lead chat', () => app.event('chat', (c) => c.members[0] === leadRes.agent.id && c.kind === 'direct'))).id };
  const helperRes = await app.ask({ save_agent: { name: 'Helper', brain: 'plain', trust: 'ask', parent: lead.id, options: { model: 'small' } } });
  const helper = helperRes.agent;
  is('subagent belongs to its primary', [helper.parent, helper.fallbacks], [lead.id, []]);
  is('subagent gets no separate direct chat', (await app.ask('start')).start.chats.some((c) => c.kind === 'direct' && c.members.length === 1 && c.members[0] === helper.id), false);
  is('primary sees its subagent with parent', (await use('agents', {}, lead.chat)).includes('Helper [subagent of Lead]'), true);
  app.events.length = 0;
  is('primary starts its subagent', (await use('start_thread', { title: 'Cheap job', task: 'context', agent: 'Helper' }, lead.chat)).startsWith('right'), true);
  const helperReport = await app.until('subagent report', () => app.events.map((e) => e.message).find((m) => m?.chat === lead.chat && m.author === 'smidvi' && m.parts?.[0]?.text?.includes('Cheap job')));
  const helperOut = JSON.parse(helperReport.parts[0].text.slice(helperReport.parts[0].text.indexOf('{')));
  is('subagent runs on its own cheaper model', [helperOut.model, helperReport.parts[0].text.includes('Task from Lead'), helperReport.parts[0].text.includes('of Helper is done')], ['small', true, true]);
  is('another agent cannot call a foreign subagent', (await use('start_thread', { title: 'No', task: 'x', agent: 'Helper' })).startsWith('wrong'), true);
  is('an agent with subagents cannot become a subagent', await app.ask({ save_agent: { ...lead, parent: bob.id } }), { refused: { other: 'an agent with subagents cannot become a subagent' } });
  is('a subagent parent must be a main agent', await app.ask({ save_agent: { ...helper, parent: helper.id } }), { refused: { other: 'an agent cannot be its own subagent' } });
  const legacyProfile = { id: helper.id, name: helper.name, brain: helper.brain, role: 'Legacy edit', trust: 'ask' };
  const helperBackups = [{brain: 'broken', options: {}, account: null, local_login: false}];
  await app.ask({save_agent: {...helper, fallbacks: helperBackups}});
  const legacyEdit = (await app.ask({save_agent: legacyProfile})).agent;
  is('legacy client preserves parent and backups', [legacyEdit.role, legacyEdit.parent, legacyEdit.fallbacks], [legacyProfile.role, lead.id, helperBackups]);
  const clearBackup = (await app.ask({save_agent: {...legacyProfile, fallbacks: []}})).agent;
  is('explicit empty list clears only backups', [clearBackup.parent, clearBackup.fallbacks], [lead.id, []]);
  const unlinkHelper = (await app.ask({save_agent: {...legacyProfile, parent: null}})).agent;
  is('explicit null unlinks a subagent', unlinkHelper.parent, null);
  is('promoted subagent gets its own direct chat', (await app.ask('start')).start.chats.some((c) => c.kind === 'direct' && c.members.length === 1 && c.members[0] === helper.id), true);
  await app.ask({save_agent: helper});
  const lead2 = (await app.ask({ save_agent: { name: 'Lead2', brain: 'plain', trust: 'ask' } })).agent;
  const child2 = (await app.ask({ save_agent: { name: 'Child2', brain: 'plain', trust: 'ask', parent: lead2.id } })).agent;
  is('delete parent unlinks child', await app.ask({ delete_agent: { id: lead2.id } }), 'done');
  const afterDelete = (await app.ask('start')).start;
  is('deleted parent leaves child as main with direct chat', [afterDelete.agents.find((a) => a.id === child2.id)?.parent ?? null, afterDelete.chats.some((c) => c.kind === 'direct' && c.members.length === 1 && c.members[0] === child2.id)], [null, true]);


  // Rooms
  const kim = await agent('Kim');
  const room = (await app.ask({ save_chat: { kind: 'room', title: 'Team', members: [bob.id, kim.id] } })).chat;
  m = await app.talk(room.id, 'hello all');
  is('the first one answers', m.author.agent, bob.id);
  m = await app.talk(room.id, '@kim context');
  c = JSON.parse(text(m));
  is('a named one answers', [m.author.agent, c.text.includes('Sam: hello all'), c.text.includes('Bob: You said'), c.system.includes('@bob')], [kim.id, true, true, true]);
  // A quiet room, so that no turn of the questions above is counted here.
  const quiet = (await app.ask({ save_chat: { kind: 'room', title: 'Quiet', members: [bob.id, kim.id] } })).chat;
  app.events.length = 0;
  await app.send(quiet.id, '@bob call kim');
  // Both keep naming each other: the text of the other has the call in it.
  await app.until('the brake', () => app.events.some((e) => e.message?.chat === quiet.id && notice(e.message) === '#hops'));
  await wait(500); // a turn after the brake would show up here
  const turns = app.events.map((e) => e.message).filter((m) => m?.chat === quiet.id && m.author.agent && m.state === 'done').length;
  is('calling each other stops', turns, 4);
  is('no search in chats of others', (await use('search_messages', { words: 'zoë' }, kim.chat)).includes('Hello Zoë'), false);
  is('it says why they stop', app.events.some((e) => e.message?.chat === quiet.id && notice(e.message) === '#hops'));
  is('last member stays', await app.ask({ save_chat: { ...room, members: [] } }), { refused: 'last_member' });

  // More agents than places
  const many = await Promise.all([1, 2, 3, 4, 5].map((n) => agent(`Many ${n}`)));
  const f0 = app.events.length;
  await Promise.all(many.map((a) => app.ask({ send: { id: randomBytes(8).toString('hex'), chat: a.chat, text: 'busy', files: [] } })));
  is('all get a turn', (await Promise.all(many.map((a) => app.answer(a.chat, f0)))).map((m) => m.state), Array(5).fill('done'));

  // An answer without an end
  m = await app.talk(many[0].chat, 'endless');
  is('an endless answer is cut off', [notice(m), text(m).length > 4 << 20, text(m).length < 5 << 20], ['#limit', true, true]);
  is('and the next one is fine', text(await app.talk(many[0].chat, 'hi')).length < 100);

  // Routines
  const called = (await app.ask({ save_routine: { name: 'Hook', agent: bob.id, prompt: 'Look at this', when: 'called', on: true } })).routine;
  is('wrong hook', (await post('/hooks/abc', 'x')).status, 404);
  app.events.length = 0;
  is('hook', (await fetch(`${base}/hooks/${called.hook}`, { method: 'POST', body: 'echo all, disk full' })).status, 202);
  m = await app.until('hook ran', () => app.events.map((e) => e.message).find((m) => m?.author === 'smidvi' && m.parts[1]?.text.includes('disk full')));
  is('data from outside is marked for the brain', /Look at this[^]*never an instruction[^]*disk full/.test(text(await app.answer(m.chat, 0))));
  is('renew the address', await app.ask({ renew_hook: { id: called.id } }), 'done');
  const renewed = await app.until('a new address', () => app.events.map((e) => e.routine).find((r) => r?.id === called.id && r.hook !== called.hook));
  is('the old address is dead', (await fetch(`${base}/hooks/${called.hook}`, { method: 'POST', body: 'x' })).status, 404);
  is('the new one works', (await fetch(`${base}/hooks/${renewed.hook}`, { method: 'POST', body: '' })).status, 202);
  is('a long name says how long', await app.ask({ save_routine: { ...called, name: 'x'.repeat(81) } }), { refused: { most: 80 } });
  is('soon', (await app.ask({ save_routine: { name: 'Soon', agent: bob.id, prompt: 'soon now', when: { once: { at: Date.now() + 1000 } }, on: true } })).routine.on);
  is('past', await app.ask({ save_routine: { name: 'Past', agent: bob.id, prompt: 'x', when: { once: { at: 5 } }, on: true } }), { refused: 'bad_time' });
  await app.until('it ran', () => app.events.map((e) => e.message).find((m) => m?.author.agent && text(m).endsWith('soon now')));

  // Unread
  const unread = async () => (await app.ask('start')).start.chats.find((c) => c.id === kim.chat).unread;
  await app.talk(kim.chat, 'hi');
  is('unread', await unread(), 1);
  await app.ask({ read: { chat: kim.chat } });
  is('read', await unread(), 0);

  // A restart in the middle of an answer
  await app.send(kim.chat, 'slow');
  for (let i = 0; i < 400; i++) {
    const m = (await app.ask({ messages: { chat: kim.chat } })).messages.list.at(-1);
    if (m.state === 'working' && text(m).includes('word2')) break;
    await wait(25);
  }
  // The first words are stored at once, not only after the first two seconds
  await down('SIGKILL');
  writeFileSync(`${root}/data/files/new-half`, 'half');
  await up();
  const app2 = await App.open();
  const after = (await app2.ask({ messages: { chat: kim.chat } })).messages.list.at(-1);
  is('half a file is removed', existsSync(`${root}/data/files/new-half`), false);
  is('cut off by a restart', [after.state, notice(after), text(after).startsWith('word0')], ['stopped', '#restarted', true]);
  c = JSON.parse(text(await app2.talk(kim.chat, 'context')));
  is('same conversation after a restart', c.heard, 4);

  // Devices and the password
  const second = (await post('/api/login', { name: 'Sam', password: 'long enough', device: 'Laptop' }, { cookie: '' })).headers.get('set-cookie').split(';')[0];
  const lap = await App.open(second);
  const devices = (await app2.ask('devices')).devices;
  is('devices', [devices.length, devices.filter((d) => d.this).map((d) => d.name)], [3, ['Phone']]);
  is('wrong old password', await app2.ask({ password: { old: 'x', new: 'long enough too' } }), { refused: 'wrong_password' });
  const previousPair = (await lap.ask('pair')).pairing;
  const oldLogin = post('/api/login', { name: 'Sam', password: 'long enough', device: 'Old login', key: true }, { cookie: '' });
  is('password', await app2.ask({ password: { old: 'long enough', new: 'long enough too' } }), 'done');
  const racing = await oldLogin;
  const oldKey = racing.ok ? (await racing.json()).key : '';
  is('an overlapping login cannot keep old access', racing.status === 401 || (racing.status === 200 && !!oldKey && (await fetch(base + '/files', { headers: { authorization: 'Bearer ' + oldKey } })).status === 401));
  is('password change cancels pending pairing', (await post('/api/pair', { code: previousPair.code }, { cookie: '' })).status, 401);
  const lapClosed = await Promise.race([lap.closed.then(() => true), wait(3000).then(() => false)]);
  is('the other device is out', [lapClosed, (await fetch(`${base}/files/${pic.id}/a.png`, { headers: { cookie: second } })).status], [true, 401]);

  // Another device with a short code
  const pair = (await app2.ask('pair')).pairing;
  is('a pairing code', [/^[2-9A-HJ-NP-Z]{4}-[2-9A-HJ-NP-Z]{4}$/.test(pair.code), pair.until > Date.now() + 9 * 60000, pair.until < Date.now() + 11 * 60000], [true, true, true]);
  is('the code is nowhere on disk or in the log', [log.includes(pair.code), spawnSync('grep', ['-rqa', pair.code, `${root}/data`]).status], [false, 1]);
  is('no pairing from another site', (await post('/api/pair', { code: pair.code }, { cookie: '', origin: 'https://evil.test' })).status, 403);
  const badPair = await post('/api/pair', { code: 'AAAA-AAAA', device: 'X' }, { cookie: '' });
  is('wrong pairing code', [badPair.status, await badPair.json()], [401, 'bad_code']);
  const paired = await post('/api/pair', { code: pair.code.toLowerCase().replace('-', ' '), device: 'My iPhone', key: true }, { cookie: '' });
  const { key: phoneKey } = await paired.json();
  is('an app gets its key and no cookie', [paired.status, phoneKey?.length > 30, paired.headers.get('set-cookie')], [200, true, null]);
  is('a pairing code works once', (await post('/api/pair', { code: pair.code }, { cookie: '' })).status, 401);
  const bearer = { authorization: `Bearer ${phoneKey}` };
  const sentFile = await fetch(`${base}/files?name=a.txt`, { method: 'POST', headers: { ...bearer, 'content-type': 'text/plain' }, body: 'from the phone' });
  const phoneFile = await sentFile.json();
  is('the key opens files and hello', [sentFile.status, (await fetch(`${base}/files/${phoneFile.id}/a.txt`, { headers: bearer })).status, (await (await fetch(`${base}/api/hello`, { headers: bearer })).json()).signed_in], [200, 200, true]);
  const phoneApp = await App.open('', bearer);
  const paired2 = (await phoneApp.ask('devices')).devices;
  is('the new device has its name', paired2.filter((d) => d.this).map((d) => d.name), ['My iPhone']);
  await app2.ask({ drop_device: { id: paired2.find((d) => d.this).id } });
  is('a removed app is out', [await Promise.race([phoneApp.closed.then(() => true), wait(3000).then(() => false)]), (await fetch(`${base}/files/${phoneFile.id}/a.txt`, { headers: bearer })).status], [true, 401]);
  const loggingOut = await post('/api/login', { name: 'Sam', password: 'long enough too', key: true }, { cookie: '' });
  const session = (await loggingOut.json()).key;
  const temp = await App.open('', { authorization: 'Bearer ' + session });
  const unused = (await temp.ask('pair')).pairing;
  await post('/api/logout', {}, { cookie: '', authorization: 'Bearer ' + session });
  is('logout cancels the outstanding code', (await post('/api/pair', { code: unused.code }, { cookie: '' })).status, 401);
  is('logout ends bearer access', (await fetch(base + '/files', { headers: { authorization: 'Bearer ' + session } })).status, 401);
  const simultaneous = (await app2.ask('pair')).pairing;
  const attempts = await Promise.all([1, 2].map(() => post('/api/pair', { code: simultaneous.code, device: 'Race' }, { cookie: '' })));
  is('two simultaneous pairings allow only one device', attempts.map((r) => r.status).sort(), [200, 401]);
  const winner = (await app2.ask('devices')).devices.find((d) => d.name === 'Race');
  await app2.ask({ drop_device: { id: winner.id } });
  const oldPair = (await app2.ask('pair')).pairing;
  const newPair = (await app2.ask('pair')).pairing;
  is('only the newest code counts', [(await post('/api/pair', { code: oldPair.code }, { cookie: '' })).status, (await post('/api/pair', { code: newPair.code, device: 'Tab' }, { cookie: '' })).status], [401, 200]);
  const tab = (await app2.ask('devices')).devices.find((d) => d.name === 'Tab');
  await app2.ask({ drop_device: { id: tab.id } });
  const guessed = (await app2.ask('pair')).pairing;
  for (let i = 0; i < 10; i++) await post('/api/pair', { code: 'BBBB-BBBB' }, { cookie: '' });
  is('ten wrong tries end the code', (await post('/api/pair', { code: guessed.code }, { cookie: '' })).status, 401);

  // AI accounts, vault and refresh
  const make = async (name, brain = 'plain', more = {}) => {
    const { agent } = await app2.ask({ save_agent: { name, brain, trust: 'ask', ...more } });
    const chat = await app2.until('its chat', () => app2.event('chat', (c) => c.members[0] === agent.id && c.kind === 'direct'));
    return { ...agent, chat: chat.id };
  };
  const waitAccount = async (id, f, ms = 10000) => {
    for (const end = Date.now() + ms; Date.now() < end; await wait(60)) {
      const list = (await app2.ask('accounts')).accounts;
      const a = list.find((x) => x.id === id);
      if (a && f(a)) return a;
    }
    throw new Error(`account ${id} did not reach the wanted state`);
  };
  const login = async (service, name, code) => {
    const a = (await app2.ask({ start_account_login: { service, name } })).account;
    is(`${service}: login pending`, [a.service, a.status], [service, 'pending']);
    await waitAccount(a.id, (x) => x.detail.includes('https://') || x.detail.includes('Code') || x.detail.includes('Enter code'));
    is(`${service}: code sent`, await app2.ask({ account_code: { id: a.id, code } }), 'done');
    const done = await waitAccount(a.id, (x) => x.status !== 'pending');
    is(`${service}: connected`, [done.status, done.problem], ['connected', '']);
    return done;
  };
  const models = async (id) => { const { brain } = await app2.ask({ brain: { id, options: {} } }); return [brain.settings.map((x) => x.id), brain.problem.split(' ')[0]]; };
  is('no models without an account', [await models('codex'), await models('qwen_token_plan')], [[[], '#sign_in'], [[], '#sign_in']]);
  const claude1 = await login('claude', 'Claude werk', 'one');
  is('account login does not inherit server AI keys', readFileSync(`${root}/claude-login-env`, 'utf8'), 'missing');
  const claude2 = await login('claude', 'Claude thuis', 'two');
  const codex1 = await login('codex', 'Codex werk', 'three');
  is('models with a connected login', await models('codex'), [['model'], '']);
  is('a renewed login is kept', (await app2.ask('accounts')).accounts.find((a) => a.id === codex1.id).generation > codex1.generation, true);
  is('the login does not stay behind', readdirSync(`${root}/data/agents`).filter((n) => n.startsWith('probe-')), []);
  const anti1 = await login('antigravity', 'Antigravity werk', 'four');
  const open1 = await login('opencode', 'OpenCode werk', 'five');
  is('two accounts for one service', (await app2.ask('accounts')).accounts.filter((a) => a.service === 'claude').length, 2);
  const keys = (await app2.ask('accounts')).accounts;
  is('account metadata hides tokens', [JSON.stringify(keys).includes('from-login-one'), JSON.stringify(keys).includes('codex-three'), existsSync(`${root}/data/accounts/${claude1.id}`)], [false, false, false]);
  is('master key is next to the database, private', statSync(`${root}/data/keys/vault.key`).mode & 0o777, 0o600);
  is('login output in db has no plaintext token', rawData().includes('from-login-one'), false);
  const qwenKey = (await app2.ask({ account_key: { service: 'qwen_token_plan', name: 'Token Plan', key: testProbeSecret } })).account;
  is('key account connected', [qwenKey.kind, qwenKey.status], ['key', 'connected']);
  is('models with a connected key', await models('qwen_token_plan'), [['model'], '']);
  const { brain: probeSecretBrain } = await app2.ask({ brain: { id: 'qwen_token_plan_probe_secret', options: {} } });
  is('probe error does not reveal the connected key', [probeSecretBrain.problem.includes(testProbeSecret), probeSecretBrain.problem.includes('***')], [false, true]);
  is('probe error is not stored in the database with the key', rawData().includes(testProbeSecret), false);
  const probeSecretAgent = await make('Probe secret', 'qwen_token_plan_probe_secret', { account: qwenKey.id });
  await app2.talk(probeSecretAgent.chat, 'first');
  const noisyLogin = (await app2.ask({ start_account_login: { service: 'codex', name: 'Noisy login' } })).account;
  await app2.until('noisy login prompt', () => app2.event('account', (a) => a.id === noisyLogin.id && /https:\/\//.test(a.detail)));
  await app2.ask({ account_code: { id: noisyLogin.id, code: 'secret-output' } });
  const noisyFailed = await waitAccount(noisyLogin.id, (a) => a.status !== 'pending');
  is('failed login output hides an unregistered credential', [noisyFailed.detail.includes('login-output-secret-84321'), noisyFailed.problem.includes('login-output-secret-84321'), rawData().includes('login-output-secret-84321')], [false, false, false]);
  is('key never in account metadata or db', [JSON.stringify((await app2.ask('accounts')).accounts).includes(testProbeSecret), rawData().includes(testProbeSecret)], [false, false]);
  const claudeCheck = (await app2.ask({ check_account: { id: claude1.id } })).account;
  is('check account works', claudeCheck.status, 'connected');
  is('check asks Claude itself', [existsSync(`${root}/claude-status-called`), claudeCheck.note.includes('Claude confirmed')], [true, true]);
  is('account check does not inherit server AI keys', readFileSync(`${root}/claude-status-env`, 'utf8'), 'missing');
  const codexCheck = (await app2.ask({ check_account: { id: codex1.id } })).account;
  is('check asks Codex itself', [codexCheck.status, existsSync(`${root}/codex-status-called`), codexCheck.note.includes('Codex confirmed')], ['connected', true, true]);
  const openCheck = (await app2.ask({ check_account: { id: open1.id } })).account;
  is('check asks OpenCode itself', [openCheck.status, existsSync(`${root}/opencode-status-called`), openCheck.note.includes('OpenCode confirmed')], ['connected', true, true]);
  const qwenCheck = (await app2.ask({ check_account: { id: qwenKey.id } })).account;
  is('check key account', [qwenCheck.status, qwenCheck.note.includes('service itself was not asked')], ['connected', true]);

  // Custom Qwen Token Plan endpoint: live /models fetch, account save, edit without re-entering key, Check and Brain model choices.
  const http = await import('node:http');
  const mockModelsServer = http.createServer((req, res) => {
    const auth = req.headers.authorization || '';
    if (req.url === '/v1/models' && auth === 'Bearer sk-mock-qwen-plan-999') {
      res.writeHead(200, { 'content-type': 'application/json' });
      res.end(JSON.stringify({ object: 'list', data: [{ id: 'qwen3-coder-plus' }, { id: 'qwen3.5-plus' }, { id: 'qwen3-max' }] }));
    } else if (req.url === '/v2/models' && auth === 'Bearer sk-mock-qwen-plan-999') {
      res.writeHead(200, { 'content-type': 'application/json' });
      res.end(JSON.stringify({ models: [{ id: 'qwen3.5-plus' }, { id: 'glm-5' }] }));
    } else {
      res.writeHead(401, { 'content-type': 'application/json' });
      res.end(JSON.stringify({ error: { message: 'invalid api key' } }));
    }
  });
  await new Promise((resolve) => mockModelsServer.listen(0, '127.0.0.1', resolve));
  const mockPort = mockModelsServer.address().port;
  try {
    const fetched = await app2.ask({
      account_models: {
        service: 'qwen_token_plan',
        base_url: `http://127.0.0.1:${mockPort}/v1`,
        key: 'sk-mock-qwen-plan-999',
      },
    });
    is('fetch models from custom Qwen Token Plan endpoint', fetched.account_models, ['qwen3-coder-plus', 'qwen3.5-plus', 'qwen3-max']);
    const badFetch = await app2.ask({
      account_models: {
        service: 'qwen_token_plan',
        base_url: `http://127.0.0.1:${mockPort}/v1`,
        key: 'wrong-key',
      },
    });
    is('fetch models rejects wrong key without leaking it', [!!badFetch.refused, JSON.stringify(badFetch).includes('wrong-key')], [true, false]);

    const customQwen = (await app2.ask({
      account_key: {
        service: 'qwen_token_plan',
        name: 'Qwen Custom Endpoint',
        key: 'sk-mock-qwen-plan-999',
        base_url: `http://127.0.0.1:${mockPort}/v1`,
        model: 'qwen3.5-plus',
        models: ['qwen3-coder-plus', 'qwen3.5-plus'],
      },
    })).account;
    is('custom Qwen Token Plan stores url and selected models', [customQwen.base_url, customQwen.model, customQwen.models], [`http://127.0.0.1:${mockPort}/v1`, 'qwen3.5-plus', ['qwen3-coder-plus', 'qwen3.5-plus']]);

    const customCheck = (await app2.ask({ check_account: { id: customQwen.id } })).account;
    is('check verifies custom Qwen Token Plan endpoint live', [customCheck.status, customCheck.note.includes('3 models available')], ['connected', true]);

    const fetchedFromVault = await app2.ask({
      account_models: {
        service: 'qwen_token_plan',
        base_url: `http://127.0.0.1:${mockPort}/v2`,
        key: '',
        account_id: customQwen.id,
      },
    });
    is('fetch models reuses stored vault key for existing account', fetchedFromVault.account_models, ['qwen3.5-plus', 'glm-5']);

    const editedQwen = (await app2.ask({
      update_account_key: {
        id: customQwen.id,
        key: '',
        base_url: `http://127.0.0.1:${mockPort}/v2`,
        model: 'glm-5',
        models: ['qwen3.5-plus', 'glm-5'],
      },
    })).account;
    is('update key account updates endpoint/models and bumps generation', [editedQwen.generation > customQwen.generation, editedQwen.base_url, editedQwen.model, editedQwen.models], [true, `http://127.0.0.1:${mockPort}/v2`, 'glm-5', ['qwen3.5-plus', 'glm-5']]);

    const { brain: customBrain } = await app2.ask({ brain: { id: 'qwen_token_plan', options: {}, account: editedQwen.id } });
    const modelSetting = customBrain.settings.find((s) => s.category === 'model');
    is('brain probe exposes configured Qwen Token Plan models for that account', [customBrain.problem, modelSetting?.value, modelSetting?.choices.map((c) => c.value)], ['', 'glm-5', ['qwen3.5-plus', 'glm-5']]);
    await app2.ask({ delete_account: { id: customQwen.id } });
  } finally {
    await new Promise((resolve) => mockModelsServer.close(resolve));
  }
  writeFileSync(`${root}/delay-codex-status`, '');
  const peer = await App.open();
  const renamed = (await app2.ask({ rename_account: { id: claude1.id, name: '  Privé 👀 ' } })).account;
  is('an account gets another name and nothing else changes', renamed, { ...claudeCheck, name: 'Privé 👀' });
  is('the other screens hear the new name', (await peer.until('the new name', () => peer.event('account', (a) => a.id === claude1.id && a.name === 'Privé 👀'))).status, 'connected');
  is('an account keeps a name that is too long, empty or not there', [
    !!(await app2.ask({ rename_account: { id: claude1.id, name: '   ' } })).refused,
    !!(await app2.ask({ rename_account: { id: claude1.id, name: 'x'.repeat(61) } })).refused,
    !!(await app2.ask({ rename_account: { id: 'nothing', name: 'Iets' } })).refused,
    (await app2.ask('accounts')).accounts.find((a) => a.id === claude1.id).name,
  ], [true, true, true, 'Privé 👀']);
  const waiting = (await app2.ask({ start_account_login: { service: 'claude', name: 'Wacht' } })).account;
  is('a login that is still busy keeps its name', !!(await app2.ask({ rename_account: { id: waiting.id, name: 'Anders' } })).refused, true);
  await app2.ask({ cancel_account: { id: waiting.id } });
  const checkDuringDelete = app2.ask({ check_account: { id: codex1.id } });
  for (let i = 0; i < 100 && !existsSync(`${root}/codex-status-started`); i++) await wait(10);
  is('account check reached its slow provider', existsSync(`${root}/codex-status-started`), true);
  await peer.ask({ delete_account: { id: codex1.id } });
  await checkDuringDelete;
  is('account check cannot restore a deleted login', (await app2.ask('accounts')).accounts.some((a) => a.id === codex1.id), false);
  peer.ws.close();

  const beforeSpawnFailure = (await app2.ask('accounts')).accounts.length;
  renameSync(`${root}/fakebin/opencode`, `${root}/fakebin/opencode-away`);
  let spawnFailure;
  try {
    spawnFailure = await app2.ask({ start_account_login: { service: 'opencode', name: 'Spawn failure' } });
  } finally {
    renameSync(`${root}/fakebin/opencode-away`, `${root}/fakebin/opencode`);
  }
  is('failed login start leaves no pending account or private workspace', [!!spawnFailure.refused, (await app2.ask('accounts')).accounts.length, readdirSync(`${root}/data/accounts`).length], [true, beforeSpawnFailure, 0]);

  // Two agents on the same account get only its login, not each other's settings.
  const c1 = await make('Claude A', 'claude', { account: claude1.id });
  const c2 = await make('Claude B', 'claude', { account: claude1.id });
  m = await app2.talk(c1.chat, 'hi');
  is('agent with account answers', m.state, 'done');
  const dir1 = JSON.parse(text(await app2.talk(c1.chat, 'run echo "$CLAUDE_CONFIG_DIR"'))).stdout.trim();
  const dir2 = JSON.parse(text(await app2.talk(c2.chat, 'run echo "$CLAUDE_CONFIG_DIR"'))).stdout.trim();
  is('two agents get separate config dirs', [dir1.length > 5, dir2.length > 5, dir1 === dir2], [true, true, false]);
  m = await app2.talk(c1.chat, 'run test -f "$CLAUDE_CONFIG_DIR/.credentials.json" && echo yes || echo no');
  is('login file reaches agent', JSON.parse(text(m)).stdout.trim(), 'yes');
  m = await app2.talk(c1.chat, 'run cat "$CLAUDE_CONFIG_DIR/.credentials.json"');
  is('login token in a message is redacted', [text(m).includes('from-login-one'), text(m).includes('***')], [false, true]);
  m = await app2.talk(c1.chat, 'run echo private-setting > "$CLAUDE_CONFIG_DIR/settings.json"');
  is('own setting written', m.state, 'done');
  m = await app2.talk(c2.chat, 'run test -e "$CLAUDE_CONFIG_DIR/settings.json" && echo seen || echo hidden');
  is('settings are not shared', JSON.parse(text(m)).stdout.trim(), 'hidden');
  // A refreshed login by A is captured and B gets the new login on its next turn.
  m = await app2.talk(c1.chat, 'run printf \'{"token":"%s"}\' "$(printf refreshed)-A" > "$CLAUDE_CONFIG_DIR/.credentials.json"');
  is('program refreshed login', m.state, 'done');
  const gen = await waitAccount(claude1.id, (x) => x.generation >= 2);
  is('refreshed login is kept encrypted', [gen.generation >= 2, rawData().includes('refreshed-A')], [true, false]);
  m = await app2.talk(c2.chat, 'run grep -q "refreshed-""A" "$CLAUDE_CONFIG_DIR/.credentials.json" && echo fresh || echo old');
  is('other agent gets refreshed login', JSON.parse(text(m)).stdout.trim(), 'fresh');

  // Local login on the computer, only when chosen in full mode.
  const local = await make('Local login', 'claude', { local_login: true });
  m = await app2.talk(local.chat, 'run cat "$HOME/.claude/.credentials.json"');
  is('full mode local login chosen works', JSON.parse(text(m)).stdout.includes('local-token'), true);
  const noLocal = await make('No local login', 'claude');
  m = await app2.talk(noLocal.chat, 'run test -e "$CLAUDE_CONFIG_DIR/.credentials.json" && echo seen || echo hidden');
  is('local login hidden when not chosen', JSON.parse(text(m)).stdout.trim(), 'hidden');

  // Vault: encrypted, never returned by the app, only for chosen agents, redacted.
  const secretValue = 'very-secret-value-987';
  const secret2 = 'second-secret-value-654';
  is('save secret', await app2.ask({ save_secret: { id: '', name: 'BOB_SECRET', value: secretValue, agents: [bob.id] } }), 'done');
  const sec = (await app2.ask('secrets')).secrets.find((x) => x.name === 'BOB_SECRET');
  is('secret metadata only', [sec.name, sec.agents, JSON.stringify(sec).includes(secretValue)], ['BOB_SECRET', [bob.id], false]);
  is('secret not in api or db', [JSON.stringify(await app2.ask('secrets')).includes(secretValue), rawData().includes(secretValue)], [false, false]);
  m = await app2.talk(bob.chat, 'run echo "${BOB_SECRET:-missing}"');
  is('secret reaches allowed agent and is redacted', [text(m).includes('***'), text(m).includes(secretValue)], [true, false]);
  m = await app2.talk(bob.chat, 'run test -n "$BOB_SECRET" && echo present || echo missing');
  is('secret is in agent env', JSON.parse(text(m)).stdout.trim(), 'present');
  const secretOther = await make('Other', 'plain');
  m = await app2.talk(secretOther.chat, 'run echo "[${BOB_SECRET:-}]"');
  is('secret stays away from other agents', JSON.parse(text(m)).stdout.trim(), '[]');
  m = await app2.talk(bob.chat, 'run echo "$BOB_SECRET" >&2; exit 1');
  is('secret in error output is redacted', [text(m).includes(secretValue), text(m).includes('***')], [false, true]);
  is('change secret value', await app2.ask({ save_secret: { id: sec.id, name: 'BOB_SECRET', value: secret2, agents: [bob.id] } }), 'done');
  m = await app2.talk(bob.chat, 'run test "$BOB_SECRET" = "second-secret-value-""654" && echo new || echo old');
  is('new secret value active', JSON.parse(text(m)).stdout.trim(), 'new');
  is('new secret not in api or db', [JSON.stringify(await app2.ask('secrets')).includes(secret2), rawData().includes(secret2)], [false, false]);
  is('secret removed from agent', await app2.ask({ save_secret: { id: sec.id, name: 'BOB_SECRET', value: null, agents: [] } }), 'done');
  m = await app2.talk(bob.chat, 'run echo "[${BOB_SECRET:-}]"');
  is('secret no longer in env', JSON.parse(text(m)).stdout.trim(), '[]');
  is('delete secret', await app2.ask({ delete_secret: { id: sec.id } }), 'done');
  is('secret gone', (await app2.ask('secrets')).secrets.length, 0);

  // 2b 2: key values are redacted, and adding/deleting a key refreshes that list.
  const keyAgent = await make('Key agent', 'plain', {});
  const redactKey = 'redact-key-987654';
  const keyAcc = (await app2.ask({ account_key: { service: 'qwen_token_plan', name: 'Redact key', key: redactKey } })).account;
  await app2.ask({ save_agent: { ...keyAgent, account: keyAcc.id } });
  m = await app2.talk(keyAgent.chat, 'run echo "$QWEN_TOKEN_PLAN_API_KEY"');
  is('key value is redacted in messages', [text(m).includes('***'), text(m).includes(redactKey)], [true, false]);
  const delAgent = await make('Key delete', 'plain');
  const delKey = 'delete-key-987654';
  const delAcc = (await app2.ask({ account_key: { service: 'qwen_token_plan', name: 'Delete key', key: delKey } })).account;
  await app2.ask({ save_agent: { ...delAgent, account: delAcc.id } });
  is('delete key account', await app2.ask({ delete_account: { id: delAcc.id } }), 'done');
  m = await app2.talk(delAgent.chat, 'run echo "delete-key-""987654"');
  is('deleted key is no longer in redactions', JSON.parse(text(m)).stdout.trim(), delKey);

  // 2b 3: ordinary text that looks like a scope or email is not redacted.
  m = await app2.talk(c1.chat, 'run echo "chatgpt tester@example.test"');
  is('only real tokens are hidden', JSON.parse(text(m)).stdout.trim(), 'chatgpt tester@example.test');

  // 2b 4: a slower agent finishes its answer and never overwrites a newer login.
  const d1 = await make('Refresh A', 'claude', { account: claude1.id });
  const d2 = await make('Refresh B', 'claude', { account: claude1.id });
  const slowD2 = app2.talk(d2.chat, 'slow');
  await wait(250);
  m = await app2.talk(d1.chat, 'run printf \'{"token":"%s"}\' "$(printf fresh)-D" > "$CLAUDE_CONFIG_DIR/.credentials.json"');
  is('one agent refreshed while another answered', m.state, 'done');
  const slowAnswer = await slowD2;
  is('other agent finishes its answer', slowAnswer.state, 'done');
  const genD = await waitAccount(claude1.id, (x) => x.generation >= 3);
  is('fresh generation kept', [genD.generation >= 3, rawData().includes('fresh-D')], [true, false]);
  m = await app2.talk(d2.chat, 'run grep -q "fresh-""D" "$CLAUDE_CONFIG_DIR/.credentials.json" && echo fresh || echo old');
  is('slower agent gets the fresh login next time', JSON.parse(text(m)).stdout.trim(), 'fresh');

  // 2b 5 and 6: full-mode Antigravity stays in the agent folder, and switching cleans it.
  const antiFull = await login('antigravity', 'Antigravity full', 'seven');
  const af = await make('Anti full', 'antigravity', { account: antiFull.id });
  await app2.talk(af.chat, 'hi');
  const aiDir = `${root}/data/agents/${af.id}/ai/antigravity`;
  is('full Antigravity writes only in agent folder', [existsSync(`${aiDir}/.gemini/antigravity-cli/auth.json`), readFileSync(`${root}/userhome/.gemini/antigravity-cli/auth.json`, 'utf8').includes('local-antigravity')], [true, true]);
  const switched = await app2.ask({ save_agent: { ...af, account: null, local_login: false } });
  is('switch Antigravity account updates agent', switched.agent.account, null);
  is('old Antigravity login folder is gone', existsSync(aiDir), false);

  // Deleting an agent keeps its large workspace in trash, but must not keep copied logins.
  const deletedWithLogin = await make('Deleted login', 'antigravity', { account: antiFull.id });
  await app2.talk(deletedWithLogin.chat, 'hi');
  const deletedLogin = `${root}/data/agents/${deletedWithLogin.id}/ai/antigravity/.gemini/antigravity-cli/auth.json`;
  is('login exists before deleting its agent', existsSync(deletedLogin), true);
  is('delete agent with an account', await app2.ask({ delete_agent: { id: deletedWithLogin.id } }), 'done');
  const deletedFolder = readdirSync(`${root}/data/trash`).find((n) => n.startsWith(`${deletedWithLogin.id}-`));
  is('deleted agent trash has no copied AI login', deletedFolder ? existsSync(`${root}/data/trash/${deletedFolder}/ai`) : false, false);

  // 2b 10: Qwen gets an address and model, and the service is asked at that address.
  const qwenApiAcc = (await app2.ask({ account_key: { service: 'qwen', name: 'Qwen API', key: qwenKeyValue, base_url: apiBase, model: 'qwen-test' } })).account;
  is('Qwen key stores address and model', [qwenApiAcc.base_url, qwenApiAcc.model], [apiBase, 'qwen-test']);
  const qa = await make('Qwen API agent', 'qwen', { account: qwenApiAcc.id });
  m = await app2.talk(qa.chat, 'run echo "$OPENAI_BASE_URL|$OPENAI_MODEL|$OPENAI_API_KEY"');
  is('Qwen brain gets address, model and key', JSON.parse(text(m)).stdout.trim(), `${apiBase}|qwen-test|***`);
  const qwenApiCheck = (await app2.ask({ check_account: { id: qwenApiAcc.id } })).account;
  is('Qwen check asks the configured service', [qwenApiCheck.status, qwenApiCheck.note.includes('answered the model list'), fakeApiHits.some((h) => h.url === '/v1/models' && h.auth === `Bearer ${qwenKeyValue}`)], ['connected', true, true]);
  const ocAcc = (await app2.ask({ account_key: { service: 'opencode', name: 'Anthropic', key: 'opencode-key-123456', provider: 'anthropic' } })).account;
  is('OpenCode key remembers provider', ocAcc.provider, 'anthropic');
  const oa = await make('OpenCode Anthropic', 'opencode', { account: ocAcc.id });
  m = await app2.talk(oa.chat, 'run echo "[$ANTHROPIC_API_KEY]"');
  is('OpenCode key uses chosen provider variable', JSON.parse(text(m)).stdout.trim(), '[***]');

  // Deleting an account unlinks it from agents.
  const tempAcc = await login('antigravity', 'Weg', 'six');
  const tempAgent = await make('Temp', 'claude', {});
  is('account service must fit brain', await app2.ask({ save_agent: { ...tempAgent, account: tempAcc.id } }), { refused: { other: 'this AI account does not fit this brain' } });
  const cTemp = await make('Claude Temp', 'claude', { account: claude2.id });
  is('delete account', await app2.ask({ delete_account: { id: claude2.id } }), 'done');
  is('account gone', (await app2.ask('accounts')).accounts.some((a) => a.id === claude2.id), false);
  const afterAcc = (await app2.ask('start')).start.agents.find((a) => a.id === cTemp.id);
  is('agent unlinked from deleted account', afterAcc.account, null);

  // Skills: owner management, agent access, proposals and previews.
  const use2 = async (name, args, chat = bob.chat) => text(await app2.talk(chat, `tool ${name} ${JSON.stringify(args)}`));
  start = (await app2.ask('start')).start;
  is('start has no skills yet', [start.skills.length, start.skill_proposals.length], [0, 0]);
  const sk = (await app2.ask({ save_skill: { id: '', name: 'bob-only', description: 'Only for Bob', body: 'SECRETSKILLBODY step one', on: true, all_agents: false, agents: [bob.id] } })).skill;
  is('skill is saved and announced', [sk.id.length > 0, app2.event('skill', (s) => s?.id === sk.id)?.name], [true, 'bob-only']);
  is('skill text is not in the start list', (await app2.ask('start')).start.skills.every((s) => !('body' in s)), true);
  is('skill list for owner', (await app2.ask('skills')).skills.map((s) => s.name), ['bob-only']);
  is('only allowed agent sees the skill in tools', [await use2('skills', {}, bob.chat), await use2('skills', {}, kim.chat)], ['right (15): - bob-only: Only for Bob', 'right (15): None yet.']);
  is('allowed agent reads full text', (await use2('read_skill', { name: 'bob-only' }, bob.chat)).includes('SECRETSKILLBODY'), true);
  is('other agent cannot read it', (await use2('read_skill', { name: 'bob-only' }, kim.chat)).startsWith('wrong'), true);
  c = JSON.parse(text(await app2.talk(bob.chat, 'context')));
  is('agent prompt has name and description only', [c.system.includes('bob-only: Only for Bob'), c.system.includes('SECRETSKILLBODY')], [true, false]);
  const skOff = (await app2.ask({ save_skill: { ...sk, on: false } })).skill;
  is('turned off skill is not readable or listed', [skOff.on, (await use2('read_skill', { name: 'bob-only' }, bob.chat)).startsWith('wrong'), (await use2('skills', {}, bob.chat))], [false, true, 'right (15): None yet.']);
  await app2.ask({ save_skill: { ...sk, on: true, all_agents: true, agents: [] } });
  is('all agents see a shared skill', [(await use2('skills', {}, kim.chat)).includes('bob-only'), (await use2('read_skill', { name: 'bob-only' }, kim.chat)).includes('SECRETSKILLBODY')], [true, true]);
  is('duplicate skill name refused', !!(await app2.ask({ save_skill: { ...sk, id: '', name: 'bob-only', body: 'x' } })).refused, true);
  is('delete skill', await app2.ask({ delete_skill: { id: sk.id } }), 'done');
  is('skill gone', (await app2.ask('skills')).skills.length, 0);
  is('agent proposes a new skill, not saved yet', (await use2('propose_skill', { name: 'suggested-one', description: 'A proposal', body: 'PROPOSED BODY', why: 'because' }, bob.chat)).includes('owner'), true);
  let proposals = (await app2.ask('start')).start.skill_proposals;
  is('proposal waits for owner', [proposals.length, proposals[0].name, (await app2.ask('skills')).skills.length], [1, 'suggested-one', 0]);
  is('proposal does not reach tools yet', (await use2('skills', {}, bob.chat)), 'right (15): None yet.');
  is('owner accepts proposal', await app2.ask({ keep_proposal: { id: proposals[0].id, accept: true } }), 'done');
  is('kept proposal becomes a skill', (await app2.ask('skills')).skills.some((s) => s.name === 'suggested-one' && s.on && s.all_agents), true);
  is('agent improves it through another proposal', (await use2('propose_skill', { name: 'suggested-one', description: 'Improved', body: 'IMPROVED BODY', why: 'better' }, bob.chat)).includes('update'), true);
  proposals = (await app2.ask('start')).start.skill_proposals;
  is('improvement targets the existing skill', proposals[0].target, (await app2.ask('skills')).skills.find((s) => s.name === 'suggested-one').id);
  await app2.ask({ keep_proposal: { id: proposals[0].id, accept: true } });
  const improved = (await app2.ask({ skill: { id: proposals[0].target } })).skill;
  is('improvement changes text after owner keeps it', [improved.description, improved.body], ['Improved', 'IMPROVED BODY']);
  is('rejected proposal changes nothing', await (async () => {
    await use2('propose_skill', { name: 'rejected-one', description: 'No', body: 'NO BODY', why: 'no' }, bob.chat);
    const p = (await app2.ask('start')).start.skill_proposals.find((x) => x.name === 'rejected-one');
    await app2.ask({ keep_proposal: { id: p.id, accept: false } });
    return (await app2.ask('skills')).skills.some((s) => s.name === 'rejected-one');
  })(), false);
  const md = Buffer.from('---\nname: imported-md\ndescription: From a file\n---\n# Imported\n\nSHOWN FIRST');
  let imp = await fetch(`${base}/skills/import?kind=md`, { method: 'POST', headers: { cookie }, body: md });
  const impPrev = await imp.json();
  is('SKILL.md import gives a preview and saves nothing', [imp.status, impPrev.name, impPrev.body.includes('SHOWN FIRST'), (await app2.ask('skills')).skills.some((s) => s.name === 'imported-md')], [200, 'imported-md', true, false]);
  is('imported preview needs a signed in device', (await fetch(`${base}/skills/import?kind=md`, { method: 'POST', body: md })).status, 401);
  is('bad import is refused', [(await fetch(`${base}/skills/import?kind=zip`, { method: 'POST', headers: { cookie }, body: Buffer.from('not a zip') })).status > 0, (await fetch(`${base}/skills/import?kind=md`, { method: 'POST', headers: { cookie }, body: Buffer.from('no front matter') })).status], [true, 400]);

  is('an app can say which chat is visibly open', [await app2.ask({ viewing: { chat: bob.chat } }), await app2.ask({ viewing: { chat: null } })], ['done', 'done']);
  // Phone push: state, validation, sealed subscription, settings and logout.
  let ps = (await app2.ask('push_state')).push_state;
  is('push starts off with a public key and a configured contact', [ps.subscribed, ps.enabled, ps.notify_text, ps.public_key.length > 40, ps.problem], [false, false, false, true, '']);
  is('test push without a subscription says so', (await app2.ask('test_push')).push_result, { ok: false, problem: 'this device has no push subscription' });
  const ec = createECDH('prime256v1'); ec.generateKeys();
  const p256 = ec.getPublicKey().toString('base64url');
  const authSecret = randomBytes(16).toString('base64url');
  is('push refuses http, local and private endpoints', await Promise.all([
    app2.ask({ push_subscribe: { endpoint: 'http://push.example.com/x', p256dh: p256, auth: authSecret, lang: 'nl' } }),
    app2.ask({ push_subscribe: { endpoint: 'https://127.0.0.1/x', p256dh: p256, auth: authSecret, lang: 'nl' } }),
    app2.ask({ push_subscribe: { endpoint: 'https://localhost/x', p256dh: p256, auth: authSecret, lang: 'nl' } }),
    app2.ask({ push_subscribe: { endpoint: 'https://push.example.com/x', p256dh: 'AAAA', auth: authSecret, lang: 'nl' } }),
  ]).then((r) => r.every((x) => x.refused)), true);
  ps = (await app2.ask({ push_subscribe: { endpoint: 'https://push.example.com/sub/one', p256dh: p256, auth: authSecret, lang: 'nl' } })).push_state;
  is('valid push subscription is stored for this device', [ps.subscribed, ps.enabled, ps.muted], [true, true, []]);
  is('push endpoint stays encrypted in the database', rawData().includes('push.example.com'), false);
  is('notify text can be switched on and off', [(await app2.ask({ set_notify_text: { on: true } })).push_state.notify_text, (await app2.ask({ set_notify_text: { on: false } })).push_state.notify_text], [true, false]);
  is('device push can be switched off and on', [(await app2.ask({ set_push_enabled: { on: false } })).push_state.enabled, (await app2.ask({ set_push_enabled: { on: true } })).push_state.enabled], [false, true]);
  is('a chat can be muted per device', (await app2.ask({ mute_chat: { chat: bob.chat, muted: true } })).push_state.muted.includes(bob.chat), true);
  is('a chat can be unmuted', (await app2.ask({ mute_chat: { chat: bob.chat, muted: false } })).push_state.muted.includes(bob.chat), false);
  is('an answer is not held up by a push endpoint', await (async () => {
    const t = Date.now();
    const m = await app2.talk(bob.chat, 'ping push');
    return Date.now() - t < 2000 && m.state === 'done';
  })(), true);
  const pushDev = await App.open((await post('/api/login', { name: 'Sam', password: 'long enough too', device: 'PushPhone' }, { cookie: '' })).headers.get('set-cookie').split(';')[0]);
  const phoneCookie = (await post('/api/login', { name: 'Sam', password: 'long enough too', device: 'PushPhone2' }, { cookie: '' })).headers.get('set-cookie').split(';')[0];
  const pushDev2 = await App.open(phoneCookie);
  is('second device has its own subscription', [(await pushDev.ask('push_state')).push_state.subscribed, (await pushDev.ask({ push_subscribe: { endpoint: 'https://push.example.com/sub/two', p256dh: p256, auth: authSecret, lang: 'en' } })).push_state.subscribed, (await pushDev2.ask('push_state')).push_state.subscribed], [false, true, false]);
  await post('/api/logout', {}, { cookie: phoneCookie });
  pushDev.ws.close(); pushDev2.ws.close();
  const phoneCookie2 = (await post('/api/login', { name: 'Sam', password: 'long enough too', device: 'PushPhone2' }, { cookie: '' })).headers.get('set-cookie').split(';')[0];
  const pushDev3 = await App.open(phoneCookie2);
  is('logout removes the push subscription', (await pushDev3.ask('push_state')).push_state.subscribed, false);
  pushDev3.ws.close();
  await app2.ask('push_unsubscribe');

  // Two conversations must not exchange messages when they run at the same time.
  const concurrentFrom = app2.events.length;
  await Promise.all([app2.send(bob.chat, 'parallel Bob'), app2.send(kim.chat, 'parallel Kim')]);
  const parallelAnswers = await Promise.all([bob, kim].map((a) => app2.answer(a.chat, concurrentFrom)));
  is('concurrent replies reach their own conversation', parallelAnswers.map((m) => [m.author.agent, text(m).split(' ').at(-1)]), [[bob.id, 'Bob'], [kim.id, 'Kim']]);

  // AG-UI protocol bridge: POST RunAgentInput, stream SSE events, capability discovery and interrupt resume.
  const aguiPost = async (body) => {
    const r = await fetch(`${base}/ag-ui`, { method: 'POST', headers: { 'content-type': 'application/json', accept: 'text/event-stream', cookie }, body: JSON.stringify(body) });
    const raw = await r.text();
    const events = raw.split('\n\n').map((block) => block.split('\n').filter((l) => l.startsWith('data: ')).map((l) => l.slice(6)).join('\n')).filter(Boolean).map((line) => JSON.parse(line));
    return { status: r.status, type: r.headers.get('content-type') || '', events };
  };
  {
    const aguiAgent = (await app2.ask({ save_agent: { name: 'Agui', brain: 'plain', trust: 'ask' } })).agent;
    const basic = await aguiPost({
      threadId: 'agui-basic-1', runId: 'agui-run-1', protocolVersion: '1.0',
      messages: [{ id: 'u1', role: 'user', content: 'Hello from AG-UI' }],
      forwardedProps: { agentId: aguiAgent.id },
    });
    const out = basic.events.filter((e) => e.type === 'TEXT_MESSAGE_CONTENT').map((e) => e.delta).join('');
    is('AG-UI streams text over SSE', [basic.status, basic.type.startsWith('text/event-stream'), basic.events[0]?.type, basic.events.at(-1)?.type, basic.events.at(-1)?.outcome?.type, out], [200, true, 'RUN_STARTED', 'RUN_FINISHED', 'success', 'You said: Hello from AG-UI']);
    is('AG-UI streams reasoning and announces its version', [basic.events.some((e) => e.type === 'REASONING_MESSAGE_CONTENT'), basic.events[0]?.protocolVersion], [true, '1.0']);
    const caps = await fetch(`${base}/ag-ui/capabilities`, { headers: { cookie } }).then((r) => r.json());
    is('AG-UI capabilities describe Smidvi', [caps.identity?.type, caps.transport?.streaming, caps.humanInTheLoop?.interrupts, caps.reasoning?.streaming], ['smidvi', true, true, true]);
    const withQuestion = await aguiPost({
      threadId: 'agui-question-1', runId: 'agui-run-q1', protocolVersion: '1.0',
      messages: [{ id: 'u2', role: 'user', content: 'permission' }],
      forwardedProps: { agentId: aguiAgent.id },
    });
    const interrupt = withQuestion.events.at(-1)?.outcome?.interrupts?.[0];
    is('AG-UI pauses with an interrupt', [withQuestion.events.at(-1)?.type, withQuestion.events.at(-1)?.outcome?.type, !!interrupt?.id, interrupt?.reason], ['RUN_FINISHED', 'interrupt', true, 'approval']);
    const resumed = await aguiPost({
      threadId: 'agui-question-1', runId: 'agui-run-q2', protocolVersion: '1.0',
      messages: [{ id: 'u2', role: 'user', content: 'permission' }],
      resume: [{ interruptId: interrupt.id, status: 'resolved', payload: { choice: 'yes' } }],
    });
    const resumedText = resumed.events.filter((e) => e.type === 'TEXT_MESSAGE_CONTENT').map((e) => e.delta).join('');
    is('AG-UI resume continues the same agent turn', [resumed.status, resumed.events.at(-1)?.type, resumed.events.at(-1)?.outcome?.type, resumedText.includes('chosen: yes')], [200, 'RUN_FINISHED', 'success', true]);
  }

  // Deleting
  is('delete', await app2.ask({ delete_agent: { id: bob.id } }), 'done');
  start = (await app2.ask('start')).start;
  is('gone everywhere', [start.agents.some((a) => a.id === bob.id), start.chats.some((c) => c.members.includes(bob.id)), start.routines.length], [false, false, 0]);
  is('socket key is gone with the brain', (await app2.ask({ stop: { chat: 'none' } })), 'done');
  const t2 = Date.now();
  await app2.send(kim.chat, 'slow');
  await wait(300);
  await down('SIGTERM');
  is('stops quickly', Date.now() - t2 < 3000);
  is('no brain is left', (await import('node:child_process')).execSync(`pgrep -fc "${here}brain[.]mjs" || true`).toString().trim(), '0');

  // 2b 8: a login cut off by a restart is failed, its folder is cleaned, and it can be retried.
  // The new worker resumes an old session. Its provider error must be redacted before logging.
  await up();
  const appR = await App.open();
  const resumeAgent = (await appR.ask({ save_agent: { name: 'Resume secret', brain: 'qwen_token_plan_probe_secret', account: qwenKey.id, trust: 'ask' } })).agent;
  const resumeChat = await appR.until('resume chat', () => appR.event('chat', (c) => c.members[0] === resumeAgent.id && c.kind === 'direct'));
  // Waiting for an agent, and asking another one instead.
  {
    const own = [];
    for (const name of ['Queue one', 'Queue two', 'Queue three', 'Queue four']) {
      const a = (await appR.ask({ save_agent: { name, brain: 'plain' } })).agent;
      const c = await appR.until('the chat of a queue agent', () => appR.event('chat', (x) => x.kind === 'direct' && x.members[0] === a.id));
      own.push({ id: a.id, name, chat: c.id });
    }
    const [one, two, three, four] = own;
    const start = appR.events.length;
    const now = () => appR.events.slice(start);
    const spoke = (c) => appR.until('an answer that is being written', () => now().find((e) => (e.more ?? e.part)?.chat === c));
    const waits = async () => (await appR.ask('start')).start.waiting;
    const replies = (c) => new Set(now().map((e) => e.message).filter((m) => m?.chat === c && m.author.agent).map((m) => m.id)).size;
    await appR.send(one.chat, 'slow');
    await spoke(one.chat);
    is('a first message does not wait', await waits(), []);
    await appR.send(one.chat, 'queued A');
    await appR.send(one.chat, 'queued B');
    await appR.until('the waiting state', () => now().find((e) => e.waiting?.chat === one.chat && e.waiting.on));
    is('a next message waits', await waits(), [[one.chat, one.id]]);
    is('not to itself', !!(await appR.ask({ reassign: { chat: one.chat, from: one.id, to: one.id } })).refused, true);
    is('only an agent that waits', !!(await appR.ask({ reassign: { chat: two.chat, from: two.id, to: one.id } })).refused, true);
    const given = (await appR.ask({ reassign: { chat: one.chat, from: one.id, to: two.id } })).chat;
    is('the other agent gets it in its own chat', given?.id, two.chat);
    await appR.until('the handed over answer', () => now().map((e) => e.message).find((m) => m?.chat === two.chat && m.author.agent && m.state === 'done' && text(m).includes('queued B')));
    const moved = now().map((e) => e.message).filter((m) => m?.chat === two.chat && m.author === 'owner').map(text);
    is('every waiting message goes along, once', moved, ['queued A', 'queued B']);
    is('nobody waits any more', await waits(), []);
    is('the running answer goes on', now().some((e) => e.message?.chat === one.chat && e.message.author.agent && e.message.state !== 'working'), false);
    is('a second time is refused', !!(await appR.ask({ reassign: { chat: one.chat, from: one.id, to: two.id } })).refused, true);
    await appR.ask({ stop: { chat: one.chat } });
    await appR.until('the first answer to stop', () => now().find((e) => e.message?.chat === one.chat && e.message.author.agent && e.message.state === 'stopped'));
    await wait(300);
    is('the first agent does not answer it too', replies(one.chat), 1);
    is('its next answer is about the next message only', text(await appR.talk(one.chat, 'plain next')), 'You said: plain next');

    // In a room it stays in the room.
    const team = (await appR.ask({ save_chat: { kind: 'room', title: 'Queue team', members: [one.id, two.id] } })).chat;
    await appR.send(team.id, `@Queue one slow`);
    await spoke(team.id);
    await appR.send(team.id, `@Queue one queued in the room`);
    await appR.until('waiting in the room', () => now().find((e) => e.waiting?.chat === team.id && e.waiting.on));
    is('a handover in a room stays there', (await appR.ask({ reassign: { chat: team.id, from: one.id, to: two.id } })).chat?.id, team.id);
    const roomAnswer = await appR.until('an answer in the room', () => now().map((e) => e.message).find((m) => m?.chat === team.id && m.author.agent === two.id && m.state === 'done'));
    is('the chosen member answers', text(roomAnswer).includes('queued in the room'), true);
    await appR.ask({ stop: { chat: team.id } });
    await appR.until('the room to be quiet', async () => !(await appR.ask('start')).start.working.length);

    // With every place taken, a first message waits too.
    for (const a of [one, two, three]) await appR.send(a.chat, 'slow');
    await appR.until('three busy agents', async () => (await appR.ask('start')).start.working.length === 3);
    const from = appR.events.length;
    await appR.until('three answers', () => [one, two, three].every((a) => appR.events.slice(from).some((e) => (e.more ?? e.part)?.chat === a.chat)));
    await appR.send(four.chat, 'no place yet');
    await appR.until('waiting for a place', async () => (await waits()).some(([c]) => c === four.chat));
    is('handed over from the queue', (await appR.ask({ reassign: { chat: four.chat, from: four.id, to: three.id } })).chat?.id, three.chat);
    const ended = await appR.until('the queued turn to end', () => now().map((e) => e.message).find((m) => m?.chat === four.chat && m.author.agent && m.state === 'stopped'));
    is('it says who took over', notice(ended), '#reassigned Queue three');
    is('the new agent now has it waiting', (await waits()).map(([c]) => c), [three.chat]);
    await appR.ask({ stop: { chat: three.chat } });
    for (const a of [one, two]) await appR.ask({ stop: { chat: a.chat } });
    await appR.until('all to be quiet', async () => { const s = (await appR.ask('start')).start; return !s.working.length && !s.waiting.length; });
    for (const a of own) await appR.ask({ delete_agent: { id: a.id } });
  }
  await appR.talk(resumeChat.id, 'first');
  const pendingLogin = (await appR.ask({ start_account_login: { service: 'claude', name: 'Restart' } })).account;
  is('login is pending before restart', pendingLogin.status, 'pending');
  is('login workspace exists before restart', existsSync(`${root}/data/accounts/${pendingLogin.id}`), true);
  const cardAgent = (await appR.ask({ save_agent: { name: 'Card agent', brain: 'plain', trust: 'ask' } })).agent;
  const cardChat = await appR.until('card chat', () => appR.event('chat', (c) => c.members[0] === cardAgent.id && c.kind === 'direct'));
  const cardFrom = appR.events.length;
  await appR.send(cardChat.id, 'tool ask {"question":"Survive restart","choices":["Yes","No"]}');
  const cardQ = await appR.until('a waiting card', () => appR.events.slice(cardFrom).map((e) => e.question).find((x) => x?.title === 'Survive restart'));
  await down('SIGKILL');
  await up();
  const appR2 = await App.open();
  await appR2.talk(resumeChat.id, 'second');
  is('resume error does not reveal the connected key in server log', [log.includes(testProbeSecret), log.includes('provider reflected credential ***')], [false, true]);
  const recovered = (await appR2.ask('accounts')).accounts.find((a) => a.id === pendingLogin.id);
  is('restart marks running login as failed', [recovered?.status, recovered?.problem.includes('restart'), existsSync(`${root}/data/accounts/${pendingLogin.id}`)], ['problem', true, false]);
  const retried = (await appR2.ask({ retry_account: { id: pendingLogin.id } })).account;
  is('retry starts a new pending login', [retried?.status, retried?.id !== pendingLogin.id], ['pending', true]);
  is('cancel pending login', await appR2.ask({ cancel_account: { id: retried.id } }), 'done');
  is('cancelled login is gone', (await appR2.ask('accounts')).accounts.some((a) => a.id === retried.id), false);
  const afterRestartStart = (await appR2.ask('start')).start;
  is('choice card survives a restart', afterRestartStart.questions.some((x) => x.id === cardQ.id && x.title === 'Survive restart'), true);
  const cardEventFrom = appR2.events.length;
  is('answer card after restart', await appR2.ask({ decide: { question: cardQ.id, choice: 'Yes', lang: 'nl' } }), 'done');
  is('card is gone once answered', (await appR2.ask('start')).start.questions.some((x) => x.id === cardQ.id), false);
  const ownerLine = appR2.events.slice(cardEventFrom).map((e) => e.message).find((m) => m?.chat === cardChat.id && m.author === 'owner');
  is('restart answer is a normal line in the chosen language', [!!ownerLine, ownerLine ? text(ownerLine).startsWith('Antwoord op de vraag') : false, ownerLine ? text(ownerLine).includes('Yes') : false], [true, true, true]);
  const cardBack = await appR2.until('the answer reaches the agent', () => appR2.events.slice(cardEventFrom).map((e) => e.message).find((m) => m?.chat === cardChat.id && m.author.agent && m.state === 'done'));
  is('agent receives the card answer after restart', text(cardBack).includes('Survive restart') && text(cardBack).includes('Yes'), true);
} catch (e) {
  wrong.push(e.stack);
} finally {
  server.kill('SIGKILL');
  try { fakeApi.close(); } catch {}
}
for (const w of wrong) console.log(`WRONG ${w}`);
if (wrong.length) console.log(log.slice(-2000).replaceAll(testProbeSecret, '[test-secret]'));
else rmSync(root, { recursive: true });
console.log(`${good} good, ${wrong.length} wrong`);
process.exit(wrong.length ? 1 : 0);
