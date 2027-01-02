// Member-safe fake ACP brain for isolated tests: no shell, no file access, no real network.
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { randomUUID } from 'node:crypto';

let next = 1;
const sessions = new Map();
const say = (m) => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', ...m }) + '\n');
const wait = (ms) => new Promise((r) => setTimeout(r, ms));

function mcpTool(server, name, args) {
  return new Promise((resolve, reject) => {
    const p = spawn(server.command, server.args, { env: { ...process.env, ...Object.fromEntries(server.env.map((e) => [e.name, e.value])) }, stdio: ['pipe', 'pipe', 'inherit'] });
    const lines = createInterface({ input: p.stdout });
    let buffer = '';
    const answers = [];
    let waiter = null;
    lines.on('line', (line) => {
      const m = JSON.parse(line);
      if (waiter) { const w = waiter; waiter = null; w(m.result); } else answers.push(m.result);
    });
    const ask = (id, method, params) => new Promise((res, rej) => {
      const line = JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n';
      p.stdin.write(line);
      if (answers.length) return res(answers.shift());
      waiter = res;
      setTimeout(() => rej(new Error('timeout')), 5000);
    });
    (async () => {
      try {
        await ask(1, 'initialize', { protocolVersion: '2025-06-18' });
        const list = await ask(2, 'tools/list', {});
        const done = await ask(3, 'tools/call', { name, arguments: args });
        p.stdin.end();
        resolve({ count: list.tools.length, text: done.content[0].text, wrong: done.isError });
      } catch (e) { p.kill(); reject(e); }
    })();
  });
}

const methods = {
  initialize: () => ({
    protocolVersion: 1,
    agentCapabilities: {
      loadSession: false,
      promptCapabilities: { image: false },
      sessionCapabilities: { resume: {}, systemPrompt: {} },
    },
  }),
  'session/new': (p) => {
    const id = randomUUID();
    const system = (p.systemPrompt?.content ?? []).map((c) => c.text ?? '').join('');
    sessions.set(id, { id, system, cwd: p.cwd ?? '', mcp: p.mcpServers?.[0], stopped: false });
    return { sessionId: id, configOptions: [] };
  },
  'session/resume': (p) => {
    const old = sessions.get(p.sessionId);
    const system = (p.systemPrompt?.content ?? []).map((c) => c.text ?? '').join('');
    sessions.set(p.sessionId, { id: p.sessionId, system: system || old?.system || '', cwd: p.cwd ?? old?.cwd ?? '', mcp: p.mcpServers?.[0] ?? old?.mcp, stopped: false });
    return { configOptions: [] };
  },
  'session/prompt': async (p) => {
    const s = sessions.get(p.sessionId);
    if (!s) throw { code: -32602, message: 'no session' };
    s.stopped = false;
    const update = (u) => say({ method: 'session/update', params: { sessionId: s.id, update: u } });
    const write = (t, id = 'm1') => update({ sessionUpdate: 'agent_message_chunk', messageId: id, content: { type: 'text', text: t } });
    const text = (p.prompt ?? []).filter((b) => b.type === 'text').map((b) => b.text ?? '').join('\n');
    const last = text.trim().split('\n').filter((l) => !l.startsWith('(file:')).pop() ?? '';
    if (last.includes('context')) {
      write(JSON.stringify({ text, system: s.system, cwd: s.cwd }));
      return { stopReason: 'end_turn' };
    }
    const call = last.match(/^tool (\w+) (\{.*\})$/);
    if (call) {
      if (!s.mcp) { write('wrong (0): no tools'); return { stopReason: 'end_turn' }; }
      const r = await mcpTool(s.mcp, call[1], JSON.parse(call[2]));
      write(`${r.wrong ? 'wrong' : 'right'} (${r.count}): ${r.text}`);
      return { stopReason: 'end_turn' };
    }
    if (last.includes('slow')) {
      for (let i = 0; i < 200 && !s.stopped; i++) { write(`word${i} `); await wait(25); }
      return { stopReason: s.stopped ? 'cancelled' : 'end_turn' };
    }
    for (const w of `You said: ${last}`.split(/(?<= )/)) { write(w); await wait(3); }
    return { stopReason: 'end_turn' };
  },
  'session/cancel': (p) => { const s = sessions.get(p.sessionId); if (s) s.stopped = true; return null; },
};

createInterface({ input: process.stdin }).on('line', async (line) => {
  let m;
  try { m = JSON.parse(line); } catch { return; }
  if (!m.method) return;
  if (!('id' in m)) { methods[m.method]?.(m.params ?? {}); return; }
  try {
    const fn = methods[m.method];
    if (!fn) throw { code: -32601, message: 'Method not found' };
    const result = await fn(m.params ?? {});
    say({ id: m.id, result });
  } catch (e) {
    say({ id: m.id, error: { code: e.code ?? -32000, message: e.message ?? String(e) } });
  }
});
