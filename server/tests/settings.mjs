// Isolated settings and vault test: own empty data, temporary HOME, fake AI, no real accounts.
import { spawn } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, readdirSync, rmSync, statSync, utimesSync, existsSync } from 'node:fs';
import { createServer as createHttpServer } from 'node:http';
import { tmpdir } from 'node:os';
import { createServer } from 'node:net';
import { randomBytes, createHmac } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const here = dirname(fileURLToPath(import.meta.url));
const program = process.argv[2] || join(here, '../../target/release/smidvi');
const brain = join(here, '../../test/brain.mjs');
const safeBrain = join(here, 'safe-brain.mjs');
const root = mkdtempSync(`${tmpdir()}/smidvi-settings-ws-`);
const port = await new Promise((resolve) => { const s = createServer(); s.listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(() => resolve(p)); }); });
const base = `http://127.0.0.1:${port}`;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
let good = 0; const wrong = [];
const is = (what, a, b = true) => { JSON.stringify(a) === JSON.stringify(b) ? good++ : wrong.push(`${what}: ${JSON.stringify(a)?.slice(0, 500)} instead of ${JSON.stringify(b)}`); };

mkdirSync(`${root}/web`); mkdirSync(`${root}/userhome`);
writeFileSync(`${root}/web/index.html`, '<p>Smidvi');
const node = process.execPath;
let updateFail = false;
const updServer = createHttpServer((req, res) => {
  if (req.url === '/api/tags') { res.writeHead(200, { 'content-type': 'application/json' }); res.end(JSON.stringify({ models: [{ name: 'local-small' }] })); return; }
  if (req.url === '/v1/models') { res.writeHead(200, { 'content-type': 'application/json' }); res.end(JSON.stringify({ data: [{ id: 'openai-local' }] })); return; }
  if (updateFail) { res.writeHead(500); res.end('no'); return; }
  res.writeHead(200, { 'content-type': 'application/json' });
  res.end(JSON.stringify({ tag_name: 'v9.9.9', html_url: 'https://example.test/release' }));
});
await new Promise((r) => updServer.listen(0, '127.0.0.1', r));
const updPort = updServer.address().port;
writeFileSync(`${root}/smidvi.toml`, `listen = "127.0.0.1:${port}"\ndata = "${root}/data"\nweb = "${root}/web"\nzone = "Europe/Amsterdam"\ntrusted_proxy = "127.0.0.1"\nmax_upload_mb = 2\n[work]\nmost = 2\nhops = 2\n[updates]\nurl = "http://127.0.0.1:${updPort}/latest.json"\n[[brain]]\nid = "plain"\nname = "Plain"\ncommand = "${node}"\nargs = ["${brain}"]\nenv = { FAKE = "" }\n[[brain]]\nid = "safe"\nname = "Safe"\ncommand = "${node}"\nargs = ["${safeBrain}"]\nenv = { FAKE = "" }\nmember_safe = true\n`);
let log = '';
const server = spawn(program, ['serve', `${root}/smidvi.toml`], { env: { HOME: `${root}/userhome`, PATH: process.env.PATH }, stdio: ['ignore', 'pipe', 'pipe'] });
server.stdout.on('data', (d) => { log += d; }); server.stderr.on('data', (d) => { log += d; });
const post = async (path, body) => fetch(base + path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) });
try {
  for (let i = 0; i < 100; i++) { if (await fetch(`${base}/health`).then((r) => r.ok, () => false)) break; await wait(100); }
  const code = readFileSync(`${root}/data/setup-code`, 'utf8');
  const setup = await post('/api/setup', { code, mode: 'full', name: 'Sam', password: 'long enough', device: 'Test' });
  is('setup', setup.status, 200);
  const cookie = setup.headers.get('set-cookie').split(';')[0];
  const ws = new WebSocket(`ws://127.0.0.1:${port}/ws`, { headers: { cookie } });
  const events = []; const pending = new Map(); let next = 1;
  ws.addEventListener('message', ({ data }) => { const m = JSON.parse(data); if (m.event) events.push(m.event); else { const s = m.answer ?? m.refused; const f = pending.get(s.id); if (f) { pending.delete(s.id); f(m.answer ? s.answer : { refused: s.why }); } } });
  await new Promise((res, rej) => { ws.addEventListener('open', res); ws.addEventListener('error', () => rej(new Error('ws'))); });
  const ask = (a) => new Promise((res) => { const id = next++; pending.set(id, res); ws.send(JSON.stringify({ id, ask: a })); });
  const until = async (f, ms = 30000) => { const end = Date.now() + ms; while (Date.now() < end) { const x = f(); if (x) return x; await wait(40); } throw new Error('timeout ' + log.slice(-500)); };
  const send = (chat, text) => ask({ send: { id: randomBytes(6).toString('hex'), chat, text, files: [] } });
  const answer = async (chat, from) => until(() => events.slice(from).find((e) => e.message?.chat === chat && e.message.author.agent && e.message.state !== 'working')?.message);
  const text = (m) => m.parts.map((p) => p.text).filter(Boolean).join('|');

  let s = (await ask('settings')).settings;
  is('safe defaults', [s.server.external_content, s.google_apps.enabled, s.defaults.local_scripts, s.proactivity.enabled, s.external_desktop.access, s.updates.host_managed, s.preferences.language], [false, false, false, false, 'nobody', true, 'en']);
  is('owner and built-in role', [s.members.length, s.members[0].owner, s.roles[0].builtin, s.audit_count, s.vault_count], [1, true, true, 0, 0]);

  s = (await ask({ save_server_general: { ...s.server, server_name: 'Mijn Smidvi', external_content: true } })).settings;
  is('server general saved', [s.server.server_name, s.server.external_content, s.audit_count > 0], ['Mijn Smidvi', true, true]);
  s = (await ask({ save_profile: { display_name: 'Sam Example', bio: 'test', avatar_file: '', share_enabled: true } })).settings;
  is('profile edit', [s.profile.display_name, s.profile.share_enabled, s.profile.share_id.length > 5], ['Sam Example', true, true]);
  const prefs = { ...s.preferences, theme: 'dark', language: 'nl', compact_messages: true };
  prefs.notifications.answers = false;
  s = (await ask({ save_preferences: prefs })).settings;
  is('preferences saved', [s.preferences.theme, s.preferences.language, s.preferences.notifications.answers], ['dark', 'nl', false]);
  s = (await ask({ save_shortcuts: { shortcuts: [{ action: 'search', keys: 'Ctrl+K' }] } })).settings;
  is('shortcuts saved', s.shortcuts, [{ action: 'search', keys: 'Ctrl+K' }]);
  s = (await ask({ save_proactivity: { enabled: true, deadlines: true, answers: false, next_steps: false, ideas: false, ongoing: false, notifications: false, sources: [], servers: [], primary_agent: '', updated: 0 } })).settings;
  is('proactivity saved', [s.proactivity.enabled, s.proactivity.deadlines], [true, true]);
  s = (await ask({ save_personality: { answer_style: 'classic', own_behavior: true, about_me: 'Kort praten.', rules: 'Geen geheimen tonen.', updated: 0 } })).settings;
  is('personality saved', s.personality.rules, 'Geen geheimen tonen.');
  s = (await ask({ save_agent_defaults: { ...s.defaults, local_scripts: true, include_in_commits: true, max_agents: 5 } })).settings;
  is('agent defaults saved', [s.defaults.local_scripts, s.defaults.include_in_commits, s.defaults.max_agents], [true, true, 5]);
  s = (await ask({ set_gemini_live_key: { key: 'gemini-test-secret-123' } })).settings;
  is('gemini key set without returning it', [s.defaults.gemini_key_set, JSON.stringify(s).includes('gemini-test-secret-123')], [true, false]);
  s = (await ask('clear_gemini_live_key')).settings;
  is('gemini key cleared', s.defaults.gemini_key_set, false);
  s = (await ask({ save_memory_settings: { memories_per_agent: 20, review_every_turns: 5, skills_per_agent: 10, skill_learning: 'ask', learn_from_browser: false, updated: 0 } })).settings;
  is('memory settings saved', [s.memory.memories_per_agent, s.memory.review_every_turns], [20, 5]);
  s = (await ask({ save_memory_settings: { ...s.memory, review_every_turns: 0 } })).settings;
  is('memory review can be switched off with zero', s.memory.review_every_turns, 0);
  await ask({ save_memory_settings: { ...s.memory, review_every_turns: 5 } });

  const agent = (await ask({ save_agent: { name: 'Tessa', brain: 'plain', trust: 'allow' } })).agent;
  s = (await ask('settings')).settings;
  is('new agent gets manage in everyone', s.roles[0].agents.find((a) => a.agent === agent.id)?.access, 'manage');
  const chat = await until(() => events.find((e) => e.chat?.members?.[0] === agent.id)?.chat);
  let everyone = s.roles.find((r) => r.id === 'everyone');
  let changed = { ...everyone, agents: everyone.agents.map((a) => a.agent === agent.id ? { ...a, access: 'none' } : a) };
  await ask({ save_role: changed });
  is('none role refuses send', !!(await send(chat.id, 'hallo')).refused, true);
  changed = { ...everyone, agents: everyone.agents.map((a) => a.agent === agent.id ? { ...a, access: 'manage' } : a) };
  await ask({ save_role: changed });
  const from = events.length;
  is('send works again', await send(chat.id, 'hallo'), 'done');
  const m = await answer(chat.id, from);
  is('answer from fake AI', text(m).includes('You said:') && text(m).includes('hallo'), true);

  const secret1 = 'vault-secret-one-987';
  const secret2 = 'vault-secret-two-654';
  let item = (await ask({ save_vault_item: { id: '', name: 'Mijn login', kind: 'login', username: 'sam@example.test', url: 'https://example.test', env_name: '', agents: [agent.id], fields: [{ name: 'password', change: { replace: secret1 } }] } })).vault_item;
  is('vault add metadata only', [item.name, item.kind, item.secret_names, JSON.stringify(item).includes(secret1)], ['Mijn login', 'login', ['password'], false]);
  item = (await ask({ save_vault_item: { id: item.id, name: 'Mijn login 2', kind: 'login', username: 'sam@example.test', url: 'https://example.test', env_name: '', agents: [agent.id], fields: [{ name: 'password', change: 'keep' }] } })).vault_item;
  is('vault edit keeps secret', [item.name, item.secret_names], ['Mijn login 2', ['password']]);
  let key = (await ask({ save_vault_item: { id: '', name: 'TEST_VAULT_KEY', kind: 'api_key', username: '', url: '', env_name: 'TEST_VAULT_KEY', agents: [agent.id], fields: [{ name: 'value', change: { replace: secret1 } }] } })).vault_item;
  const f1 = events.length;
  await send(chat.id, 'run echo "${TEST_VAULT_KEY}"');
  const m1 = await answer(chat.id, f1);
  is('vault env reaches allowed agent and is redacted', [JSON.stringify(m1).includes(secret1), text(m1).includes('***')], [false, true]);
  key = (await ask({ save_vault_item: { id: key.id, name: 'TEST_VAULT_KEY', kind: 'api_key', username: '', url: '', env_name: 'TEST_VAULT_KEY', agents: [agent.id], fields: [{ name: 'value', change: { replace: secret2 } }] } })).vault_item;
  const f2 = events.length;
  await send(chat.id, 'run test "$TEST_VAULT_KEY" = "vault-secret-two-""654" && echo new || echo old');
  const m2 = await answer(chat.id, f2);
  is('vault replace secret reaches new brain turn', JSON.parse(text(m2)).stdout.trim(), 'new');
  await ask({ save_vault_item: { id: key.id, name: 'TEST_VAULT_KEY', kind: 'api_key', username: '', url: '', env_name: 'TEST_VAULT_KEY', agents: [], fields: [] } });
  const f3 = events.length;
  await send(chat.id, 'run echo "[${TEST_VAULT_KEY:-}]"');
  const m3 = await answer(chat.id, f3);
  is('vault permission removal takes effect', JSON.parse(text(m3)).stdout.trim(), '[]');
  is('vault list never returns values', JSON.stringify(await ask('vault_items')).includes(secret1) || JSON.stringify(await ask('vault_items')).includes(secret2), false);
  is('vault delete needs confirmation', !!(await ask({ delete_vault_item: { id: key.id, confirm: false } })).refused, true);
  await ask({ delete_vault_item: { id: key.id, confirm: true } });
  is('vault delete works', (await ask('vault_items')).vault_items.some((x) => x.id === key.id), false);
  is('vault secret not in database files', readdirSync(`${root}/data`).filter((f) => f.startsWith('smidvi.db')).every((f) => !readFileSync(`${root}/data/${f}`).toString('latin1').includes(secret1)), true);
  const audit = await ask({ audit: { query: 'vault', action: 'vault', before: null, limit: 50 } });
  is('audit has vault changes without secrets', [audit.audit.entries.some((e) => e.action === 'vault.save'), JSON.stringify(audit).includes(secret2)], [true, false]);

  let custom = (await ask({ save_role: { id: '', name: 'Alleen chat', description: 'test', builtin: false, agents: [{ agent: agent.id, access: 'chat' }], at: 0, updated: 0 } })).role;
  is('role delete needs confirmation', !!(await ask({ delete_role: { id: custom.id, confirm: false } })).refused, true);
  await ask({ delete_role: { id: custom.id, confirm: true } });
  is('built-in role cannot be deleted', !!(await ask({ delete_role: { id: 'everyone', confirm: true } })).refused, true);
  s = (await ask({ save_provider_settings: { default_provider: 'plain', default_model: 'small', default_effort: 'low', auto_discover_local: false, scan_hosts: [] } })).settings;
  is('providers saved', s.providers.default_model, 'small');
  s = (await ask({ save_acp_agent: { id: 'extra', name: 'Extra', command: '/bin/true', args: [], description: 'test', at: 0, updated: 0 } })).settings;
  is('acp agent saved', s.providers.acp_agents.some((a) => a.id === 'extra'), true);
  s = (await ask({ delete_acp_agent: { id: 'extra', confirm: true } })).settings;
  is('acp agent deleted', s.providers.acp_agents.length, 0);
  s = (await ask('refresh_providers')).settings;
  is('refresh providers local only', s.providers.refreshed_at !== null, true);
  s = (await ask({ save_storage_settings: { auto_cleanup: false, max_total_bytes: 0, cleanup_after_hours: 24, updated: 0 } })).settings;
  is('storage setting saved with real measurement', [s.storage.settings.auto_cleanup, s.storage.settings.cleanup_after_hours, s.storage.total_bytes > 0, s.storage.categories.some((c) => c.id === 'trash')], [false, 24, true, true]);
  s = (await ask('check_updates')).settings;
  is('updates checked against local mirror without download', [s.updates.host_managed, s.updates.checked_at !== null, s.updates.latest_version, s.updates.update_available, s.updates.release_url, s.updates.check_error], [true, true, '9.9.9', true, 'https://example.test/release', '']);
  s = (await ask({ save_external_desktop: { access: 'admins', updated: 0 } })).settings;
  is('external desktop changed explicitly', s.external_desktop.access, 'admins');
  s = (await ask({ save_google_apps: { enabled: true, updated: 0 } })).settings;
  is('google toggle saved', s.google_apps.enabled, true);
  s = (await ask({ save_browser_profile: { id: '', name: 'Werk', agent: agent.id, proxy: '', user_agent: '', enabled: true, at: 0, updated: 0 } })).settings;
  const bp = s.browser_profiles[0].id;
  is('browser profile saved', s.browser_profiles.length, 1);
  s = (await ask({ delete_browser_profile: { id: bp, confirm: true } })).settings;
  is('browser profile deleted', s.browser_profiles.length, 0);
  is('browser proxy with credentials in url is refused', !!(await ask({ save_browser_profile: { id: '', name: 'Slecht', agent: agent.id, proxy: 'http://user:pw@example.test:8080', user_agent: '', enabled: true, at: 0, updated: 0 } })).refused, true);
  is('site url with credentials is refused', !!(await ask({ save_site: { id: '', name: 'Slecht', url: 'https://user:pw@example.test/', note: '', agents: [], at: 0, updated: 0 } })).refused, true);
  s = (await ask({ save_site: { id: '', name: 'Docs', url: 'https://example.test/docs', note: '', agents: [agent.id], at: 0, updated: 0 } })).settings;
  is('site saved', s.sites[0].url, 'https://example.test/docs');
  s = (await ask({ save_mcp_access: { enabled: true, rules: [], updated: 0 } })).settings;
  is('mcp access saved', s.mcp_access.enabled, true);
  s = (await ask({ save_experimental: { flags: [{ id: 'live_speech', enabled: true, description: 'test' }], updated: 0 } })).settings;
  is('experimental flag saved', s.experimental.flags[0].enabled, true);
  const made = await ask({ create_invite: { label: 'Vriend', role: 'member', hours: 24, max_uses: 1 } });
  is('invite code returned once', made.invite_made.code.length >= 8, true);
  s = (await ask({ revoke_invite: { id: made.invite_made.invite.id } })).settings;
  is('invite revoked', s.invites[0].revoked, true);
  s = (await ask({ save_billing: { credits_enabled: true, balance: 100, ask_above: 50, updated: 0 } })).settings;
  is('billing local ledger saved', [s.billing.settings.credits_enabled, s.billing.settings.balance, s.defaults.credits_enabled], [true, 100, true]);
  const roles = await ask('roles');
  is('roles list includes everyone', roles.roles.some((r) => r.id === 'everyone' && r.builtin), true);
  const members = await ask('members');
  is('members list has owner', [members.members.length, members.members[0].owner], [1, true]);
  is('data directory stays private', statSync(`${root}/data`).mode & 0o777, 0o700);

  // Round 2: storage preview, provider check, defaults, speech and connections.
  mkdirSync(`${root}/data/files`, { recursive: true });
  const orphan = `${root}/data/files/orphan-old-file`;
  writeFileSync(orphan, 'old orphan');
  const oldTime = new Date(Date.now() - 48 * 3600 * 1000);
  utimesSync(orphan, oldTime, oldTime);
  let prev = (await ask('preview_storage_cleanup')).storage_preview;
  is('storage preview lists only safe old orphan', [prev.candidates.some((c) => c.id === 'orphan-old-file' && c.kind === 'orphan_file'), prev.planned_bytes >= 10], [true, true]);
  is('storage apply needs confirmation', !!(await ask({ apply_storage_cleanup: { preview_id: prev.id, confirm: false } })).refused, true);
  let cleaned = (await ask({ apply_storage_cleanup: { preview_id: prev.id, confirm: true } })).storage_cleanup;
  is('storage apply removes confirmed orphan', [cleaned.removed >= 1, readdirSync(`${root}/data/files`).includes('orphan-old-file')], [true, false]);
  const again = (await ask('preview_storage_cleanup')).storage_preview;
  is('storage preview no longer lists it', again.candidates.some((c) => c.id === 'orphan-old-file'), false);

  const pc = await ask({ check_provider_updates: { id: 'plain' } });
  is('provider version check is local and reports present', [pc.provider_check.status, pc.provider_check.version.startsWith('v')], ['present', true]);
  s = (await ask({ save_provider_settings: { default_provider: 'plain', default_model: 'small', default_effort: 'low', auto_discover_local: true, scan_hosts: [`127.0.0.1:${updPort}`] } })).settings;
  s = (await ask('refresh_providers')).settings;
  is('local provider scan finds Ollama and OpenAI loopback models', [s.providers.local_models.some((m) => m.name === 'local-small' && m.provider === 'ollama'), s.providers.local_models.some((m) => m.name === 'openai-local' && m.provider === 'openai'), s.providers.providers.some((p) => p.kind === 'local' && p.models.length >= 1)], [true, true, true]);
  s = (await ask({ save_provider_settings: { default_provider: 'plain', default_model: 'small', default_effort: 'low', auto_discover_local: false, scan_hosts: [] } })).settings;
  const dbrain = (await ask({ save_agent: { name: 'Standaard', brain: '', trust: 'allow' } })).agent;
  is('new agent gets default provider model and effort', [dbrain.brain, dbrain.options.model, dbrain.options.effort], ['plain', 'small', 'low']);
  await ask({ delete_agent: { id: dbrain.id } });
  const conn = (await ask('connection_status')).connections;
  is('connection status is honest and counts local settings', [conn.ssh_servers, conn.browser_profiles, conn.sites, conn.google_enabled, conn.note.includes('No external connection')], [0, 0, 1, true, true]);
  const speech = (await ask('speech_status')).speech_status;
  is('speech status is honest and keyless', [speech.gemini_key_set, speech.speech_to_text_model, speech.available, speech.note.includes('no microphone')], [false, 'tinyasr', false, true]);

  // Round 2: real memory review on the next turn, counted in the prompt.
  s = (await ask({ save_memory_settings: { memories_per_agent: 20, review_every_turns: 2, skills_per_agent: 10, skill_learning: 'ask', learn_from_browser: false, updated: 0 } })).settings;
  const due = await ask({ review_memories: { agent: agent.id } });
  is('memory review can be requested for an agent', [due.memory_review.due, due.memory_review.agent], [true, agent.id]);
  let rf = events.length;
  await send(chat.id, 'context');
  let rm = await answer(chat.id, rf);
  is('next turn contains real memory review instruction', JSON.parse(text(rm)).system.includes('Memory review is due now'), true);
  rf = events.length;
  await send(chat.id, 'context');
  rm = await answer(chat.id, rf);
  is('memory review is not repeated on every turn', JSON.parse(text(rm)).system.includes('Memory review is due now'), false);

  // Round 2: proactivity is a real local turn and can be switched off.
  s = (await ask({ save_proactivity: { enabled: true, deadlines: true, answers: false, next_steps: true, ideas: true, ongoing: false, notifications: true, sources: ['lokaal-bestand'], servers: ['eigen-server'], primary_agent: agent.id, interval_minutes: 1, last_run: null, updated: 0 } })).settings;
  let rt = await ask('run_proactivity');
  is('proactivity runs for the chosen primary agent', [rt.proactive.ran, rt.proactive.agent, rt.proactive.chat], [true, agent.id, chat.id]);
  await until(() => events.some((e) => e.message?.chat === chat.id && e.message.author === 'smidvi' && e.message.parts?.some((p) => p.text?.includes('Proactive check'))));
  is('proactivity message stays local and mentions enabled categories', events.some((e) => e.message?.chat === chat.id && e.message.parts?.some((p) => p.text?.includes('Only these categories are enabled: deadlines, next steps, ideas') && !p.text.includes('http://'))), true);
  s = (await ask({ save_proactivity: { ...s.proactivity, enabled: false } })).settings;
  rt = await ask('run_proactivity');
  is('proactivity off does nothing', [rt.proactive.ran, rt.proactive.reason], [false, 'proactivity is off']);

  // Round 2: parallel limits are enforced through the real worker semaphore.
  s = (await ask({ save_agent_defaults: { ...s.defaults, threads_total: 2, parallel_per_agent: 1, max_agents: 5 } })).settings;
  const room = (await ask({ save_chat: { kind: 'room', title: 'Parallel kamer', members: [agent.id] } })).chat;
  let slowFrom = events.length;
  await send(chat.id, 'slow');
  await wait(250);
  await send(room.id, 'fast');
  await wait(500);
  is('per-agent parallel limit holds the second turn', events.slice(slowFrom).some((e) => e.message?.chat === room.id && e.message.author?.agent && e.message.state !== 'working'), false);
  await ask({ stop: { chat: chat.id } });
  const fastAnswer = await until(() => events.slice(slowFrom).find((e) => e.message?.chat === room.id && e.message.author?.agent && e.message.state !== 'working')?.message);
  is('second turn runs after the first is stopped', text(fastAnswer).startsWith('é0'), true);
  s = (await ask({ save_agent_defaults: { ...s.defaults, threads_total: 1, parallel_per_agent: 4, max_agents: 5 } })).settings;
  const agent2 = (await ask({ save_agent: { name: 'Bea', brain: 'plain', trust: 'allow' } })).agent;
  const chat2 = await until(() => events.find((e) => e.chat?.members?.[0] === agent2.id && e.chat?.kind === 'direct')?.chat);
  let globalFrom = events.length;
  await send(chat.id, 'slow');
  await wait(250);
  await send(chat2.id, 'fast');
  await wait(500);
  is('global threads total limit holds another agent', events.slice(globalFrom).some((e) => e.message?.chat === chat2.id && e.message.author?.agent && e.message.state !== 'working'), false);
  await ask({ stop: { chat: chat.id } });
  const globalAnswer = await until(() => events.slice(globalFrom).find((e) => e.message?.chat === chat2.id && e.message.author?.agent && e.message.state !== 'working')?.message);
  is('other agent runs after the first stops', text(globalAnswer).startsWith('é0'), true);
  await ask({ delete_agent: { id: agent2.id } });
  await ask({ save_agent_defaults: { ...s.defaults, threads_total: 0, parallel_per_agent: 4, max_agents: 5 } });

  // Round 2: members and invitations, strictly separated from the owner workspace.
  const memberAgent = (await ask({ save_agent: { name: 'Mia', brain: 'safe', trust: 'ask' } })).agent;
  await ask({ save_agent: { ...memberAgent, instructions: 'OWNER-PRIVATE-INSTRUCTION-XYZ' } });
  await ask({ save_memory: { id: '', agent: null, text: 'OWNER-MEMORY-SECRET-XYZ', at: 0 } });
  const ownerStart = (await ask('start')).start;
  is('owner still receives full agent fields', ownerStart.agents.find((a) => a.id === memberAgent.id)?.instructions, 'OWNER-PRIVATE-INSTRUCTION-XYZ');
  const memberCookie = async (cookieValue) => {
    const ev = []; const pend = new Map(); let n = 1;
    const w = new WebSocket(`ws://127.0.0.1:${port}/ws`, { headers: { cookie: cookieValue } });
    w.addEventListener('message', ({ data }) => { const m = JSON.parse(data); if (m.event) ev.push(m.event); else { const s = m.answer ?? m.refused; const f = pend.get(s.id); if (f) { pend.delete(s.id); f(m.answer ? s.answer : { refused: s.why }); } } });
    await new Promise((res, rej) => { w.addEventListener('open', () => { res(); }); w.addEventListener('error', () => { rej(new Error('member ws')); }); });
    return { w, ev, ask: (a) => new Promise((res) => { const id = n++; pend.set(id, res); w.send(JSON.stringify({ id, ask: a })); }), until: async (f, ms = 15000) => { const end = Date.now() + ms; while (Date.now() < end) { const x = f(); if (x) return x; await wait(30); } throw new Error('member timeout'); } };
  };
  const inv = (await ask({ create_invite: { label: 'Gast', role: 'member', hours: 24, max_uses: 1 } })).invite_made;
  is('invalid invite role is refused', !!(await ask({ create_invite: { label: 'Fout', role: 'admin', hours: 24, max_uses: 1 } })).refused, true);
  const joinRes = await fetch(`${base}/api/join`, { method: 'POST', headers: { 'content-type': 'application/json', 'x-forwarded-for': '10.2.0.1' }, body: JSON.stringify({ code: inv.code, name: 'Gast', password: 'guest password long', device: 'GastPhone' }) });
  is('invite can be redeemed for a member', [joinRes.status, joinRes.headers.get('set-cookie')?.includes('HttpOnly')], [200, true]);
  const gastCookie = joinRes.headers.get('set-cookie').split(';')[0];
  const reuse = await fetch(`${base}/api/join`, { method: 'POST', headers: { 'content-type': 'application/json', 'x-forwarded-for': '10.2.0.2' }, body: JSON.stringify({ code: inv.code, name: 'Gast2', password: 'guest password long', device: 'GastPhone2' }) });
  is('invite is single use', reuse.status, 401);
  const guest = await memberCookie(gastCookie);
  let gs = (await guest.ask('start')).start;
  is('new member starts shielded with no agents or chats', [gs.member?.name, gs.member?.role, gs.agents.length, gs.chats.length], ['Gast', 'member', 0, 0]);
  const gset = await guest.ask('settings'); const gsec = await guest.ask('secrets'); const groles = await guest.ask('roles'); const gaud = await guest.ask({ audit: { query: '', action: '', before: null, limit: 10 } });
  is('member cannot read settings or vault', [!!gset.refused, !!gsec.refused, !!groles.refused, !!gaud.refused], [true, true, true, true]);
  is('member cannot manage roles or members', [!!(await guest.ask({ save_role: { ...s.roles[0] } })).refused, !!(await guest.ask({ save_member: { id: gs.member.id, name: 'Gast', role: 'member', active: true, allowed_agents: [] } })).refused], [true, true]);
  const gastMember = gs.member;
  const unsafeGrant = await ask({ save_member: { id: gastMember.id, name: 'Gast', role: 'member', active: true, allowed_agents: [agent.id] } });
  is('unsafe full-right brain is refused for a member with a clear message', unsafeGrant.refused?.other?.includes('member chats are blocked for this agent'), true);
  const sudoAgent = (await ask({ save_agent: { name: 'SudoSafe', brain: 'safe', trust: 'ask', sudo_mode: 'ask' } })).agent;
  const sudoGrant = await ask({ save_member: { id: gastMember.id, name: 'Gast', role: 'member', active: true, allowed_agents: [sudoAgent.id] } });
  is('member grant refuses a sudo-enabled brain with a clear message', sudoGrant.refused?.other?.includes('switch off sudo'), true);
  await ask({ delete_agent: { id: sudoAgent.id } });
  const localAgent = (await ask({ save_agent: { name: 'LocalSafe', brain: 'safe', trust: 'ask', local_login: true } })).agent;
  const localGrant = await ask({ save_member: { id: gastMember.id, name: 'Gast', role: 'member', active: true, allowed_agents: [localAgent.id] } });
  is('member grant refuses local login with a clear message', localGrant.refused?.other?.includes('local login cannot be shared'), true);
  await ask({ delete_agent: { id: localAgent.id } });
  let gm = (await ask({ save_member: { id: gastMember.id, name: 'Gast', role: 'member', active: true, allowed_agents: [memberAgent.id] } })).member;
  is('owner grants a safe agent and server makes a separate chat', gm.allowed_agents, [memberAgent.id]);
  gs = (await guest.ask('start')).start;
  const gastChat = gs.chats.find((c) => c.people.includes(gm.id));
  is('member sees own direct chat and no owner chat', [gs.agents.length, gs.chats.length, !!gastChat, gastChat?.members], [1, 1, true, [memberAgent.id]]);
  is('member cannot see owner chat messages', !!(await guest.ask({ messages: { chat: chat.id } })).refused, true);
  is('owner cannot see member chat', !!(await ask({ messages: { chat: gastChat.id } })).refused, true);
  const gastFrom = guest.ev.length;
  is('member can send in own chat', await guest.ask({ send: { id: randomBytes(6).toString('hex'), chat: gastChat.id, text: 'hallo van gast', files: [] } }), 'done');
  const gastAns = await guest.until(() => guest.ev.slice(gastFrom).find((e) => e.message?.chat === gastChat.id && e.message.author?.agent && e.message.state !== 'working')?.message);
  is('member chat answer reaches member', text(gastAns).includes('hallo van gast'), true);
  let ctxFrom = guest.ev.length;
  await guest.ask({ send: { id: randomBytes(6).toString('hex'), chat: gastChat.id, text: 'context', files: [] } });
  const memberCtxAns = await guest.until(() => guest.ev.slice(ctxFrom).find((e) => e.message?.chat === gastChat.id && e.message.author?.agent && e.message.state !== 'working')?.message);
  const memberCtx = JSON.parse(text(memberCtxAns));
  is('member chat prompt has no owner instructions, name or memories', [memberCtx.system.includes('OWNER-PRIVATE'), memberCtx.system.includes('OWNER-MEMORY'), memberCtx.text.includes('OWNER-PRIVATE'), memberCtx.text.includes('OWNER-MEMORY'), memberCtx.system.includes('Sam'), memberCtx.text.includes('Sam')], [false, false, false, false, false, false]);
  is('member chat prompt is marked as member chat without tools', [memberCtx.system.includes('member of this Smidvi'), memberCtx.system.includes('Tools are not available')], [true, true]);
  is('member chat runs in private member workspace, not owner workspace', [memberCtx.cwd, memberCtx.cwd === join(root, 'data', 'members', gm.id, 'agents', memberAgent.id), memberCtx.cwd !== join(root, 'data', 'agents', memberAgent.id)], [join(root, 'data', 'members', gm.id, 'agents', memberAgent.id), true, true]);
  const shellFrom = guest.ev.length;
  const shellMarker = join(root, 'member-brain-should-not-shell');
  await guest.ask({ send: { id: randomBytes(6).toString('hex'), chat: gastChat.id, text: `run touch ${shellMarker}`, files: [] } });
  await guest.until(() => guest.ev.slice(shellFrom).find((e) => e.message?.chat === gastChat.id && e.message.author?.agent && e.message.state !== 'working')?.message);
  is('safe member provider has no shell execution', existsSync(shellMarker), false);
  let toolFrom = guest.ev.length;
  await guest.ask({ send: { id: randomBytes(6).toString('hex'), chat: gastChat.id, text: 'tool memories {}', files: [] } });
  const memberToolAns = await guest.until(() => guest.ev.slice(toolFrom).find((e) => e.message?.chat === gastChat.id && e.message.author?.agent && e.message.state !== 'working')?.message);
  is('agent tools and memories are blocked in member chats', [text(memberToolAns).startsWith('wrong'), text(memberToolAns).includes('tools are not available in member chats'), text(memberToolAns).includes('OWNER-MEMORY-SECRET')], [true, true, false]);
  is('member cannot change global notification text setting', !!(await guest.ask({ set_notify_text: { on: true } })).refused, true);
  const ownerSaw = events.some((e) => e.message?.chat === gastChat.id || e.chat?.id === gastChat.id);
  is('owner workspace receives no member events', ownerSaw, false);
  let ownerFrom = events.length;
  await send(chat.id, 'privé van eigenaar');
  await until(() => events.slice(ownerFrom).find((e) => e.message?.chat === chat.id && e.message.author?.agent && e.message.state !== 'working')?.message);
  is('member workspace receives no owner events', guest.ev.some((e) => e.message?.chat === chat.id || e.chat?.id === chat.id), false);

  // Member TOTP is refused for a member, and owner-only TOTP is never leaked.
  const totpSecret = 'GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ';
  const b32 = (text) => { const map='ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'; let bits=''; for (const c of text.replace(/[^A-Z2-7]/gi,'').toUpperCase()) bits += map.indexOf(c).toString(2).padStart(5,'0'); const out=[]; for(let i=0;i+8<=bits.length;i+=8) out.push(parseInt(bits.slice(i,i+8),2)); return Buffer.from(out); };
  const totpAt = (ms) => { const c=Buffer.alloc(8); c.writeBigUInt64BE(BigInt(Math.floor(ms/1000/30))); const h=createHmac('sha1', b32(totpSecret)).update(c).digest(); const o=h[19]&15; return ((h.readUInt32BE(o)&0x7fffffff)%1000000).toString().padStart(6,'0'); };
  const totpItem = (await ask({ save_vault_item: { id: '', name: 'TOTP test', kind: 'login', username: 'sam@example.test', url: 'https://example.test', env_name: '', agents: [], fields: [{ name: 'two_step_key', change: { replace: totpSecret } }] } })).vault_item;
  is('member cannot request vault TOTP', !!(await guest.ask({ vault_totp: { id: totpItem.id } })).refused, true);
  const totpAns = await ask({ vault_totp: { id: totpItem.id } });
  const totp = totpAns.totp;
  is('owner gets explicit TOTP code matching RFC secret', [totp.item_id, totp.code, totp.code === totpAt(totp.at), totp.digits, totp.period, totp.seconds_left >= 1 && totp.seconds_left <= 30], [totpItem.id, totp.code, true, 6, 30, true]);
  is('TOTP code and secret stay out of audit, chat and logs', [JSON.stringify(await ask({ audit: { query: 'vault', action: 'vault', before: null, limit: 100 } })).includes(totp.code), JSON.stringify(await ask({ messages: { chat: chat.id } })).includes(totp.code), log.includes(totp.code), log.includes(totpSecret), JSON.stringify(await readdirSync(`${root}/data`)).includes(totpSecret)], [false, false, false, false, false]);
  const noTotp = (await ask({ save_vault_item: { id: '', name: 'Geen TOTP', kind: 'login', username: 'x', url: 'https://example.test', env_name: '', agents: [], fields: [{ name: 'password', change: { replace: 'not-a-totp-secret' } }] } })).vault_item;
  is('TOTP request without two-step key is refused without leaking', !!(await ask({ vault_totp: { id: noTotp.id } })).refused, true);

  // Safe member attachments: owned per member and chat, invisible to owner files.
  const ownerUpload = await fetch(`${base}/files?name=owner-secret.txt`, { method: 'POST', headers: { cookie }, body: 'OWNER FILE CONTENT' });
  const ownerFile = await ownerUpload.json();
  is('owner uploads own attachment normally', ownerUpload.status, 200);
  is('member upload needs own chat', (await fetch(`${base}/files?name=note.txt`, { method: 'POST', headers: { cookie: gastCookie }, body: 'x' })).status, 400);
  is('member cannot upload into owner chat', (await fetch(`${base}/files?name=note.txt&chat=${chat.id}`, { method: 'POST', headers: { cookie: gastCookie }, body: 'x' })).status, 403);
  const memberUpload = await fetch(`${base}/files?name=note.txt&chat=${gastChat.id}`, { method: 'POST', headers: { cookie: gastCookie }, body: 'member file content' });
  const memberFile = await memberUpload.json();
  is('member uploads own safe attachment', [memberUpload.status, typeof memberFile.id === 'string' && memberFile.id.length > 8], [200, true]);
  const ownerFiles = (await ask('files')).files.map((f) => f.file.id);
  is('member file stays out of owner file list and download', [ownerFiles.includes(memberFile.id), ownerFiles.includes(ownerFile.id), (await fetch(`${base}/files/${memberFile.id}/note.txt`, { headers: { cookie } })).status], [false, true, 404]);
  const memberGot = await fetch(`${base}/files/${memberFile.id}/note.txt`, { headers: { cookie: gastCookie } });
  is('member downloads own attachment but not owner attachment', [memberGot.status, await memberGot.text(), (await fetch(`${base}/files/${ownerFile.id}/owner-secret.txt`, { headers: { cookie: gastCookie } })).status], [200, 'member file content', 404]);
  const ownerCopyRes = await fetch(`${base}/files?name=copy.txt`, { method: 'POST', headers: { cookie }, body: 'member file content' });
  const ownerCopy = await ownerCopyRes.json();
  const memberCopyRes = await fetch(`${base}/files?name=copy.txt&chat=${gastChat.id}`, { method: 'POST', headers: { cookie: gastCookie }, body: 'OWNER FILE CONTENT' });
  const memberCopy = await memberCopyRes.json();
  is('same file content gets isolated per-tenant ids without stealing or oracle', [
    ownerCopyRes.status,
    memberCopyRes.status,
    ownerCopy.id !== memberFile.id,
    memberCopy.id !== ownerFile.id,
    (await fetch(`${base}/files/${memberCopy.id}/copy.txt`, { headers: { cookie } })).status,
    (await fetch(`${base}/files/${ownerCopy.id}/copy.txt`, { headers: { cookie: gastCookie } })).status
  ], [200, 200, true, true, 404, 404]);
  is('owner cannot attach member file id in owner chat', !!(await ask({ send: { id: randomBytes(6).toString('hex'), chat: chat.id, text: 'steal', files: [memberFile] } })).refused, true);
  is('member is refused ag-ui capabilities over http', (await fetch(`${base}/ag-ui/capabilities`, { headers: { cookie: gastCookie } })).status, 403);
  const fileSendRefused = await guest.ask({ send: { id: randomBytes(6).toString('hex'), chat: gastChat.id, text: 'ownerbestand', files: [ownerFile] } });
  is('member cannot send owner file id', !!fileSendRefused.refused, true);
  const fileFrom = guest.ev.length;
  is('member sends own attachment in own chat', await guest.ask({ send: { id: randomBytes(6).toString('hex'), chat: gastChat.id, text: 'bijlage memberonlysecret99', files: [memberFile] } }), 'done');
  await guest.until(() => guest.ev.slice(fileFrom).find((e) => e.message?.chat === gastChat.id && e.message.author?.agent && e.message.state !== 'working')?.message);
  is('owner search does not leak private member chat messages', (await ask({ search: { text: 'memberonlysecret99' } })).found.length, 0);
  const inboxName = `${memberFile.id.slice(0, 8)}-note.txt`;
  const memberInbox = join(root, 'data', 'members', gm.id, 'agents', memberAgent.id, 'inbox', inboxName);
  const ownerInbox = join(root, 'data', 'agents', memberAgent.id, 'inbox', inboxName);
  is('member attachment goes only to the member workspace inbox', [existsSync(memberInbox), existsSync(ownerInbox)], [true, false]);

  // Member can change its own password; all other sessions of that member stop.
  const laptopLogin = await fetch(`${base}/api/login`, { method: 'POST', headers: { 'content-type': 'application/json', 'x-forwarded-for': '10.2.0.3' }, body: JSON.stringify({ name: 'Gast', password: 'guest password long', device: 'GastLaptop' }) });
  const laptopCookie = laptopLogin.headers.get('set-cookie').split(';')[0];
  is('member login works and laptop session starts', [laptopLogin.status, (await fetch(`${base}/api/hello`, { headers: { cookie: laptopCookie } }).then((r) => r.json())).signed_in], [200, true]);
  is('member wrong current password is refused', !!(await guest.ask({ password: { old: 'wrong password x', new: 'new guest password long' } })).refused, true);
  is('member changes own password', await guest.ask({ password: { old: 'guest password long', new: 'new guest password long' } }), 'done');
  is('member password change revokes other member sessions and keeps current', [(await fetch(`${base}/api/hello`, { headers: { cookie: laptopCookie } }).then((r) => r.json())).signed_in, (await fetch(`${base}/api/hello`, { headers: { cookie: gastCookie } }).then((r) => r.json())).signed_in], [false, true]);
  is('member old password stops and new password works', [(await fetch(`${base}/api/login`, { method: 'POST', headers: { 'content-type': 'application/json', 'x-forwarded-for': '10.2.0.4' }, body: JSON.stringify({ name: 'Gast', password: 'guest password long', device: 'GastLaptop' }) })).status, (await fetch(`${base}/api/login`, { method: 'POST', headers: { 'content-type': 'application/json', 'x-forwarded-for': '10.2.0.5' }, body: JSON.stringify({ name: 'Gast', password: 'new guest password long', device: 'GastLaptop' }) })).status], [401, 200]);
  is('member password audit and logs contain no passwords', [log.includes('new guest password long'), log.includes('guest password long'), JSON.stringify(await ask({ audit: { query: 'member.password', action: '', before: null, limit: 20 } })).includes('new guest password long')], [false, false, false]);

  // Revocation closes the old connection with a server boundary code; no events after it.
  let memberSlowFrom = guest.ev.length;
  await guest.ask({ send: { id: randomBytes(6).toString('hex'), chat: gastChat.id, text: 'slow', files: [] } });
  await guest.until(() => guest.ev.slice(memberSlowFrom).some((e) => e.part?.chat === gastChat.id || e.message?.chat === gastChat.id));
  const closePromise = new Promise((resolve) => guest.w.addEventListener('close', (e) => resolve({ code: e.code, clean: e.wasClean }), { once: true }));
  await ask({ save_member: { id: gm.id, name: 'Gast', role: 'member', active: true, allowed_agents: [] } });
  const closedInfo = await Promise.race([closePromise, wait(3000).then(() => { throw new Error('member socket did not close after revoke'); })]);
  const closeBoundary = guest.ev.length;
  await wait(250);
  const afterBoundary = guest.ev.slice(closeBoundary).filter((e) => e.part?.chat === gastChat.id || e.message?.chat === gastChat.id || e.working?.chat === gastChat.id || e.question?.chat === gastChat.id);
  is('revoked member connection closes with server boundary code 1008', [closedInfo.code, closedInfo.clean, guest.w.readyState], [1008, true, 3]);
  is('revoked member receives no live events after the close boundary', afterBoundary, []);
  const guestAfter = await memberCookie(gastCookie);
  const gsAfter = (await guestAfter.ask('start')).start;
  is('revoked member loses agent and chat access on the next socket', [gsAfter.agents.length, gsAfter.chats.length, !!(await guestAfter.ask({ messages: { chat: gastChat.id } })).refused, !!(await guestAfter.ask({ send: { id: randomBytes(6).toString('hex'), chat: gastChat.id, text: 'x', files: [] } })).refused], [0, 0, true, true]);
  is('revoked member can no longer download its attachment or upload to old chat', [(await fetch(`${base}/files/${memberFile.id}/note.txt`, { headers: { cookie: gastCookie } })).status, (await fetch(`${base}/files?name=again.txt&chat=${gastChat.id}`, { method: 'POST', headers: { cookie: gastCookie }, body: 'x' })).status], [404, 403]);
  guestAfter.w.close();
  is('member is still refused skill import over http', (await fetch(`${base}/skills/import?kind=md`, { method: 'POST', headers: { cookie: gastCookie }, body: 'x' })).status, 403);

  const viewerInv = (await ask({ create_invite: { label: 'Kijker', role: 'viewer', hours: 2, max_uses: 2 } })).invite_made;
  const vjoin = await fetch(`${base}/api/join`, { method: 'POST', headers: { 'content-type': 'application/json', 'x-forwarded-for': '10.2.0.6' }, body: JSON.stringify({ code: viewerInv.code, name: 'Kijker', password: 'viewer password long', device: 'Kijk' }) });
  const viewerCookie = vjoin.headers.get('set-cookie').split(';')[0];
  const viewer = await memberCookie(viewerCookie);
  let vs = (await viewer.ask('start')).start;
  await ask({ save_member: { id: vs.member.id, name: 'Kijker', role: 'viewer', active: true, allowed_agents: [memberAgent.id] } });
  vs = (await viewer.ask('start')).start;
  const viewChat = vs.chats[0];
  const va = vs.agents[0];
  is('viewer Start returns only public agent fields', [Object.keys(va).sort(), 'instructions' in va, 'options' in va, 'brain' in va, 'account' in va, 'sudo_mode' in va, vs.owner, vs.brains.length, vs.routines.length, vs.skills.length], [['accessory', 'at', 'color', 'figure', 'glow', 'hat', 'id', 'name', 'role'], false, false, false, false, false, '', 0, 0, 0]);
  is('viewer is strictly read-only including Stop and Decide', [await viewer.ask({ send: { id: randomBytes(6).toString('hex'), chat: viewChat.id, text: 'nee', files: [] } }), await viewer.ask({ stop: { chat: viewChat.id } }), await viewer.ask({ decide: { question: 'none', choice: null, lang: 'en' } }), await viewer.ask({ set_notify_text: { on: true } })], [{ refused: { other: 'not allowed for this member' } }, { refused: { other: 'not allowed for this member' } }, { refused: { other: 'not allowed for this member' } }, { refused: { other: 'not allowed for this member' } }]);
  is('viewer can read own chat', [!!(await viewer.ask({ messages: { chat: viewChat.id } })).messages], [true]);
  is('viewer cannot upload or download another member attachment', [(await fetch(`${base}/files?name=v.txt&chat=${viewChat.id}`, { method: 'POST', headers: { cookie: viewerCookie }, body: 'x' })).status, (await fetch(`${base}/files/${memberFile.id}/note.txt`, { headers: { cookie: viewerCookie } })).status], [403, 404]);
  // Role change is a server boundary too: the old viewer socket closes and reconnects with the new role.
  const viewerClosed = new Promise((resolve) => viewer.w.addEventListener('close', (e) => resolve({ code: e.code, clean: e.wasClean }), { once: true }));
  await ask({ save_member: { id: vs.member.id, name: 'Kijker', role: 'member', active: true, allowed_agents: [memberAgent.id] } });
  const viewerCloseInfo = await Promise.race([viewerClosed, wait(3000).then(() => { throw new Error('viewer socket did not close after role change'); })]);
  is('role change closes the old member socket with code 1008', [viewerCloseInfo.code, viewerCloseInfo.clean], [1008, true]);
  const viewerAgain = await memberCookie(viewerCookie);
  const vsAgain = (await viewerAgain.ask('start')).start;
  is('role change reconnects with the new member role', [vsAgain.member.role, vsAgain.chats.length], ['member', 1]);
  viewerAgain.w.close();
  const revoked = (await ask({ create_invite: { label: 'Weg', role: 'member', hours: 2, max_uses: 1 } })).invite_made;
  await ask({ revoke_invite: { id: revoked.invite.id } });
  is('revoked invite cannot be redeemed', (await fetch(`${base}/api/join`, { method: 'POST', headers: { 'content-type': 'application/json', 'x-forwarded-for': '10.2.0.7' }, body: JSON.stringify({ code: revoked.code, name: 'Weg', password: 'revoked password long', device: 'Weg' }) })).status, 401);
  is('deleting a member needs confirmation', !!(await ask({ delete_member: { id: gm.id, confirm: false } })).refused, true);
  await ask({ delete_member: { id: gm.id, confirm: true } });
  is('deleted member session is invalid and removed from members list', [(await fetch(`${base}/api/hello`, { headers: { cookie: gastCookie } }).then((r) => r.json())).signed_in, (await ask('members')).members.some((m) => m.id === gm.id)], [false, false]);
  is('deleted member attachment and workspace are cleaned', [existsSync(`${root}/data/files/${memberFile.id}`), existsSync(join(root, 'data', 'members', gm.id))], [false, false]);
  await ask({ delete_member: { id: vs.member.id, confirm: true } });
  guest.w.close(); viewer.w.close();

  // Round 2: notification validation, audit breadth and update errors.
  const prefs2 = { ...s.preferences };
  prefs2.notifications.away_after_seconds = 0;
  prefs2.notifications.proactivity = false;
  prefs2.notifications.exceptions = [{ target: 'server', mute: true }];
  s = (await ask({ save_preferences: prefs2 })).settings;
  is('notification filters accept zero away delay and proactive category', [s.preferences.notifications.away_after_seconds, s.preferences.notifications.proactivity], [0, false]);
  prefs2.notifications.exceptions = [{ target: 'bogus:1', mute: true }];
  is('invalid notification exception is refused', !!(await ask({ save_preferences: prefs2 })).refused, true);
  updateFail = true;
  s = (await ask('check_updates')).settings;
  is('failed update check is reported honestly', [s.updates.update_available, s.updates.check_error.includes('500')], [false, true]);
  const allAudit = (await ask({ audit: { query: '', action: '', before: null, limit: 200 } })).audit.entries;
  const actions = new Set(allAudit.map((e) => e.action));
  is('audit covers settings, storage, providers, updates, pros, memory and members', ['agent.create', 'storage.cleanup', 'provider.check', 'updates.check', 'updates.check_failed', 'proactivity.run', 'memory.review_request', 'member.save', 'member.join', 'member.delete', 'member.password', 'vault.totp', 'invite.use'].every((a) => actions.has(a)), true);
  is('audit never contains vault secrets, TOTP codes or password hashes', [JSON.stringify(allAudit).includes(secret1), JSON.stringify(allAudit).includes(secret2), JSON.stringify(allAudit).includes(totpSecret), JSON.stringify(allAudit).includes(totp.code), JSON.stringify(allAudit).includes('$argon2'), JSON.stringify(allAudit).includes('new guest password long')], [false, false, false, false, false, false]);
  ws.close();
} catch (e) {
  wrong.push('exception: ' + (e.stack || e));
} finally {
  server.kill('SIGTERM');
  updServer.closeAllConnections?.(); updServer.close();
  await wait(300);
  rmSync(root, { recursive: true, force: true });
}
if (wrong.length) { console.log(wrong.join('\n')); console.log(`${good} good, ${wrong.length} wrong`); console.log(log.slice(-1000)); process.exit(1); }
console.log(`${good} good, 0 wrong`);
