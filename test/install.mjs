// Plays both composed installations from empty storage until an agent answers.
// Uses its own tag, project names, volumes and ports; removes all of them afterwards.
import { execSync, spawnSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, readFileSync, rmSync, mkdirSync, copyFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { randomBytes } from 'node:crypto';

const runId = randomBytes(10).toString('hex');
const projectPrefix = `smidvi-qa-install-${runId}`;
const fullProject = `${projectPrefix}-full`;
const shieldedProject = `${projectPrefix}-shielded`;
const tag = `test-${process.env.SMIDVI_TEST_TAG || 'install'}-${runId}`;
const root = mkdtempSync(`${tmpdir()}/smidvi-install-`);
const env = { ...process.env, SMIDVI_TAG: tag };
const ids = (cmd) => spawnSync('sh', ['-c', cmd], { encoding: 'utf8' }).stdout.split(/\s+/).filter(Boolean);
const sh = (cmd, more = {}) => execSync(cmd, { stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8', env, ...more }).trim();
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const freePort = () => new Promise((resolve) => {
  const s = createServer();
  s.listen(0, '127.0.0.1', () => { const p = s.address().port; s.close(() => resolve(p)); });
});
let good = 0;
const wrong = [];
const is = (what, a, b = true) => { JSON.stringify(a) === JSON.stringify(b) ? good++ : wrong.push(`${what}: ${JSON.stringify(a)?.slice(0, 400)} instead of ${JSON.stringify(b)}`); };

function brainConfig(mode) {
  const boxes = mode === 'shielded' ? '\n[boxes]\nsocket = "/boxes/boxes.sock"\n' : '';
  return `listen = "0.0.0.0:8790"
data = "/data"
web = "/srv/web"
zone = "Europe/Amsterdam"
trusted_proxy = "127.0.0.1"
max_upload_mb = 8

[rights]
mode = "${mode}"
${boxes}
[work]
most = 2
idle_minutes = 5
silent_minutes = 5
hops = 2

[[brain]]
id = "plain"
name = "Plain"
command = "/usr/local/bin/node"
args = ["/opt/test-brain.mjs"]
`;
}

function override(mode) {
  const brain = readFileSync('test/brain.mjs', 'utf8').replaceAll('$', () => '$$').split('\n').map((l) => `      ${l}`).join('\n');
  return `services:
  smidvi:
    configs:
      - source: smidvi-config
        target: /etc/smidvi/smidvi.toml
      - source: test-brain
        target: /opt/test-brain.mjs
configs:
  smidvi-config:
    content: |
${brainConfig(mode).split('\n').map((l) => `      ${l}`).join('\n')}
  test-brain:
    content: |
${brain}
`;
}

async function stack(mode, project, port) {
  const file = `deploy/compose.${mode}.yml`;
  const over = `${root}/${mode}.yml`;
  writeFileSync(over, override(mode));
  const comp = `docker compose -f ${file} -f ${over} -p ${project}`;
  const dockerGid = sh(`stat -c %g /var/run/docker.sock`);
  const cenv = { ...env, SMIDVI_PROJECT: project, SMIDVI_PORT: String(port), DOCKER_GID: dockerGid };
  const tStart = Date.now();
  sh(`${comp} up -d`, { env: cenv });
  let up = false;
  for (let i = 0; i < 100; i++) {
    const r = await fetch(`http://127.0.0.1:${port}/health`).then((x) => x.ok, () => false);
    if (r) { up = true; break; }
    await wait(150);
  }
  is(`${mode}: starts from empty storage`, up, true);
  const startupMs = Date.now() - tStart;
  const logs = sh(`${comp} logs --no-color smidvi`, { env: cenv });
  const code = sh(`${comp} exec -T smidvi cat /data/setup-code`, { env: cenv });
  is(`${mode}: setup code stays out of logs`, code.length === 16 && !logs.includes(code));
  const base = `http://127.0.0.1:${port}`;
  const setup = await fetch(`${base}/api/setup`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code, name: 'Test', password: 'long enough', mode }) });
  is(`${mode}: setup works`, setup.status, 200);
  const cookie = setup.headers.get('set-cookie').split(';')[0];
  const ws = new WebSocket(`${base.replace('http', 'ws')}/ws`, { headers: { cookie } });
  await new Promise((resolve, reject) => { ws.addEventListener('open', resolve); ws.addEventListener('error', reject); });
  let next = 1;
  const waiting = new Map();
  const events = [];
  ws.addEventListener('message', ({ data }) => {
    const m = JSON.parse(data);
    if (m.event) events.push(m.event);
    else {
      const s = m.answer ?? m.refused;
      const done = waiting.get(s.id);
      if (done) { waiting.delete(s.id); done(m.answer ? s.answer : { refused: s.why }); }
    }
  });
  const ask = (ask) => new Promise((resolve) => { const id = next++; waiting.set(id, resolve); ws.send(JSON.stringify({ id, ask })); });
  const until = async (f, ms = 60000, step = 'answer') => {
    const start = Date.now();
    for (const end = start + ms; Date.now() < end; await wait(50)) { const x = f(); if (x) return x; }
    throw new Error(`${mode}: step "${step}" timed out after ${Math.round((Date.now() - start) / 1000)}s. Logs: ${sh(`${comp} logs --no-color`, { env: cenv }).slice(-1500)}`);
  };
  const agent = (await ask({ save_agent: { name: 'Test agent', brain: 'plain', trust: 'allow' } })).agent;
  const tChat = Date.now();
  const chat = await until(() => events.find((e) => e.chat?.members[0] === agent.id && e.chat?.kind === 'direct')?.chat, 60000, 'agent chat');
  const chatMs = Date.now() - tChat;
  const from = events.length;
  await ask({ send: { id: randomBytes(8).toString('hex'), chat: chat.id, text: 'ping', files: [] } });
  const tAnswer = Date.now();
  const answer = await until(() => events.slice(from).find((e) => e.message?.chat === chat.id && e.message.author.agent && e.message.state !== 'working'), 60000, 'agent answer');
  console.log(`${mode}: startup ${startupMs}ms, chat ${chatMs}ms, answer ${Date.now() - tAnswer}ms`);
  const answered = answer.message.state === 'done' && JSON.stringify(answer.message.parts).includes('You said: ping');
  is(`${mode}: agent answers inside compose`, answered, true);
  ws.close();
  const mounts = sh(`docker inspect ${project}-smidvi-1 --format '{{range .Mounts}}{{.Source}} {{end}}'`, { env: cenv });
  is(`${mode}: web server has no Docker socket`, mounts.includes('docker.sock'), false);
  if (mode === 'shielded') {
    const boxMounts = sh(`docker inspect ${project}-boxes-1 --format '{{range .Mounts}}{{.Source}} {{end}}'`, { env: cenv });
    is('shielded: boxes has the Docker socket', boxMounts.includes('docker.sock'), true);
  }
  sh(`${comp} down -v --remove-orphans`, { env: cenv });
}

try {
  // install.sh must catch a wrong Docker socket group and accept a numeric group without a name.
  const gid = sh('stat -c %g /var/run/docker.sock');
  const bad = spawnSync('deploy/install.sh', ['full', 'config'], { encoding: 'utf8', env: { ...env, SMIDVI_PROJECT: 'smidvi-qa-badgid', DOCKER_GID: String(Number(gid) + 1) } });
  is('install script refuses a wrong Docker socket group', [bad.status !== 0, bad.stderr.includes('does not match group')], [true, true]);
  let unknownGid = 424242;
  while (spawnSync('getent', ['group', String(unknownGid)], { encoding: 'utf8' }).status === 0) unknownGid++;
  const statPath = sh('command -v stat');
  const fakeStat = `${root}/fake-stat`;
  mkdirSync(fakeStat, { recursive: true });
  writeFileSync(`${fakeStat}/stat`, `#!/bin/sh\nif [ "$1" = "-c" ] && [ "$2" = "%g" ]; then echo ${unknownGid}; exit 0; fi\nexec ${statPath} "$@"\n`);
  sh(`chmod 0755 ${fakeStat}/stat`);
  const gidEnv = { ...env, SMIDVI_PROJECT: 'smidvi-qa-unknown-gid', PATH: `${fakeStat}:${process.env.PATH}` };
  delete gidEnv.DOCKER_GID;
  const numeric = spawnSync('deploy/install.sh', ['shielded', 'config'], { encoding: 'utf8', env: gidEnv });
  is('install script accepts a numeric socket group without a name', [numeric.status === 0, numeric.stdout.includes(String(unknownGid)), numeric.stderr.includes('not a known group')], [true, true, false]);
  const numericSet = spawnSync('deploy/install.sh', ['shielded', 'config'], { encoding: 'utf8', env: { ...gidEnv, DOCKER_GID: String(unknownGid) } });
  is('install script accepts DOCKER_GID for an unnamed group', [numericSet.status === 0, numericSet.stderr.includes('not a known group')], [true, false]);
  const noGid = spawnSync('docker', ['compose', '-f', 'deploy/compose.shielded.yml', 'config'], { encoding: 'utf8', env: { PATH: process.env.PATH, SMIDVI_TAG: tag } });
  is('compose explains a missing Docker socket group', [noGid.status !== 0, noGid.stderr.includes('DOCKER_GID')], [true, true]);
  // Check both config files use the same tag variable and the real image config path.
  for (const f of ['deploy/compose.shielded.yml', 'deploy/compose.full.yml']) {
    const text = readFileSync(f, 'utf8');
    is(`${f}: image version uses one variable and config path is right`, [text.includes('smidvi:${SMIDVI_TAG:-'), text.includes('target: /etc/smidvi/smidvi.toml'), text.includes('/data/smidvi.toml')], [true, true, false]);
  }
  // Build images for our test tag (explicitly, not a version from another test).
  sh('deploy/build.sh');
  is('shipped shielded config passes the program check', sh(`docker run --rm smidvi:${tag} smidvi check /etc/smidvi/smidvi-shielded.toml`), 'ok');
  is('shipped full config passes the program check', sh(`docker run --rm smidvi:${tag} smidvi check /etc/smidvi/smidvi-full.toml`), 'ok');
  // Every shipped AI program must really exist and answer ACP initialize in the box.
  const versions = sh(`docker run --rm --user agent --entrypoint sh smidvi-box:${tag} -c 'claude-agent-acp --version; codex --version; antigravity --version; opencode --version; qwen --version'`);
  is('box has the real versions of all six AI programs', ['0.120.1', '0.180.0', '1.6.2', '2.6.7', '0.33.1'].map((v) => versions.includes(v)), [true, true, true, true, true]);
  const init = JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: 1, clientCapabilities: {}, clientInfo: { name: 'smidvi', version: '0.1.0' } } }).replaceAll("'", "'\\''");
  const probes = [
    ['Claude', 'claude-agent-acp', ''],
    ['Codex', 'codex-acp', ''],
    ['Antigravity', 'antigravity acp', ''],
    ['OpenCode', 'opencode acp', ''],
    ['Qwen', 'qwen --acp', ''],
    ['Qwen Token Plan', 'qwen --acp', 'mkdir -p "$HOME/.qwen"; cp /etc/smidvi/qwen-token-plan.json "$HOME/.qwen/settings.json"; export QWEN_TOKEN_PLAN_API_KEY=test-key'],
  ];
  for (const [name, command, pre] of probes) {
    const script = `${pre ? pre + '; ' : ''}(printf '%s\\n' '${init}'; sleep 4) | timeout 10 ${command}`;
    const r = spawnSync('docker', ['run', '--rm', '--user', 'agent', '--entrypoint', 'sh', `smidvi-box:${tag}`, '-c', script], { encoding: 'utf8', timeout: 25000 });
    const ok = r.status === 0 && r.stdout.includes('"result"') && /"protocolVersion"\s*:\s*1/.test(r.stdout);
    if (ok) good++; else wrong.push(`${name} program did not start: ${command}: ${(r.stderr || r.stdout || String(r.error || '')).slice(0, 300)}`);
  }
  // Put the fake brain in both images of our test tag so no real AI login is needed.
  const ctx = `${root}/brain-image`;
  mkdirSync(ctx, { recursive: true });
  copyFileSync('test/brain.mjs', `${ctx}/brain.mjs`);
  writeFileSync(`${ctx}/eigen.Dockerfile`, `FROM smidvi:${tag}\nUSER root\nCOPY brain.mjs /opt/test-brain.mjs\nRUN chmod 0644 /opt/test-brain.mjs\nUSER node\n`);
  writeFileSync(`${ctx}/box.Dockerfile`, `FROM smidvi-box:${tag}\nUSER root\nCOPY brain.mjs /opt/test-brain.mjs\nRUN chmod 0644 /opt/test-brain.mjs\nUSER agent\n`);
  sh(`docker build -q -f ${ctx}/eigen.Dockerfile -t smidvi:${tag} ${ctx}`, { env: { ...env, DOCKER_BUILDKIT: '0' } });
  sh(`docker build -q -f ${ctx}/box.Dockerfile -t smidvi-box:${tag} ${ctx}`, { env: { ...env, DOCKER_BUILDKIT: '0' } });
  const p1 = await freePort();
  const p2 = await freePort();
  await stack('full', fullProject, p1);
  await stack('shielded', shieldedProject, p2);
} catch (e) {
  wrong.push(e.stack ?? String(e));
} finally {
  for (const project of [fullProject, shieldedProject]) {
    try {
      sh(`docker compose -f deploy/compose.full.yml -p ${project} down -v --remove-orphans`, { env: { ...env, SMIDVI_PROJECT: project, DOCKER_GID: sh('stat -c %g /var/run/docker.sock') } });
    } catch {}
    try {
      sh(`docker compose -f deploy/compose.shielded.yml -p ${project} down -v --remove-orphans`, { env: { ...env, SMIDVI_PROJECT: project, DOCKER_GID: sh('stat -c %g /var/run/docker.sock') } });
    } catch {}
  }
  for (const img of [`smidvi:${tag}`, `smidvi-box:${tag}`, `smidvi-boxes:${tag}`]) {
    try { sh(`docker image rm -f ${img}`); } catch {}
  }
  for (const prefix of [`${fullProject}-box-`, `${shieldedProject}-box-`]) {
    for (const n of ids(`docker ps -aq --filter name=${prefix}`)) { try { sh(`docker rm -f ${n}`); } catch {} }
    for (const v of ids(`docker volume ls -q --filter name=${prefix}`)) { try { sh(`docker volume rm ${v}`); } catch {} }
    for (const n of ids(`docker network ls -q --filter name=${prefix}`)) { try { sh(`docker network rm ${n}`); } catch {} }
  }
  // A running agent can hold the tools volume until its container is removed.
  try { sh(`docker volume rm ${shieldedProject}-tools`); } catch {}
  rmSync(root, { recursive: true, force: true });
}
for (const w of wrong) console.log(`WRONG ${w}`);
console.log(`${good} good, ${wrong.length} wrong`);
process.exit(wrong.length ? 1 : 0);
