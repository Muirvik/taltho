// Pools of accounts, provider options and workflows, with the real server and a fake brain.
// node test/pool.mjs [path of the smidvi program]
import { spawn } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { randomBytes } from 'node:crypto';
import { createServer } from 'node:net';

const program = process.argv[2] ?? 'target/debug/smidvi';
const here = new URL('.', import.meta.url).pathname;
const root = mkdtempSync(`${tmpdir()}/smidvi-pool-`);
const port = await new Promise((r) => { const s = createServer().listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => r(port)); }); });
const base = `http://127.0.0.1:${port}`;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
let good = 0;
const wrong = [];
const is = (what, a, b = true) => { JSON.stringify(a) === JSON.stringify(b) ? good++ : wrong.push(`${what}: ${JSON.stringify(a)?.slice(0, 500)} instead of ${JSON.stringify(b)}`); };

for (const d of ['web', 'home', 'bin']) mkdirSync(`${root}/${d}`);
writeFileSync(`${root}/web/index.html`, '<p>Smidvi');
const fake = (name, dir, file) => {
  writeFileSync(`${root}/bin/${name}`, `#!/bin/sh\nif [ "$2" = "status" ]; then if [ -f "$${dir}/${file}" ]; then echo '{"loggedIn":true}'; exit 0; fi; exit 1; fi\necho "Open https://example.invalid/${name}"\nIFS= read -r code\nmkdir -p "$${dir}"\nprintf '{"token":"${name}-%s-secret","renewed":0}' "$code" > "$${dir}/${file}"\n`);
  chmodSync(`${root}/bin/${name}`, 0o755);
};
fake('codex', 'CODEX_HOME', 'auth.json');
fake('claude', 'CLAUDE_CONFIG_DIR', '.credentials.json');
const brain = (id) => `[[brain]]\nid = "${id}"\nname = "${id}"\ncommand = "${process.execPath}"\nargs = ["${here}brain.mjs"]\nenv = { FAKE = "pool" }\n`;
writeFileSync(`${root}/smidvi.toml`, `listen = "127.0.0.1:${port}"\ndata = "${root}/data"\nweb = "${root}/web"\nzone = "Europe/Amsterdam"\ntrusted_proxy = "127.0.0.1"\n[work]\nmost = 8\n${['codex', 'claude', 'qwen', 'plain'].map(brain).join('')}`);

let log = '';
let server;
async function up() {
  server = spawn(program, ['serve', `${root}/smidvi.toml`], { env: { HOME: `${root}/home`, PATH: `${root}/bin:${process.env.PATH}` } });
  for (const s of [server.stdout, server.stderr]) s.on('data', (d) => (log += d));
  for (let i = 0; i < 200; i++) { if (await fetch(`${base}/health`).then((r) => r.ok, () => false)) return; await wait(25); }
  throw new Error(`it does not start: ${log}`);
}
const down = (how) => new Promise((r) => { server.once('exit', r); server.kill(how); });

class App {
  static async open(cookie) {
    const a = new App();
    Object.assign(a, { events: [], waiting: new Map(), next: 1, ws: new WebSocket(`${base.replace('http', 'ws')}/ws`, { headers: { cookie } }) });
    a.ws.addEventListener('message', ({ data }) => {
      const m = JSON.parse(data);
      if (m.event) return a.events.push(m.event);
      const s = m.answer ?? m.refused;
      a.waiting.get(s.id)(m.answer ? s.answer : { refused: s.why });
    });
    a.ws.addEventListener('close', () => { a.gone = true; for (const r of a.waiting.values()) r({ refused: 'the connection closed' }); });
    await new Promise((r, j) => { a.ws.addEventListener('open', r); a.ws.addEventListener('error', () => j(new Error('refused'))); });
    return a;
  }
  ask(ask) { if (this.gone) throw new Error(`no connection for ${JSON.stringify(ask)}`); const id = this.next++; return new Promise((r) => { this.waiting.set(id, r); this.ws.send(JSON.stringify({ id, ask })); }); }
  async until(what, f, ms = 12000) {
    for (const end = Date.now() + ms; Date.now() < end; await wait(15)) { const e = await f(); if (e) return e; }
    throw new Error(`${what} did not happen. Log: ${log.slice(-1500)}`);
  }
  async talk(chat, text) {
    const from = this.events.length;
    const r = await this.ask({ send: { id: randomBytes(8).toString('hex'), chat, text, files: [] } });
    if (r !== 'done') throw new Error(JSON.stringify(r));
    return this.until(`an answer to ${text}`, () => this.events.slice(from).map((e) => e.message).find((m) => m?.chat === chat && m.author.agent && m.state !== 'working'));
  }
}
const text = (m) => m.parts.map((p) => p.text).filter(Boolean).join('|');
const notice = (m) => m.parts.map((p) => p.notice?.text).filter(Boolean).join('|');

try {
  await up();
  const code = readFileSync(`${root}/data/setup-code`, 'utf8');
  const made = await fetch(`${base}/api/setup`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code, mode: 'full', name: 'Sam', password: 'long enough', device: 'Test' }) });
  const cookie = made.headers.get('set-cookie').split(';')[0];
  let app = await App.open(cookie);
  const accounts = async () => (await app.ask('accounts')).accounts;
  const account = async (id) => (await accounts()).find((a) => a.id === id);
  const login = async (service, name, code) => {
    const a = (await app.ask({ start_account_login: { service, name } })).account;
    await app.until('a code', async () => (await account(a.id)).detail.includes('https://'));
    await app.ask({ account_code: { id: a.id, code } });
    return app.until('a login', async () => { const x = await account(a.id); return x.status === 'connected' && x; });
  };
  const make = async (name, brain, more = {}) => {
    const { agent } = await app.ask({ save_agent: { id: '', name, brain, account: 'pool', ...more } });
    if (!agent) throw new Error('no agent');
    const { start } = await app.ask('start');
    return { ...agent, chat: start.chats.find((c) => c.kind === 'direct' && c.members[0] === agent.id).id };
  };
  const thread = async (agent) => (await app.ask({ save_chat: { id: '', kind: 'thread', title: '', members: [agent.id] } })).chat.id;
  const who = (m) => JSON.parse(text(m));
  const optionsOf = async (id) => (await app.ask('settings')).settings.providers.providers.find((p) => p.id === id);

  // A pool without accounts says so, and does not use the login of this computer.
  const lone = await make('Lone', 'codex');
  is('an empty pool', notice(await app.talk(lone.chat, 'whoami')), '#pool_empty');

  for (const service of ['codex', 'claude']) {
    const one = await login(service, 'One', 'alfa');
    const two = await login(service, 'Two', 'bravo');
    const three = await login(service, 'Three', 'charlie');
    const agent = await make(`Pool ${service}`, service);
    const first = who(await app.talk(agent.chat, 'whoami'));
    is(`${service}: a pool answers`, /alfa|bravo|charlie/.test(first.login), true);
    is(`${service}: each account has its own folder`, first.folder.includes(`/ai/${service}@`), true);
    is(`${service}: a chat keeps its account`, who(await app.talk(agent.chat, 'whoami')).login, first.login);
    const held = first.login;
    const moved = await app.talk(agent.chat, `spent-${held} please`);
    is(`${service}: a full account hands over`, [moved.state, text(moved).includes('You said'), notice(moved).startsWith(`#failover ${service}\tdefault\t`), notice(moved).endsWith('\t0\tpool')], ['done', true, true, true]);
    const after = who(await app.talk(agent.chat, 'whoami'));
    is(`${service}: and the chat goes on there`, [after.login.includes(held), after.heard], [false, 2]);
    is(`${service}: the new account read the older messages`, (await app.ask({ messages: { chat: agent.chat } })).messages.list.length >= 8);
    const names = { alfa: one, bravo: two, charlie: three };
    const full = await account(names[held].id);
    is(`${service}: the full one rests until its limit ends`, [full.rest_why, Math.abs(full.resting - Date.now() - 3600_000) < 60_000], ['limit', true]);
    is(`${service}: the limits are shown`, (await account(names[after.login].id)).meters?.map((m) => [m.id, m.used, m.window]), [['five_hour', 10, 'PT5H'], ['seven_day', 20, 'P7D']]);

    // Two chats of one agent use two accounts at the same time. Neither login may move.
    const [t1, t2] = [await thread(agent), await thread(agent)];
    const [w1, w2] = await Promise.all([app.talk(t1, 'whoami linger'), app.talk(t2, 'whoami linger')]);
    const both = [who(w1).login, who(w2).login].sort();
    is(`${service}: two chats at once spread`, new Set(both).size, 2);
    await wait(300);
    const seen = {};
    for (const [word, a] of Object.entries(names)) {
      const t = await thread(agent);
      const order = [a.id, ...Object.values(names).map((x) => x.id).filter((x) => x !== a.id)];
      await app.ask({ wake_account: { id: a.id } });
      const o = (await optionsOf(service)).options;
      await app.ask({ save_provider_options: { ...o, pool: { order: 'in_order', accounts: order, paused: [] } } });
      seen[word] = who(await app.talk(t, 'whoami')).login.includes(word);
    }
    is(`${service}: every account still has its own login`, seen, { alfa: true, bravo: true, charlie: true });

    // Words instead of a code, and a limit halfway an answer.
    const t = await thread(agent);
    const order = (await optionsOf(service)).options.pool.accounts;
    const nameOf = (id) => Object.entries(names).find(([, a]) => a.id === id)[0];
    const worded = await app.talk(t, `worded-${nameOf(order[0])}`);
    is(`${service}: a limit in words`, [worded.state, Math.abs((await account(order[0])).resting - Date.now() - 7200_000) < 60_000], ['done', true]);
    const half = await app.talk(t, 'half-way');
    is(`${service}: a half answer is never repeated`, [half.state, text(half), notice(half).startsWith('#quota ')], ['failed', 'first words ', true]);
    is(`${service}: but that account rests too`, (await account(order[1])).rest_why, 'limit');
    is(`${service}: with one left, that one answers`, who(await app.talk(t, 'whoami')).login.includes(nameOf(order[2])), true);
    await app.ask({ wake_account: { id: order[0] } });
    is(`${service}: waking an account`, (await account(order[0])).resting, null);
    const o = (await optionsOf(service)).options;
    await app.ask({ save_provider_options: { ...o, pool: { ...o.pool, paused: [order[0], order[2]] } } });
    await app.ask({ wake_account: { id: order[1] } });
    is(`${service}: paused accounts are left alone`, [(await account(order[0])).paused, who(await app.talk(await thread(agent), 'whoami')).login.includes(nameOf(order[1]))], [true, true]);
    await app.ask({ save_provider_options: { ...o, pool: { order: 'spread', accounts: [], paused: [] } } });
    for (const id of order) await app.ask({ wake_account: { id } });
    // The person adds something while the first account fails. That is a question of its own.
    const busyChat = await thread(agent);
    const sits = who(await app.talk(busyChat, 'whoami')).login;
    const tired = app.talk(busyChat, `tired-${sits} first question`);
    await wait(250);
    const later = app.talk(busyChat, 'second question');
    await tired; await later;
    const replies = await app.until('both answers', async () => { const l = (await app.ask({ messages: { chat: busyChat } })).messages.list; const a = l.filter((m) => m.author.agent && m.state === 'done').slice(1); return a.length === 2 && a; });
    is(`${service}: a message during a switch waits its turn`, replies.map((m) => text(m).replace('Sam: ', '')), [`You said: tired-${sits} first question`, 'You said: second question']);
    for (const id of order) await app.ask({ wake_account: { id } });
    const asked = await app.ask({ account_limits: { id: order[0] } });
    is(`${service}: limits on demand`, asked.account?.meters?.[0]?.used, 10);
    for (const way of ['plainly', 'twice']) {
      const c = await thread(agent);
      const sat = who(await app.talk(c, 'whoami')).login;
      const m = await app.talk(c, `${way}-${sat}`);
      is(`${service}: a limit told ${way} hands over`, [m.state, text(m).includes('You said'), text(m).includes('⚠') || text(m).includes('weekly'), notice(m).startsWith('#failover')], ['done', true, false, true]);
      is(`${service}: and ${way} it rests`, (await account(names[sat].id)).rest_why, 'limit');
      await app.ask({ wake_account: { id: names[sat].id } });
    }
  }

  // Keys of Qwen work the same.
  const key = async (name, key) => (await app.ask({ account_key: { service: 'qwen_token_plan', name, key } })).account;
  const [k1, k2] = [await key('Key one', 'qwen-alfa-key-123'), await key('Key two', 'qwen-bravo-key-456')];
  if (k1 && k2) {
    const agent = await make('Pool qwen', 'qwen');
    const m = await app.talk(agent.chat, 'spent-alfa');
    const n = await app.talk(agent.chat, 'spent-bravo');
    is('qwen: keys rotate until both are full', [m.state, n.state, notice(n).startsWith('#quota ')], ['done', 'failed', true]);
    // The fake answers this one on any account, so a limit here proves that it was not asked.
    const o = await app.talk(agent.chat, 'whoami');
    is('qwen: a told limit is not asked again', [o.state, notice(o).startsWith('#quota '), Number(notice(o).split(/\s/)[1]) > Date.now()], ['failed', true, true]);
    await app.ask({ check_account: { id: k1.id } });
    is('qwen: a check does not end a limit', (await account(k1.id))?.rest_why, 'limit');
  } else wrong.push(`qwen keys: ${JSON.stringify(k1)}`);

  // A fallback goes before accounts that all rest.
  const mixed = await make('Mixed', 'codex', { fallbacks: [{ brain: 'plain', options: {}, account: null, local_login: false }] });
  for (const word of ['alfa', 'bravo', 'charlie']) {
    const order = (await accounts()).filter((a) => a.service === 'codex');
    const id = order.find((a) => a.name === { alfa: 'One', bravo: 'Two', charlie: 'Three' }[word]).id;
    const o = (await optionsOf('codex')).options;
    await app.ask({ save_provider_options: { ...o, pool: { order: 'in_order', accounts: [id], paused: [] } } });
    await app.talk(await thread(await mixed), `spent-${word}`);
  }
  is('all accounts rest', (await accounts()).filter((a) => a.service === 'codex').map((a) => a.rest_why), ['limit', 'limit', 'limit']);
  const backup = await app.talk(mixed.chat, 'hello there');
  is('then the fallback answers', [backup.state, notice(backup).startsWith('#failover plain\t'), notice(backup).endsWith('\t1')], ['done', true, true]);
  for (const a of await accounts()) await app.ask({ wake_account: { id: a.id } });

  // Options of a provider reach its program, and a restart of Smidvi keeps everything.
  const claude = (await optionsOf('claude'));
  is('what Claude can do', claude.can, { cache: true, compact_at: true, compact: true, pool: true });
  is('a forbidden variable', (await app.ask({ save_provider_options: { ...claude.options, env: [{ name: 'PATH', value: '/evil' }] } })).refused?.other?.includes('PATH'), true);
  await app.ask({ save_provider_options: { ...claude.options, env: [{ name: 'EXTRA_WORD', value: 'bonjour' }], cache: 'long', suggest: true, compact_at: 150000, compact_background: true } });
  const talker = await make('Talker', 'claude');
  const got = who(await app.talk(talker.chat, 'whoami'));
  is('options of Claude', [got.env, got.ttl], ['bonjour', '1h']);
  const chat = async (id) => (await app.ask('start')).start.chats.find((c) => c.id === id);
  await app.until('a suggestion of Claude', async () => (await chat(talker.chat)).suggestion === 'Maak er een tabel van');
  const sent = app.talk(talker.chat, 'used-140000');
  await app.until('the suggestion goes', async () => (await chat(talker.chat)).suggestion === '', 2000);
  await sent;
  await app.until('a full chat gets smaller', () => existsSync(`${root}/home/fake/compacted`));
  rmSync(`${root}/home/fake/compacted`);
  is('the chat goes on after that', (await app.talk(talker.chat, 'and now')).state, 'done');

  const codexOptions = (await optionsOf('codex')).options;
  await app.ask({ save_provider_options: { ...codexOptions, suggest: true, compact_at: 120000, pool: { order: 'spread', accounts: [], paused: [] } } });
  const coder = await make('Coder', 'codex');
  is('options of Codex', JSON.parse(who(await app.talk(coder.chat, 'whoami')).config).model_auto_compact_token_limit, 120000);
  await app.until('a suggestion of Codex', async () => (await chat(coder.chat)).suggestion === 'Ga door met stap twee');
  is('a guess is not part of the chat', (await app.ask({ messages: { chat: coder.chat } })).messages.list.length, 2);

  // Switching an AI off and hiding models.
  await app.ask({ brain: { id: 'plain', options: {} } });
  const plain = await optionsOf('plain');
  await app.ask({ save_provider_options: { ...plain.options, models: ['large'] } });
  const brains = async () => (await app.ask('start')).start.brains;
  is('only the chosen models and the one in use', (await brains()).find((b) => b.id === 'plain').settings.find((s) => s.category === 'model').choices.map((c) => c.value), ['small', 'large']);
  await app.ask({ save_provider_options: { ...plain.options, models: [], off: true } });
  is('an AI that is off is gone from the choices', (await brains()).some((b) => b.id === 'plain'), false);
  is('but not from the settings', (await optionsOf('plain')).options.off, true);
  await app.ask({ save_provider_options: { ...plain.options, off: false } });

  // Every agent to the pool with one press.
  const fixed = await make('Fixed', 'codex', { account: null });
  is('all agents to the pool', await app.ask({ pool_agents: { provider: 'codex' } }), 'done');
  is('and it holds', (await app.ask('start')).start.agents.find((a) => a.id === fixed.id).account, 'pool');
  is('no pool for an unknown service', !!(await app.ask({ pool_agents: { provider: 'plain' } })).refused, true);
  const costOf = async () => (await app.ask('settings')).settings.stats.costs.find((c) => c.provider === 'claude').total;
  const costs = (await app.ask('settings')).settings.stats.costs;
  is('costs by AI', costs.find((c) => c.provider === 'claude')?.currency, 'USD');

  // The apps only hear of the models that the owner shows. The settings keep all of them.
  const modelsOf = async () => ((await app.ask({ brain: { id: 'claude', options: {}, account: null } })).brain.settings.find((s) => s.category === 'model')?.choices ?? []).map((m) => m.value);
  is('all models', await modelsOf(), ['small', 'large']);
  const shownNow = await optionsOf('claude');
  await app.ask({ save_provider_options: { ...shownNow.options, models: ['small'] } });
  is('one model', [await modelsOf(), (await optionsOf('claude')).choices.length], [['small'], 2]);
  is('the start too', (await app.ask('start')).start.brains.find((b) => b.id === 'claude').settings.find((s) => s.category === 'model').choices.length, 1);
  await app.ask({ save_provider_options: { ...shownNow.options, models: [] } });

  // Workflows
  const flow = (await app.ask({ save_workflow: { name: 'Report', description: '', steps: [{ agent: talker.id, prompt: 'gather the facts', ask_first: false }, { agent: coder.id, prompt: 'write it down', ask_first: true }] } })).workflow;
  const run = (await app.ask({ run_workflow: { id: flow.id, input: 'numbers of today' } })).workflow_run;
  const runNow = async (id) => (await app.ask('workflows')).workflows.runs.find((r) => r.id === id);
  await app.until('it waits for the owner', async () => (await runNow(run.id)).state === 'waiting');
  let list = (await app.ask({ messages: { chat: run.chat } })).messages.list;
  is('the first step got the input as data', [list[0].parts[1].text.includes('numbers of today'), notice(list.at(-1))], [true, '#workflow_wait 2']);
  await app.ask({ continue_workflow: { run: run.id, go: true } });
  await app.until('it is done', async () => (await runNow(run.id)).state === 'done');
  list = (await app.ask({ messages: { chat: run.chat } })).messages.list;
  is('both agents answered in one thread', new Set(list.map((m) => m.author.agent).filter(Boolean)).size, 2);
  const second = (await app.ask({ run_workflow: { id: flow.id, input: '' } })).workflow_run;
  await app.until('the second waits', async () => (await runNow(second.id)).state === 'waiting');
  is('a workflow that runs cannot go', !!(await app.ask({ delete_workflow: { id: flow.id } })).refused, true);

  await app.talk(talker.chat, 'cost before');
  const before = await costOf();
  await down('SIGTERM');
  await up();
  app = await App.open(cookie);
  await app.talk(talker.chat, 'cost after');
  is('an old session is not paid twice', Math.round((await costOf() - before) * 100), 25);
  is('a waiting run is still there', (await runNow(second.id)).state, 'waiting');
  is('options after a restart', [(await optionsOf('claude')).options.cache, (await optionsOf('codex')).options.compact_at], ['long', 120000]);
  is('the run can end', (await app.ask({ continue_workflow: { run: second.id, go: false } })).workflow_run.state, 'stopped');
  is('and the workflow can go', await app.ask({ delete_workflow: { id: flow.id } }), 'done');

  // An account that goes takes its logins along.
  const codex = (await accounts()).filter((a) => a.service === 'codex');
  const left = () => readdirSync(`${root}/data/agents`).flatMap((a) => { try { return readdirSync(`${root}/data/agents/${a}/ai`); } catch { return []; } });
  is('logins are there', left().some((n) => n === `codex@${codex[0].id}`), true);
  const calm = await make('Calm', 'claude');
  await app.talk(calm.chat, 'whoami');
  const others = left().filter((n) => n.startsWith('claude@')).length;
  const linger = app.talk(calm.chat, 'whoami linger');
  await wait(200);
  await app.ask({ delete_account: { id: codex[0].id } });
  is('others go on with their own work', [(await linger).state, left().filter((n) => n.startsWith('claude@')).length], ['done', others]);
  is('and gone with the account', left().some((n) => n === `codex@${codex[0].id}`), false);
  is('no token in the log', /-(alfa|bravo|charlie)-secret/.test(log), false);
} catch (e) {
  wrong.push(e.stack ?? String(e));
} finally {
  server?.kill('SIGKILL');
  rmSync(root, { recursive: true, force: true });
}
console.log(`${good} good, ${wrong.length} wrong`);
for (const w of wrong) console.log(`- ${w}`);
process.exit(wrong.length ? 1 : 0);
