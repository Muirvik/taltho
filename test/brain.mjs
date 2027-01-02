// A brain that costs nothing and always does the same. It speaks ACP like the real ones.
// What it does depends on the words in the last message.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { randomUUID } from 'node:crypto';

const kept = `${process.env.HOME || process.env.USERPROFILE || '.'}/fake`;
mkdirSync(kept, { recursive: true });
const flags = new Set((process.env.FAKE ?? '').split(','));
const say = (m) => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', ...m }) + '\n');
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const open = new Map();
const asked = new Map();
let next = 1;

const options = (s) => [
  { id: 'model', name: 'Model', category: 'model', type: 'select', currentValue: s.model, options: [{ value: 'small', name: 'Small' }, { value: 'large', name: 'Large' }] },
  ...(s.model === 'large' ? [{ id: 'effort', name: 'Effort', category: 'thought_level', type: 'select', currentValue: s.effort ?? 'low', options: ['low', 'high'].map((v) => ({ value: v, name: v })) }] : []),
];
const save = (s) => writeFileSync(`${kept}/${s.id}.json`, JSON.stringify({ id: s.id, model: s.model, effort: s.effort, heard: s.heard, cost: s.cost }));

async function tool(server, name, args) {
  const env = Object.fromEntries(server.env.map((e) => [e.name, e.value]));
  const p = spawn(server.command, server.args, { env: { ...process.env, ...env }, stdio: ['pipe', 'pipe', 'inherit'] });
  const lines = createInterface({ input: p.stdout })[Symbol.asyncIterator]();
  const ask = async (id, method, params) => {
    p.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n');
    return JSON.parse((await lines.next()).value).result;
  };
  await ask(1, 'initialize', { protocolVersion: '2025-06-18' });
  const list = await ask(2, 'tools/list', {});
  const done = await ask(3, 'tools/call', { name, arguments: args });
  p.stdin.end();
  return { count: list.tools.length, text: done.content[0].text, wrong: done.isError };
}

// With the flag `pool` it has limits, costs and a command to make a chat smaller.
const loginPath = () => process.env.CODEX_HOME ? `${process.env.CODEX_HOME}/auth.json` : process.env.CLAUDE_CONFIG_DIR ? `${process.env.CLAUDE_CONFIG_DIR}/.credentials.json` : '';
const loginText = () => (loginPath() && existsSync(loginPath()) ? readFileSync(loginPath(), 'utf8') : process.env.QWEN_TOKEN_PLAN_API_KEY ?? '');
const inHours = (h) => new Date(Date.now() + h * 3600_000).toISOString();
let suggests = false;

async function poolPrompt(s, text, last, update, write) {
  const login = loginText();
  // Slow enough for a person to add something meanwhile.
  const slow = last.match(/tired-(\w+)/)?.[1];
  if (slow) await wait(600);
  const spent = slow ?? last.match(/spent-(\w+)/)?.[1];
  if (spent && login.includes(spent)) throw { code: -32003, message: 'Plan limit reached', data: { poolId: 'plan', meterId: 'five_hour', resetsAt: inHours(1) } };
  const worded = last.match(/worded-(\w+)/)?.[1];
  if (worded && login.includes(worded)) throw { code: -32603, message: 'You have hit your usage limit. Try again in 2 hours.' };
  // Antigravity says it in an ordinary answer, Claude says it in an answer and as the problem.
  const plain = last.match(/plainly-(\w+)/)?.[1];
  if (plain && login.includes(plain)) { write('\n⚠ Individual quota reached. Please upgrade your subscription. Resets in 2h0m0s.\n'); return 'end_turn'; }
  const twice = last.match(/twice-(\w+)/)?.[1];
  if (twice && login.includes(twice)) { write("You've hit your weekly limit · resets 7am (UTC)"); throw { code: -32003, message: "You've hit your weekly limit · resets 7am (UTC)", data: { resetsAt: inHours(1) } }; }
  if (last.startsWith('/compact')) { s.used = 900; update({ sessionUpdate: 'usage_update', used: s.used, size: 200000 }); writeFileSync(`${kept}/compacted`, s.id); return 'end_turn'; }
  if (text.includes('<conversation>')) { write('"Ga door met stap twee"'); return 'end_turn'; }
  if (last.includes('half-')) { write('first words '); await wait(50); throw { code: -32003, message: 'Plan limit reached', data: { resetsAt: inHours(1) } }; }
  s.used = Number(last.match(/used-(\d+)/)?.[1] ?? s.used ?? 1000);
  s.cost = (s.cost ?? 0) + 0.25;
  save(s);
  update({ sessionUpdate: 'usage_update', used: s.used, size: 200000, cost: { amount: s.cost, currency: 'USD' } });
  if (last.includes('whoami')) {
    // Only the word, since Smidvi removes the whole login from an answer. A renewal that arrives late must never land with another account.
    if (loginPath()) writeFileSync(loginPath(), login.replace('"renewed":0', '"renewed":1'));
    if (last.includes('linger')) await wait(700);
    write(JSON.stringify({ login: loginText().match(/alfa|bravo|charlie/)?.[0] ?? '', folder: loginPath(), heard: s.heard.length, text, env: process.env.EXTRA_WORD ?? '', ttl: process.env.CLAUDE_CODE_PROMPT_CACHE_TTL ?? '', config: process.env.CODEX_CONFIG ?? '' }));
  } else write(`You said: ${last}`);
  if (suggests) setTimeout(() => update({ sessionUpdate: 'prompt_suggestions_update', suggestions: [{ prompt: [{ type: 'text', text: 'Maak er een tabel van' }] }] }), 100);
  return 'end_turn';
}

async function prompt(s, blocks) {
  const text = blocks.filter((b) => b.type === 'text').map((b) => b.text).join('\n');
  const last = text.trim().split('\n').filter((l) => !l.startsWith('(file:')).pop();
  s.heard.push(text);
  save(s);
  const update = (u) => say({ method: 'session/update', params: { sessionId: s.id, update: u } });
  const write = (t, id = 'm1') => update({ sessionUpdate: 'agent_message_chunk', messageId: id, content: { type: 'text', text: t } });
  s.stopped = false;
  if (flags.has('pool')) return poolPrompt(s, text, last, update, write);
  if (text.includes('echo all')) { write(text); return 'end_turn'; }
  if (last.includes('chart-demo')) {
    write('## Verkoop\n\n```chart\ntype: bar\ntitle: Webwinkel vs winkel\nlabels: Q1, Q2, Q3\nseries: Web: 41200, 43900, 49350\nseries: Winkel: 30000, 31000, 32500\n```\n\n```chart\ntype: line\ntitle: Groei\nlabels: Jan, Feb, Mar, Apr\nseries: Bezoekers: 120, 180, 150, 240\n```\n\n```chart\ntype: area\ntitle: Omzet\nlabels: Jan, Feb, Mar\nseries: Omzet: 10, 18, 26\n```\n\n```chart\ntype: pie\ntitle: Verdeling\nlabels: Web, Winkel, Marktplaats\nseries: Aandeel: 55, 30, 15\n```\n\n```chart\ntype: steps\ntitle: Aanvraag\nsteps: Aanvraag -> Controleren -> Goedkeuren -> Verzenden\n```\n\n```chart\ntype: bar\nlabels: alleen een label\n```\n');
    return 'end_turn';
  }
  if (last.startsWith('run ')) {
    const r = process.platform === 'win32'
      ? spawnSync('cmd.exe', ['/d', '/s', '/c', last.slice(4)], { encoding: 'utf8', timeout: 10000, maxBuffer: 1 << 20 })
      : spawnSync('/bin/sh', ['-c', last.slice(4)], { encoding: 'utf8', timeout: 10000, maxBuffer: 1 << 20 });
    write(JSON.stringify({ status: r.status, signal: r.signal, stdout: r.stdout ?? '', stderr: r.stderr ?? '', error: r.error?.message ?? '' }));
    return 'end_turn';
  }
  if (last.includes('endless')) for (;;) { write('x'.repeat(100000)); await wait(2); }
  if (last.includes('large-outage') && s.model === 'large') process.exit(3);
  if (last.includes('crash')) process.exit(3);
  if (last.includes('login')) throw { code: -32000, message: 'Authentication required' };
  if (last.includes('stubborn')) { write('no'); await wait(60000); return 'end_turn'; }
  if (last.includes('empty')) return 'end_turn';
  if (last.includes('slow')) {
    for (let i = 0; i < 200 && !s.stopped; i++) { write(`word${i} `); await wait(50); }
    return s.stopped ? 'cancelled' : 'end_turn';
  }
  if (last.includes('fast')) {
    const n = 5000;
    for (let i = 0; i < n; i++) write(`é${i} `);
    return 'end_turn';
  }
  if (last.includes('show')) { // a bit of everything, to look at
    const think = 'Eerst kijk ik welke bestanden er zijn, daarna vergelijk ik de cijfers. ';
    for (const w of think.split(/(?<= )/)) { update({ sessionUpdate: 'agent_thought_chunk', content: { type: 'text', text: w } }); await wait(40); }
    for (const [id, title, out] of [['a', 'ls -la /home/apps/smidvi', 'Cargo.toml\nserver\nshared\nweb'], ['b', 'grep -rn "kwartaal" --include=*.csv . | sort | uniq -c', 'cijfers.csv:1: kwartaal,omzet'], ['c', 'curl https://voorbeeld.invalid', 'Could not resolve host']]) {
      update({ sessionUpdate: 'tool_call', toolCallId: s.heard.length + id, title, kind: 'execute', status: 'in_progress', rawInput: { command: title } });
      await wait(500);
      update({ sessionUpdate: 'tool_call_update', toolCallId: s.heard.length + id, status: id === 'c' ? 'failed' : 'completed', content: [{ type: 'content', content: { type: 'text', text: out } }] });
    }
    update({ sessionUpdate: 'plan', entries: [{ content: 'Cijfers inlezen', status: 'completed' }, { content: 'Kwartalen vergelijken', status: 'in_progress' }, { content: 'Samenvatting schrijven', status: 'pending' }] });
    const md = 'De omzet steeg in het derde kwartaal met **12,4%**. Dat komt vooral door [de webshop](https://voorbeeld.invalid).\n\n## Per kwartaal\n\n| Kwartaal | Omzet | Verschil |\n|---|---:|---:|\n| Q1 | € 41.200 | |\n| Q2 | € 43.900 | +6,6% |\n| Q3 | € 49.350 | +12,4% |\n\nWat opvalt:\n\n- De webshop groeit sneller dan de winkel.\n- Retouren bleven gelijk, dankzij `size-check`.\n  - Alleen in juli iets hoger.\n1. Controleer de cijfers van september.\n2. Stuur ze daarna door.\n\n```python\ndef verschil(oud, nieuw):\n    return (nieuw - oud) / oud * 100  # in procenten, met een lange uitleg die ver buiten beeld loopt op een telefoon\n```\n\n> Bron: `cijfers.csv`, bijgewerkt op 1 oktober.\n';
    for (const w of md.split(/(?<= )/)) { if (s.stopped) return 'cancelled'; write(w); await wait(12); }
    return 'end_turn';
  }
  if (last.includes('permission-json')) {
    update({ sessionUpdate: 'tool_call', toolCallId: 'p2', title: 'write notes', kind: 'edit', status: 'pending', rawInput: { path: 'notes.txt', contents: 'hello' } });
    const id = next++;
    const answer = await new Promise((r) => { asked.set(id, r); say({ id, method: 'session/request_permission', params: { sessionId: s.id, toolCall: { toolCallId: 'p2' }, options: [{ optionId: 'yes', name: 'Allow', kind: 'allow_once' }, { optionId: 'no', name: 'Reject', kind: 'reject_once' }] } }); });
    if (answer.outcome.outcome === 'cancelled') return 'cancelled';
    update({ sessionUpdate: 'tool_call_update', toolCallId: 'p2', status: answer.outcome.optionId === 'yes' ? 'completed' : 'failed' });
    write(`chosen: ${answer.outcome.optionId}`);
    return 'end_turn';
  }
  if (last.includes('permission')) {
    update({ sessionUpdate: 'tool_call', toolCallId: 'p1', title: 'rm -rf build', kind: 'execute', status: 'pending', rawInput: { command: 'rm -rf build' } });
    const id = next++;
    const answer = await new Promise((r) => { asked.set(id, r); say({ id, method: 'session/request_permission', params: { sessionId: s.id, toolCall: { toolCallId: 'p1' }, options: [{ optionId: 'yes', name: 'Allow', kind: 'allow_once' }, { optionId: 'no', name: 'Reject', kind: 'reject_once' }] } }); });
    if (answer.outcome.outcome === 'cancelled') return 'cancelled';
    update({ sessionUpdate: 'tool_call_update', toolCallId: 'p1', status: answer.outcome.optionId === 'yes' ? 'completed' : 'failed' });
    write(`chosen: ${answer.outcome.optionId}`);
    return 'end_turn';
  }
  const call = last.match(/tool (\w+) (\{.*\})/);
  if (call) {
    const r = await tool(s.mcp[0], call[1], JSON.parse(call[2]));
    write(`${r.wrong ? 'wrong' : 'right'} (${r.count}): ${r.text}`);
    return 'end_turn';
  }
  if (last.includes('context')) { write(JSON.stringify({ text, system: s.system, blocks: blocks.slice(1), heard: s.heard.length, model: s.model, effort: s.effort, cwd: s.cwd })); return 'end_turn'; }
  update({ sessionUpdate: 'agent_thought_chunk', content: { type: 'text', text: 'Thinking' } });
  const name = last.match(/call (\S+)/)?.[1];
  for (const w of `You said: ${last}${name ? ` @${name}` : ''}`.split(/(?<= )/)) { write(w); await wait(5); }
  return 'end_turn';
}

const can = {
  ...(flags.has('pool') ? { quota: {} } : {}),
  loadSession: !flags.has('forgetful'),
  promptCapabilities: { image: true },
  sessionCapabilities: { ...(flags.has('load') || flags.has('forgetful') ? {} : { resume: {} }), ...(flags.has('load') ? {} : { systemPrompt: {} }) },
};
const ask = {
  initialize: (p) => { suggests = p.clientCapabilities?.session?.promptSuggestions != null; return { protocolVersion: 1, agentCapabilities: can }; },
  'quota/status': () => {
    if (!flags.has('pool')) throw { code: -32601, message: 'Method not found' };
    const used = Number(loginText().match(/use(\d+)/)?.[1] ?? 10);
    return { pools: [{ poolId: 'plan', label: 'Plan usage', meters: [{ meterId: 'five_hour', label: '5-hour limit', usedPercent: used, window: 'PT5H', resetsAt: inHours(2), status: used >= 100 ? 'exceeded' : 'ok' }, { meterId: 'seven_day', label: 'Weekly limit', usedPercent: 20, window: 'P7D', resetsAt: inHours(90), status: 'ok' }] }] };
  },
  'session/new': (p) => {
    if (flags.has('probe_secret') && (p.mcpServers ?? []).length === 0) {
      const token = process.env.QWEN_TOKEN_PLAN_API_KEY;
      if (!token) throw { code: -32000, message: 'Authentication required' };
      throw { code: -32001, message: `provider reflected credential ${token}` };
    }
    // Like Qwen and Codex: no conversation, so no models, before there is a login.
    if (flags.has('needs_account')) {
      // Simulate renewal only for the disposable login created by this suite.
      const root = process.env.FAKE_AGENT_ROOT;
      const at = process.env.CODEX_HOME && `${process.env.CODEX_HOME}/auth.json`;
      const local = root && at && at.startsWith(root + '/') && existsSync(at)
        && realpathSync(at).startsWith(realpathSync(root) + '/');
      const login = local ? readFileSync(at, 'utf8') : '';
      if (!process.env.QWEN_TOKEN_PLAN_API_KEY && !login) throw { code: -32000, message: 'Authentication required' };
      if (login.startsWith('{"token":"codex-')) writeFileSync(at, login.replace('codex-', 'renewed-codex-'));
    }
    const s = { id: randomUUID(), model: 'small', heard: [], mcp: p.mcpServers, cwd: p.cwd, system: p.systemPrompt?.content[0].text };
    open.set(s.id, s);
    save(s);
    if (flags.has('pool')) setTimeout(() => say({ method: 'session/update', params: { sessionId: s.id, update: { sessionUpdate: 'available_commands_update', availableCommands: [{ name: 'compact', description: 'Smaller' }] } } }), 5);
    return { sessionId: s.id, configOptions: options(s) };
  },
  'session/resume': (p) => again(p),
  'session/load': (p) => {
    const r = again(p);
    // The replay of the old conversation is not news.
    for (let i = 0; i < 3000; i++) say({ method: 'session/update', params: { sessionId: p.sessionId, update: { sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: 'OLD' } } } });
    return r;
  },
  'session/set_config_option': (p) => { const s = open.get(p.sessionId); s[p.configId] = p.value; save(s); return { configOptions: options(s) }; },
  'session/prompt': async (p) => ({ stopReason: await prompt(open.get(p.sessionId), p.prompt) }),
};
function again(p) {
  if (flags.has('resume_secret')) {
    throw { code: -32002, message: `provider reflected credential ${process.env.QWEN_TOKEN_PLAN_API_KEY}` };
  }
  const path = `${kept}/${p.sessionId}.json`;
  if (!existsSync(path)) throw { code: -32002, message: 'Resource not found' };
  const s = { ...JSON.parse(readFileSync(path)), mcp: p.mcpServers, cwd: p.cwd, system: p.systemPrompt?.content[0].text };
  open.set(s.id, s);
  return { configOptions: options(s) };
}

createInterface({ input: process.stdin }).on('line', async (line) => {
  const m = JSON.parse(line);
  if (!m.method) return asked.get(m.id)?.(m.result);
  if (m.method === 'session/cancel') { const s = open.get(m.params.sessionId); if (s) s.stopped = true; return; }
  if (!('id' in m)) return;
  try {
    if (!ask[m.method]) throw { code: -32601, message: 'Method not found' };
    say({ id: m.id, result: await ask[m.method](m.params) });
  } catch (e) {
    say({ id: m.id, error: { code: e.code ?? -32603, message: e.message, ...(e.data ? { data: e.data } : {}) } });
  }
}).on('close', () => process.exit(0));
