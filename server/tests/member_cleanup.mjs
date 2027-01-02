// Isolated privacy and language test: copied member AI logins, revocation, agent changes,
// fresh-start default English and notification language. Own empty data and fake AI only.
import { spawn } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, readdirSync, existsSync, chmodSync, rmSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { randomBytes, createECDH } from 'node:crypto';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const program = process.argv[2] || join(here, '../../target/release/smidvi');
const fakeBrain = join(here, '../../test/brain.mjs');
const root = mkdtempSync(`${tmpdir()}/smidvi-member-cleanup-`);
const port = await new Promise((resolve) => {
  const s = createServer();
  s.listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(() => resolve(p)); });
});
const base = `http://127.0.0.1:${port}`;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
let good = 0;
const wrong = [];
const is = (what, a, b = true) => {
  JSON.stringify(a) === JSON.stringify(b) ? good++ : wrong.push(`${what}: ${JSON.stringify(a)?.slice(0, 500)} instead of ${JSON.stringify(b)}`);
};

mkdirSync(`${root}/web`);
mkdirSync(`${root}/userhome`);
mkdirSync(`${root}/fakebin`);
writeFileSync(`${root}/web/index.html`, '<p>Smidvi');
writeFileSync(`${root}/fakebin/claude`, `#!/bin/sh
if [ "$1" = "auth" ] && [ "$2" = "status" ]; then
  if [ -f "$CLAUDE_CONFIG_DIR/.credentials.json" ]; then echo '{"loggedIn":true}'; else echo '{"loggedIn":false}'; fi
  exit 0
fi
echo "Open https://example.invalid/claude and paste the code"
IFS= read -r code
mkdir -p "$CLAUDE_CONFIG_DIR"
printf '{"token":"from-login-%s"}\\n' "$code" > "$CLAUDE_CONFIG_DIR/.credentials.json"
echo "Login done"
`);
chmodSync(`${root}/fakebin/claude`, 0o755);
writeFileSync(`${root}/smidvi.toml`, `listen = "127.0.0.1:${port}"
data = "${root}/data"
web = "${root}/web"
zone = "Europe/Amsterdam"
trusted_proxy = "127.0.0.1"
max_upload_mb = 2
[work]
most = 2
hops = 2
[push]
public_url = "https://smidvi.test"
[[brain]]
id = "fake"
name = "Fake"
command = "${process.execPath}"
args = ["${fakeBrain}"]
env = { FAKE = "", FAKE_AGENT_ROOT = "${root}/data/agents" }
member_safe = true
`);
let log = '';
const server = spawn(program, ['serve', `${root}/smidvi.toml`], {
  env: { HOME: `${root}/userhome`, PATH: `${root}/fakebin:${process.env.PATH}` },
  stdio: ['ignore', 'pipe', 'pipe'],
});
server.stdout.on('data', (d) => { log += d; });
server.stderr.on('data', (d) => { log += d; });

class App {
  constructor(cookie) { this.cookie = cookie; this.events = []; this.pending = new Map(); this.next = 1; }
  static async open(cookie) {
    const a = new App(cookie);
    a.ws = new WebSocket(`ws://127.0.0.1:${port}/ws`, { headers: { cookie } });
    a.ws.addEventListener('message', ({ data }) => {
      const m = JSON.parse(data);
      if (m.event) a.events.push(m.event);
      else {
        const s = m.answer ?? m.refused;
        const f = a.pending.get(s.id);
        if (f) { a.pending.delete(s.id); f(m.answer ? s.answer : { refused: s.why }); }
      }
    });
    await new Promise((res, rej) => { a.ws.addEventListener('open', res); a.ws.addEventListener('error', () => rej(new Error('ws refused'))); });
    return a;
  }
  ask(ask) {
    const id = this.next++;
    return new Promise((res) => { this.pending.set(id, res); this.ws.send(JSON.stringify({ id, ask })); });
  }
  async until(what, f, ms = 15000) {
    const end = Date.now() + ms;
    for (; Date.now() < end; await wait(40)) {
      const x = f();
      if (x) return x;
    }
    throw new Error(`${what} timed out: ${log.slice(-800)}`);
  }
}

const text = (m) => m.parts.map((p) => p.text).filter(Boolean).join('');
const accountCredPath = (agentId, service) => join(root, 'data', 'agents', agentId, 'ai', service);
const memberCredPath = (memberId, agentId, service) => join(root, 'data', 'members', memberId, 'agents', agentId, 'ai', service);
const memberAgentDir = (memberId, agentId) => join(root, 'data', 'members', memberId, 'agents', agentId);
const memberHomeDir = (memberId, agentId) => join(root, 'data', 'members', memberId, 'home', agentId);

try {
  for (let i = 0; i < 100; i++) {
    if (await fetch(`${base}/health`).then((r) => r.ok, () => false)) break;
    await wait(50);
  }
  const code = readFileSync(`${root}/data/setup-code`, 'utf8');
  const setup = await fetch(`${base}/api/setup`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ code, mode: 'full', name: 'Sam', password: 'long enough', device: 'Test' }),
  });
  is('fresh start works', setup.status, 200);
  const ownerCookie = setup.headers.get('set-cookie').split(';')[0];
  const owner = await App.open(ownerCookie);
  const s0 = (await owner.ask('settings')).settings;
  is('fresh settings default to English', s0.preferences.language, 'en');

  const login = async (label) => {
    const started = (await owner.ask({ start_account_login: { service: 'claude', name: label } })).account;
    await owner.until('login prompt', () => owner.events.find((e) => e.account?.id === started.id && /https:/.test(e.account.detail))?.account);
    await owner.ask({ account_code: { id: started.id, code: randomBytes(4).toString('hex') } });
    return await owner.until('account connected', () => owner.events.find((e) => e.account?.id === started.id && e.account.status === 'connected')?.account);
  };

  const acc1 = await login('Owner login 1');
  let agent = (await owner.ask({ save_agent: { name: 'Mia', brain: 'fake', account: acc1.id, trust: 'allow' } })).agent;
  const inv = (await owner.ask({ create_invite: { label: 'Gast', role: 'member', hours: 24, max_uses: 1 } })).invite_made;
  const joinRes = await fetch(`${base}/api/join`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ code: inv.code, name: 'Gast', password: 'guest password long', device: 'Laptop' }),
  });
  const guestCookie = joinRes.headers.get('set-cookie').split(';')[0];
  const member = (await owner.ask('members')).members.find((m) => m.name === 'Gast');
  await owner.ask({ save_member: { id: member.id, name: 'Gast', role: 'member', active: true, allowed_agents: [agent.id] } });
  let guest = await App.open(guestCookie);
  const openChat = async () => {
    const start = (await guest.ask('start')).start;
    return start.chats.find((c) => c.people?.includes(member.id)) ?? start.chats[0];
  };
  const sendAndWait = async (chat, text, files = []) => {
    const from = guest.events.length;
    await guest.ask({ send: { id: randomBytes(6).toString('hex'), chat: chat.id, text, files } });
    return await guest.until('answer', () => guest.events.slice(from).find((e) => e.message?.chat === chat.id && e.message.author?.agent && e.message.state !== 'working')?.message);
  };
  const memberCred = (service = 'claude') => memberCredPath(member.id, agent.id, service);
  const hasMemberCred = (service = 'claude') => existsSync(join(memberCred(service), service === 'claude' ? '.claude/.credentials.json' : 'auth.json'));

  let chat = await openChat();
  await sendAndWait(chat, 'hello');
  is('member turn writes a private login copy', hasMemberCred(), true);

  await owner.ask({ delete_account: { id: acc1.id } });
  is('deleting an account removes the member login copy', hasMemberCred(), false);
  const cleanAfterAccount = await sendAndWait(chat, 'run test -f "$CLAUDE_CONFIG_DIR/.credentials.json" && echo stale || echo clean');
  is('member brain cannot reuse a deleted account login', JSON.parse(text(cleanAfterAccount)).stdout.trim(), 'clean');

  const acc2 = await login('Owner login 2');
  agent = (await owner.ask({ save_agent: { ...agent, account: acc2.id } })).agent;
  await sendAndWait(chat, 'hello again');
  is('member login copy exists before agent change', hasMemberCred(), true);
  agent = (await owner.ask({ save_agent: { ...agent, account: null } })).agent;
  is('changing an agent account removes the member login copy', hasMemberCred(), false);
  const cleanAfterAgent = await sendAndWait(chat, 'run test -f "$CLAUDE_CONFIG_DIR/.credentials.json" && echo stale || echo clean');
  is('member brain cannot reuse an old agent login', JSON.parse(text(cleanAfterAgent)).stdout.trim(), 'clean');

  agent = (await owner.ask({ save_agent: { ...agent, account: acc2.id } })).agent;
  await sendAndWait(chat, 'grant again');
  is('member login copy exists before access revocation', hasMemberCred(), true);
  await owner.ask({ save_member: { id: member.id, name: 'Gast', role: 'member', active: true, allowed_agents: [] } });
  is('revoking an agent grant removes the member login copy and home', [hasMemberCred(), existsSync(memberHomeDir(member.id, agent.id))], [false, false]);
  await owner.ask({ save_member: { id: member.id, name: 'Gast', role: 'member', active: true, allowed_agents: [agent.id] } });
  guest = await App.open(guestCookie);
  chat = await openChat();
  await sendAndWait(chat, 'granted back');
  is('member login copy is rebuilt after re-grant', hasMemberCred(), true);
  await owner.ask({ save_member: { id: member.id, name: 'Gast', role: 'viewer', active: true, allowed_agents: [agent.id] } });
  is('viewer role removes the member login copy', hasMemberCred(), false);
  await owner.ask({ save_member: { id: member.id, name: 'Gast', role: 'member', active: true, allowed_agents: [agent.id] } });
  guest = await App.open(guestCookie);
  chat = await openChat();
  await sendAndWait(chat, 'member again');
  is('member login copy returns for active member', hasMemberCred(), true);
  await owner.ask({ save_member: { id: member.id, name: 'Gast', role: 'member', active: false, allowed_agents: [agent.id] } });
  is('deactivating a member removes the login copy and home', [hasMemberCred(), existsSync(memberHomeDir(member.id, agent.id))], [false, false]);
  await owner.ask({ save_member: { id: member.id, name: 'Gast', role: 'member', active: true, allowed_agents: [agent.id] } });
  const loginAgain = await fetch(`${base}/api/login`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-forwarded-for': '10.9.0.1' },
    body: JSON.stringify({ name: 'Gast', password: 'guest password long', device: 'Laptop2' }),
  });
  const guestCookie2 = loginAgain.headers.get('set-cookie').split(';')[0];
  guest = await App.open(guestCookie2);
  chat = await openChat();
  await sendAndWait(chat, 'active again');
  is('member login copy exists before agent deletion', hasMemberCred(), true);
  const upload = await fetch(`${base}/files?name=note.txt&chat=${chat.id}`, {
    method: 'POST', headers: { cookie: guestCookie2 }, body: 'member file for cleanup',
  });
  const memberFile = await upload.json();
  is('member file for cleanup uploaded', upload.status, 200);
  await sendAndWait(chat, 'with file', [memberFile]);

  await owner.ask({ delete_agent: { id: agent.id } });
  is('deleting an agent removes member workspace, home and copied login', [existsSync(memberAgentDir(member.id, agent.id)), existsSync(memberHomeDir(member.id, agent.id)), hasMemberCred()], [false, false, false]);
  is('deleting an agent removes its member-owned files', existsSync(`${root}/data/files/${memberFile.id}`), false);

  // A later re-created login and push subscription check the language preference and storage.
  const acc3 = await login('Push login');
  const pushAgent = (await owner.ask({ save_agent: { name: 'Push', brain: 'fake', account: acc3.id, trust: 'allow' } })).agent;
  const ecdh = createECDH('prime256v1'); ecdh.generateKeys();
  const p256 = ecdh.getPublicKey().toString('base64url');
  const authSecret = randomBytes(16).toString('base64url');
  await owner.ask({ push_subscribe: { endpoint: 'https://updates.example.com/push/one', p256dh: p256, auth: authSecret, lang: 'nl' } });
  const prefs = { ...s0.preferences, language: 'en' };
  const savedPrefs = (await owner.ask({ save_preferences: prefs })).settings;
  is('saving preferences keeps English', savedPrefs.preferences.language, 'en');
  guest.ws.close(); owner.ws.close();
  await wait(150);
  server.kill('SIGTERM');
  await new Promise((r) => server.once('exit', r));
  const dbText = readdirSync(`${root}/data`).filter((n) => n.startsWith('smidvi.db'))
    .map((n) => readFileSync(`${root}/data/${n}`).toString('latin1')).join('');
  is('push subscription language follows saved preference', dbText.includes('"enabled":true,"lang":"en"'), true);
  is('owner push login agent exists', pushAgent.name, 'Push');
} catch (e) {
  wrong.push(e.stack ?? String(e));
} finally {
  server.kill('SIGKILL');
  rmSync(root, { recursive: true, force: true });
}
for (const w of wrong) console.log(`WRONG ${w}`);
console.log(`${good} good, ${wrong.length} wrong`);
process.exit(wrong.length ? 1 : 0);
