// Tests shielded mode with real Docker containers and volumes named smidvi-qa-*.
// Uses the fake brain inside the box, so no real AI login or key is involved.
// node test/boxes.mjs [path of the smidvi program]
import { execSync, spawnSync } from 'node:child_process';
import { statSync, mkdtempSync, mkdirSync, writeFileSync, readFileSync, rmSync, copyFileSync, chmodSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { randomBytes } from 'node:crypto';
import { createServer } from 'node:net';
import { createServer as createHttpServer } from 'node:http';

// Append --without-ssh to exercise clean server and agent images in both modes.
const noSSH = process.argv.includes('--without-ssh');
const program = process.argv[2] ?? 'target/release/smidvi';
const root = mkdtempSync(`${tmpdir()}/smidvi-boxes-`);
const runId = randomBytes(10).toString('hex');
const resourcePrefix = `smidvi-qa-${runId}`;
const resource = (name) => `${resourcePrefix}-${name}`;
const buildRoot = `${root}/build`;
const runRoot = `${root}/run`;
mkRoot();
function mkRoot() {
  mkdirSync(`${buildRoot}/box`, { recursive: true });
  mkdirSync(`${buildRoot}/ctl/web`, { recursive: true });
  mkdirSync(`${buildRoot}/ctl/fakebin`, { recursive: true });
  mkdirSync(`${buildRoot}/ssh`, { recursive: true });
  mkdirSync(runRoot, { recursive: true });
}
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const sh = (cmd, opts = {}) => execSync(cmd, { stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8', ...opts });
const shQuiet = (cmd) => { try { return sh(cmd).trim(); } catch { return ''; } };
const freePort = (p) => new Promise((resolve) => {
  const s = createServer();
  s.once('error', () => resolve(false));
  s.listen(p, '127.0.0.1', () => s.close(() => resolve(true)));
});
let port = null;
let listenPort = null;
for (let p = 18800; p <= 18819; p++) {
  if (await freePort(p)) {
    if (!port) port = p;
    else if (!listenPort) { listenPort = p; break; }
  }
}
if (!port || !listenPort) throw new Error('no free ports in 18800..18819');
const hostListener = createHttpServer((q, s) => { s.end('host-listener'); });
await new Promise((r) => hostListener.listen(listenPort, '0.0.0.0', r));
const base = `http://127.0.0.1:${port}`;
const imagePrefix = resource('box');
const boxImage = `${resource('box')}:test`;
const box2Image = `${resource('box2')}:test`;
const ctlImage = `${resource('ctl')}:test`;
const sshImage = `${resource('ssh')}:test`;
let good = 0;
const wrong = [];
const is = (what, a, b = true) => {
  JSON.stringify(a) === JSON.stringify(b) ? good++ : wrong.push(`${what}: ${JSON.stringify(a)?.slice(0, 500)} instead of ${JSON.stringify(b)?.slice(0, 500)}`);
};
const isIn = (what, hay, needles) => is(what, needles.map((n) => hay.includes(n)), needles.map(() => true));

function cleanAll() {
  for (const id of shQuiet(`docker ps -aq --filter name=${resourcePrefix}`).split(/\s+/).filter(Boolean)) shQuiet(`docker rm -f ${id}`);
  for (const v of shQuiet(`docker volume ls -q --filter name=${resourcePrefix}`).split(/\s+/).filter(Boolean)) shQuiet(`docker volume rm ${v}`);
  for (const n of shQuiet(`docker network ls -q --filter name=${resourcePrefix}`).split(/\s+/).filter(Boolean)) shQuiet(`docker network rm ${n}`);
}
let server = null;
let cookie = '';
let visitor = 0;
const post = (path, body, more = {}) => fetch(base + path, {
  method: 'POST',
  headers: { 'content-type': 'application/json', cookie, 'x-forwarded-for': `10.2.${visitor >> 8}.${visitor++ & 255}`, ...more },
  body: typeof body === 'string' || body instanceof Uint8Array ? body : JSON.stringify(body),
});

class App {
  static async open(c = cookie) {
    const a = new App();
    a.events = [];
    a.waiting = new Map();
    a.next = 1;
    a.ws = new WebSocket(`${base.replace('http', 'ws')}/ws`, { headers: { cookie: c } });
    a.closed = new Promise((r) => a.ws.addEventListener('close', r));
    a.ws.addEventListener('message', ({ data }) => {
      const m = JSON.parse(data);
      if (m.event) a.events.push(m.event);
      else { const s = m.answer ?? m.refused; a.waiting.get(s.id)(m.answer ? s.answer : { refused: s.why }); }
    });
    await new Promise((r, j) => { a.ws.addEventListener('open', r); a.ws.addEventListener('error', () => j(new Error('ws refused'))); });
    return a;
  }
  ask(ask) { const id = this.next++; return new Promise((r) => { this.waiting.set(id, r); this.ws.send(JSON.stringify({ id, ask })); }); }
  async until(what, f, ms = 20000) {
    for (const end = Date.now() + ms; Date.now() < end; await wait(50)) {
      const e = await f();
      if (e) return e;
    }
    throw new Error(`${what} did not happen. Log: ${shQuiet(`docker logs ${resource('server')} 2>&1`).slice(-1500)}`);
  }
  event(kind, f = () => true) { return this.events.map((e) => e[kind]).find((e) => e && f(e)); }
  async send(chat, text, files = []) {
    const id = randomBytes(8).toString('hex');
    this.from = this.events.length;
    return this.ask({ send: { id, chat, text, files } });
  }
  async answer(chat, from = this.from, ms = 20000) {
    return this.until('an answer', () => this.events.slice(from).map((e) => e.message).find((m) => m?.chat === chat && m.author.agent && m.state !== 'working' && !m.parts[0]?.file), ms);
  }
  async talk(chat, text, files, ms) {
    const r = await this.send(chat, text, files);
    if (r !== 'done') throw new Error(JSON.stringify(r));
    return this.answer(chat, this.from, ms);
  }
  close() { try { this.ws.close(); } catch {} }
}
const text = (m) => m.parts.map((p) => p.text).filter(Boolean).join('|');
const notice = (m) => m.parts.map((p) => p.notice?.text).filter(Boolean).join('|');

function configs() {
  const commonBoxes = `[boxes]
image = "${boxImage}"
name_prefix = "${imagePrefix}"
memory_mb = 256
cpus = 1.0
pids = 128
disk_mb = 4
guard_ms = 300
tools_volume = "${resource('tools')}"
socket = "/boxes/boxes.sock"
`;
  writeFileSync(`${runRoot}/boxes.toml`, `listen = "127.0.0.1:1"
data = "/none"
web = "/none"
zone = "Europe/Amsterdam"
trusted_proxy = "127.0.0.1"
${commonBoxes}`);
  writeFileSync(`${runRoot}/smidvi.toml`, `listen = "0.0.0.0:8790"
data = "/data"
web = "/srv/web"
zone = "Europe/Amsterdam"
trusted_proxy = "127.0.0.1"
max_upload_mb = 2

[rights]
mode = "shielded"

${commonBoxes}
[[brain]]
id = "plain"
name = "plain"
command = "node"
args = ["/opt/brain.mjs"]
env = { FAKE = "" }
`);
}

function buildImages() {
  copyFileSync(program, `${buildRoot}/box/smidvi`);
  copyFileSync(program, `${buildRoot}/ctl/smidvi`);
  copyFileSync('test/brain.mjs', `${buildRoot}/box/brain.mjs`);
  copyFileSync('test/brain.mjs', `${buildRoot}/ctl/brain.mjs`);
  sh(`cp -r web/dist/. ${buildRoot}/ctl/web/`);
  writeFileSync(`${buildRoot}/box/Dockerfile`, `FROM node:22-bookworm-slim
RUN (userdel -r node || true) && (groupdel node || true) && \\
    apt-get update && apt-get install -y --no-install-recommends sudo iptables ca-certificates ${noSSH ? '' : 'openssh-client'} && \\
    rm -rf /var/lib/apt/lists/* && \\
    useradd -m -u 1000 -s /bin/bash agent && \\
    echo 'agent ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/agent && chmod 0440 /etc/sudoers.d/agent && \\
    mkdir -p /home/agent/work/inbox && chown -R 1000:1000 /home/agent
COPY smidvi /usr/local/bin/smidvi
COPY brain.mjs /opt/brain.mjs
RUN chmod 0755 /usr/local/bin/smidvi && chmod 0644 /opt/brain.mjs
USER agent
WORKDIR /home/agent/work
`);
  writeFileSync(`${buildRoot}/ctl/fakebin/claude`, `#!/bin/sh
echo "Open https://example.invalid/box-claude and paste the code"
IFS= read -r code
mkdir -p "$CLAUDE_CONFIG_DIR"
printf '{"token":"box-%s"}\\n' "$code" > "$CLAUDE_CONFIG_DIR/.credentials.json"
echo "Login done"
`);
  chmodSync(`${buildRoot}/ctl/fakebin/claude`, 0o755);
  writeFileSync(`${buildRoot}/ctl/Dockerfile`, `FROM docker:29.1.3-cli AS dockercli
FROM node:22-bookworm-slim
COPY smidvi /usr/local/bin/smidvi
COPY --from=dockercli /usr/local/bin/docker /usr/local/bin/docker
COPY web /srv/web
COPY fakebin /opt/fakebin
COPY brain.mjs /opt/brain.mjs
RUN ${noSSH ? '' : 'apt-get update && apt-get install -y --no-install-recommends openssh-client && rm -rf /var/lib/apt/lists/* && '}chmod 0755 /usr/local/bin/smidvi /opt/fakebin/* && chmod 0644 /opt/brain.mjs && mkdir -p /data/run /data/files /boxes && chown -R 1000:1000 /data /boxes && chmod -R a+rX /srv/web
USER node
`);
  writeFileSync(`${buildRoot}/ssh/Dockerfile`, `FROM ubuntu:24.04
RUN apt-get update && apt-get install -y --no-install-recommends openssh-server && rm -rf /var/lib/apt/lists/* && \
    useradd -m -s /bin/bash tester && mkdir -p /home/tester/.ssh /run/sshd && chmod 700 /home/tester/.ssh && \
    echo 'PasswordAuthentication no' >> /etc/ssh/sshd_config && \
    echo 'PubkeyAuthentication yes' >> /etc/ssh/sshd_config && \
    echo 'PermitRootLogin no' >> /etc/ssh/sshd_config && \
    echo 'StrictModes no' >> /etc/ssh/sshd_config
CMD ["/usr/sbin/sshd","-D","-e"]
`);
  mkdirSync(`${buildRoot}/box2`, { recursive: true });
  writeFileSync(`${buildRoot}/box2/Dockerfile`, `FROM ${boxImage}\nUSER root\nRUN touch /new-image-marker\nUSER agent\n`);
  sh(`docker build -q -t ${boxImage} ${buildRoot}/box`);
  sh(`docker build -q -t ${box2Image} ${buildRoot}/box2`);
  sh(`docker build -q -t ${ctlImage} ${buildRoot}/ctl`);
  if (!noSSH) sh(`docker build -q -t ${sshImage} ${buildRoot}/ssh`);
}

function startStack() {
  configs();
  for (const v of ['data', 'tools', 'boxes']) sh(`docker volume create ${resource(v)}`);
  sh(`docker create --name ${resource('boxes')} --user 1000:${statSync('/var/run/docker.sock').gid} -v /var/run/docker.sock:/var/run/docker.sock -v ${resource('boxes')}:/boxes -e HOME=/tmp ${ctlImage} smidvi boxes /boxes/boxes.toml`);
  sh(`docker cp ${runRoot}/boxes.toml ${resource('boxes')}:/boxes/boxes.toml`);
  sh(`docker create --name ${resource('server')} --user 1000:1000 -v ${resource('data')}:/data -v ${resource('tools')}:/data/run -v ${resource('boxes')}:/boxes -e SMIDVI_SECRET_TEST=do-not-leak -e PATH=/opt/fakebin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin -p 127.0.0.1:${port}:8790 ${ctlImage} smidvi serve /data/smidvi.toml`);
  sh(`docker cp ${runRoot}/smidvi.toml ${resource('server')}:/data/smidvi.toml`);
  sh(`docker start ${resource('boxes')}`);
  sh(`docker start ${resource('server')}`);
}

async function waitUp() {
  for (let i = 0; i < 200; i++) {
    if (await fetch(`${base}/health`).then((r) => r.ok, () => false)) return;
    await wait(50);
  }
  throw new Error('server does not start: ' + shQuiet(`docker logs ${resource('server')} 2>&1`));
}

const boxOf = (agent) => shQuiet(`docker ps -a --filter label=smidvi.agent=${agent} --format '{{.Names}}'`).split('\n')[0];
const inspectBox = (name, fmt) => shQuiet(`docker inspect --format '${fmt}' ${name}`);

async function runTests() {
  buildImages();
  startStack();
  await waitUp();
  const log = shQuiet(`docker logs ${resource('server')} 2>&1`);
  const code = sh(`docker exec ${resource('server')} cat /data/setup-code`).trim();
  is('setup code kept out of the log', code.length === 16 && !log.includes(code));
  is('shielded suggested by the config', (await (await fetch(`${base}/api/hello`)).json()).rights, 'shielded');
  let r = await post('/api/setup', { code, name: 'Sam', password: 'long enough', device: 'Test', mode: 'shielded' });
  is('setup shielded', r.status, 200);
  cookie = r.headers.get('set-cookie').split(';')[0];
  const app = await App.open();
  let start = (await app.ask('start')).start;
  is('rights from the start', start.rights, 'shielded');

  const makeAgent = async (name) => {
    const { agent } = await app.ask({ save_agent: { name, brain: 'plain', trust: 'ask' } });
    const chat = await app.until('its chat', () => app.event('chat', (c) => c.members[0] === agent.id && c.kind === 'direct'));
    return { ...agent, chat: chat.id };
  };
  const bob = await makeAgent('Bob');
  const kim = await makeAgent('Kim');
  const runBox = async (a, cmd) => {
    const raw = text(await app.talk(a.chat, 'run ' + cmd));
    try { return JSON.parse(raw); } catch { return { status: -1, stdout: raw, stderr: raw, error: 'bad output' }; }
  };
  const use = async (name, args, a = bob) => text(await app.talk(a.chat, `tool ${name} ${JSON.stringify(args)}`));

  // A real answer from inside the box, with its own user, home and work folder.
  let m = await app.talk(bob.chat, 'Hello box');
  is('answer from the box', [m.state, text(m)], ['done', 'You said: Hello box']);
  if (noSSH) {
    for (const [where, name] of [['server', resource('server')], ['agent', boxOf(bob.id)]]) {
      const tools = sh(`docker exec ${name} sh -c 'for f in ssh ssh-keygen ssh-agent ssh-keyscan; do command -v "$f" || :; done'`);
      is(`no SSH tools on ${where}`, tools, '');
    }
    is('full rights selected', await app.ask({ set_rights: { mode: 'full' } }), 'done');
    const full = await app.talk(kim.chat, 'Hello full');
    is('full answer without SSH', [full.state, text(full)], ['done', 'You said: Hello full']);
    const key = await app.ask({ ssh_agent_key: { agent: kim.id } });
    is('missing keygen explained', key.refused?.other?.includes('ssh-keygen is not available'));
    const scan = await app.ask({ ssh_host_key: { host: '127.0.0.1', port: 22 } });
    is('missing scan explained', scan.refused?.other?.includes('ssh-keyscan is not available'));
    is('no abandoned temporary keys', sh(`docker exec ${resource('server')} ls -A /data/keys/gen`), '');
    app.close();
    return;
  }
  let comp = (await app.ask({ computer: { agent: bob.id } })).computer;
  is('computer on and counted', [comp.mode, comp.exists, comp.running, comp.used_bytes > 0, comp.limit_bytes], ['shielded', true, true, true, 4 << 20]);
  let out = await runBox(bob, 'id; pwd; sudo id -u; echo first > keep.txt; cat keep.txt');
  is('own user and work folder', out.status, 0);
  isIn('uid, pwd and sudo inside', out.stdout, ['uid=1000(agent)', '/home/agent/work', '0', 'first']);
  isIn('sudo does not show host files, still container', (await runBox(bob, 'sudo cat /proc/1/cmdline')).stdout, ['/bin/sleep']);

  // The computer keeps its files across a restart.
  is('box restart', (await app.ask({ box_restart: { agent: bob.id } })).computer.running, true);
  out = await runBox(bob, 'cat keep.txt');
  is('files stay after restart', [out.status, out.stdout.trim()], [0, 'first']);
  // A brain session resumes from its own home in the volume.
  m = await app.talk(bob.chat, 'again');
  is('brain resumes after restart', [m.state, text(m)], ['done', 'You said: again']);

  // Inspect the container limits and mounts from outside.
  const bname = boxOf(bob.id);
  is('box container exists with own name', bname.startsWith(`${imagePrefix}-`), true);
  const labels = inspectBox(bname, '{{index .Config.Labels "smidvi.box"}} {{index .Config.Labels "smidvi.instance"}} {{index .Config.Labels "smidvi.agent"}}');
  isIn('box labels', labels, ['1', bob.id]);
  const limits = inspectBox(bname, '{{.HostConfig.Memory}} {{.HostConfig.MemorySwap}} {{.HostConfig.NanoCpus}} {{.HostConfig.PidsLimit}} {{.Config.User}}');
  is('memory, swap, cpu, pids and user', limits, `${256 << 20} ${256 << 20} 1000000000 128 agent`);
  const caps = inspectBox(bname, '{{json .HostConfig.CapDrop}} {{json .HostConfig.CapAdd}}');
  is('capabilities are dropped and limited', [caps.includes('"ALL"'), /NET_RAW|MKNOD|NET_ADMIN/.test(caps)], [true, false]);
  const mounts = inspectBox(bname, '{{range .Mounts}}{{.Type}}:{{.Name}}:{{.Destination}}:{{.RW}} {{end}}');
  const initialInstance = shQuiet(`docker exec ${resource('boxes')} cat /boxes/instance`);
  isIn('only own home and tools', mounts, [`volume:${imagePrefix}-${initialInstance}-${bob.id}-home:/home/agent:true`, `volume:${resource('tools')}:/run/smidvi:false`]);
  is('no docker socket in the box', inspectBox(bname, '{{range .HostConfig.Binds}}{{.}} {{end}}').includes('docker.sock'), false);
  is('closed network by default', inspectBox(bname, '{{range $k, $v := .NetworkSettings.Networks}}{{$k}} {{end}}').trim().endsWith('-net'), true);

  // Escapes from inside the box.
  is('database not reachable', (await runBox(bob, 'cat /data/smidvi.db')).status === 0, false);
  is('no Smidvi data folder', (await runBox(bob, 'ls /data')).stdout.includes('smidvi.db'), false);
  is('no docker socket path', (await runBox(bob, 'ls -l /var/run/docker.sock')).status === 0, false);
  is('no docker socket by sudo', (await runBox(bob, 'sudo test -S /var/run/docker.sock')).status === 0, false);
  out = await runBox(bob, 'env');
  isIn('no server secrets in env', out.stdout, ['FAKE=', 'HOME=/home/agent']);
  is('server env secret not there', out.stdout.includes('do-not-leak'), false);
  is('no Smidvi env names in the brain', /^SMIDVI_/m.test(out.stdout), false);
  out = await runBox(bob, 'for p in /proc/[0-9]*; do tr "\\0" " " < $p/cmdline 2>/dev/null; echo; done');
  is('no Smidvi server process visible', out.stdout.includes('smidvi serve'), false);
  isIn('box processes only', out.stdout, ['/bin/sleep infinity', 'smidvi boxrun']);
  const serverIp = inspectBox(resource('server'), '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}').trim();
  // Simpler: let node read the route itself and report whether any target answers.
  const probe = `node -e "const net=require('net'),fs=require('fs');const ifs=fs.readFileSync('/proc/net/route','utf8').trim().split('\\n').slice(1).map(l=>l.trim().split(/\\s+/)).find(c=>c[1]==='00000000');const h=(ifs?ifs[2]:'00000000').match(/../g).reverse().map(x=>parseInt(x,16)).join('.');const targets=[['127.0.0.1',8790],['${serverIp}',8790],[h,${port}]];let left=targets.length,hit=[];for(const [hh,pp] of targets){const s=net.connect({host:hh,port:pp});const t=setTimeout(()=>{s.destroy();if(--left===0)console.log(JSON.stringify(hit));},1200);s.on('connect',()=>{clearTimeout(t);hit.push(hh+':'+pp);s.destroy();if(--left===0)console.log(JSON.stringify(hit));});s.on('error',()=>{clearTimeout(t);s.destroy();if(--left===0)console.log(JSON.stringify(hit));});}"`;
  out = await runBox(bob, probe);
  is('server not reachable on own network', [out.status, JSON.parse(out.stdout.trim())], [0, []]);
  // Other agents: own file system, own bridge network, not reachable.
  out = await runBox(kim, 'echo kim-secret > kim-only.txt');
  is('kim writes own file', out.status, 0);
  is('bob cannot read home of kim', (await runBox(bob, 'cat /home/agent/work/kim-only.txt')).status === 0, false);
  const kimName = boxOf(kim.id);
  const kimIp = inspectBox(kimName, '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}').trim();
  const cross = `node -e "const net=require('net');const s=net.connect({host:'${kimIp}',port:22});const t=setTimeout(()=>{s.destroy();console.log('blocked')},1200);s.on('connect',()=>{clearTimeout(t);s.destroy();console.log('open')});s.on('error',()=>{clearTimeout(t);s.destroy();console.log('blocked')});"`;
  is('boxes cannot reach each other', (await runBox(bob, cross)).stdout.trim(), 'blocked');
  // A symlink in the work folder cannot make Smidvi read its database.
  out = await runBox(bob, 'ln -s /data/smidvi.db leak.db; ln -s /etc/hostname host-name');
  is('symlinks made', out.status, 0);
  const leak = await use('send_file', { path: 'leak.db' });
  is('symlink to database is refused', leak.startsWith('wrong'), true);
  is('no leaked file was posted', app.events.some((e) => e.message?.parts?.[0]?.file?.name === 'leak.db'), false);
  is('symlink inside box stays in the container', (await use('send_file', { path: 'host-name' })).startsWith('right'), true);
  const hostFile = app.events.map((e) => e.message?.parts?.[0]?.file).reverse().find((f) => f?.name === 'host-name');
  if (hostFile) {
    const content = await (await fetch(`${base}/files/${hostFile.id}/${encodeURIComponent(hostFile.name)}`, { headers: { cookie } })).text();
    is('container hostname only', content.trim().length >= 6 && !content.includes('do-not-leak'), true);
  }

  // Tools run inside the box and still reach Smidvi over the mounted socket.
  is('remember inside box', (await use('remember', { text: 'Bob tested the box' })).startsWith('right (15): Remembered as'), true);
  is('memory reached Smidvi', (await app.ask('memories')).memories.some((x) => x.text === 'Bob tested the box'), true);
  is('agents cannot change rights', (await use('set_rights', { mode: 'full' })).startsWith('wrong'), true);
  await app.ask({ save_skill: { id: '', name: 'box-skill', description: 'Inside the box', body: 'BOX SKILL BODY', on: true, all_agents: true, agents: [] } });
  is('a skill reaches an agent inside a shielded computer', [(await use('skills', {})).includes('box-skill'), (await use('read_skill', { name: 'box-skill' })).includes('BOX SKILL BODY')], [true, true]);
  is('an agent inside the box proposes a skill for the owner', (await use('propose_skill', { name: 'box-suggested', description: 'From box', body: 'SUGGEST BODY', why: 'test' })).includes('owner'), true);

  // Files from people reach the inbox in the box; files from the box reach the chat.
  const note = Buffer.from('hello from outside');
  const up = await post('/files?name=note.txt', note);
  const uploaded = await up.json();
  is('upload by owner', up.status, 200);
  m = await app.talk(bob.chat, 'context', [uploaded]);
  const ctx = JSON.parse(text(m));
  is('inbox path is in the box', ctx.blocks.some((b) => b.uri === `file:///home/agent/work/inbox/${uploaded.id.slice(0, 8)}-note.txt`), true);
  out = await runBox(bob, `cat inbox/${uploaded.id.slice(0, 8)}-note.txt`);
  is('file arrived in the box', [out.status, out.stdout.trim()], [0, 'hello from outside']);
  out = await runBox(bob, 'echo from the box > sent.txt');
  is('box file made', out.status, 0);
  is('send_file from box', await use('send_file', { path: 'sent.txt' }), 'right (15): Sent.');
  const sent = app.events.map((e) => e.message?.parts?.[0]?.file).reverse().find((f) => f?.name === 'sent.txt');
  is('file from box is in Smidvi', (await (await fetch(`${base}/files/${sent.id}/${encodeURIComponent(sent.name)}`, { headers: { cookie } })).text()).trim(), 'from the box');

  // Closed network: no server, no private addresses, no sudo escape, but internet and DNS work.
  const hostProbe = `node -e "const fs=require('fs');const ifs=fs.readFileSync('/proc/net/route','utf8').trim().split('\\n').slice(1).map(l=>l.trim().split(/\\s+/)).find(c=>c[1]==='00000000');const h=(ifs?ifs[2]:'00000000').match(/../g).reverse().map(x=>parseInt(x,16)).join('.');fetch('http://'+h+':${listenPort}/',{signal:AbortSignal.timeout(1500)}).then(r=>r.text()).then(t=>console.log('OPEN:'+t)).catch(e=>console.log('BLOCKED'))"`;
  is('closed blocks server listener through gateway', (await runBox(bob, hostProbe)).stdout.trim(), 'BLOCKED');
  const sudoHostProbe = `sudo /usr/local/bin/node -e "const fs=require('fs');const ifs=fs.readFileSync('/proc/net/route','utf8').trim().split('\\n').slice(1).map(l=>l.trim().split(/\\s+/)).find(c=>c[1]==='00000000');const h=(ifs?ifs[2]:'00000000').match(/../g).reverse().map(x=>parseInt(x,16)).join('.');fetch('http://'+h+':${listenPort}/',{signal:AbortSignal.timeout(1500)}).then(r=>r.text()).then(t=>console.log('OPEN:'+t)).catch(e=>console.log('BLOCKED'))"`;
  is('sudo cannot reach the server listener either', (await runBox(bob, sudoHostProbe)).stdout.trim(), 'BLOCKED');
  is('sudo cannot flush the firewall', (await runBox(bob, 'sudo iptables -F OUTPUT')).status === 0, false);
  is('sudo can still be root inside', (await runBox(bob, 'sudo id -u')).stdout.trim(), '0');
  out = await runBox(bob, `node -e "fetch('https://example.com',{signal:AbortSignal.timeout(8000)}).then(r=>console.log('NET:'+r.status)).catch(e=>console.log('NET:fail'))"`);
  is('internet and DNS still work', out.stdout.trim(), 'NET:200');
  out = await runBox(bob, `node -e "const net=require('net');const s=net.connect({host:'fc00::1',port:80});const t=setTimeout(()=>{s.destroy();console.log('BLOCKED')},1200);s.on('connect',()=>{clearTimeout(t);console.log('OPEN')});s.on('error',()=>{clearTimeout(t);console.log('BLOCKED')})"`);
  is('IPv6 private address blocked', out.stdout.trim(), 'BLOCKED');
  // The firewall itself, tested on a small network where its listener is reachable first.
  sh(`docker network create ${resource('fw-net')}`);
  sh(`docker run -d --name ${resource('fw-listen')} --network ${resource('fw-net')} --entrypoint node ${boxImage} -e "require('http').createServer((q,s)=>s.end('reachable')).listen(${listenPort},'0.0.0.0')"`);
  sh(`docker run -d --name ${resource('fw-box')} --network ${resource('fw-net')} --entrypoint /bin/sleep ${boxImage} infinity`);
  await wait(400);
  const fwIp = inspectBox(resource('fw-listen'), '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}').trim();
  const fwFetch = `node -e "fetch('http://${fwIp}:${listenPort}',{signal:AbortSignal.timeout(1500)}).then(r=>r.text()).then(t=>console.log('OPEN:'+t)).catch(e=>console.log('BLOCKED'))"`;
  const guard = (mode) => sh(`docker run --rm --user 0:0 --network container:${resource('fw-box')} --cap-drop ALL --cap-add NET_ADMIN --entrypoint /usr/local/bin/smidvi ${boxImage} netguard ${mode}`);
  is('before guard the test listener is reachable', sh(`docker exec ${resource('fw-box')} ${fwFetch}`).trim(), 'OPEN:reachable');
  guard('closed');
  is('closed guard blocks private peer', sh(`docker exec ${resource('fw-box')} ${fwFetch}`).trim(), 'BLOCKED');
  is('sudo cannot flush the guard', (() => { try { sh(`docker exec ${resource('fw-box')} sudo iptables -F OUTPUT`); return 0; } catch { return 1; } })(), 1);
  guard('open');
  is('open guard opens the home network again', sh(`docker exec ${resource('fw-box')} ${fwFetch}`).trim(), 'OPEN:reachable');
  shQuiet(`docker rm -f ${resource('fw-listen')} ${resource('fw-box')}`);
  shQuiet(`docker network rm ${resource('fw-net')}`);

  // Open network opens only the home network; each agent keeps its own Docker network.
  const restart = await app.ask({ box_restart: { agent: bob.id } });
  is('restart works', restart.computer.running, true);
  const closedNet = inspectBox(bname, '{{range $k, $v := .NetworkSettings.Networks}}{{$k}} {{end}}').trim();
  is('always own network', closedNet.endsWith('-net'), true);
  const saved = (await app.ask({ save_agent: { ...bob, network: true } })).agent;
  is('network saved', saved.network, true);
  const compNet = (await app.ask({ box_restart: { agent: saved.id } })).computer;
  is('restart with own network open', compNet.running, true);
  const openNet = inspectBox(bname, '{{range $k, $v := .NetworkSettings.Networks}}{{$k}} {{end}}').trim();
  is('still its own network when open', openNet.endsWith('-net'), true);
  const kimNet = inspectBox(boxOf(kim.id), '{{range $k, $v := .NetworkSettings.Networks}}{{$k}} {{end}}').trim();
  is('two agents keep different networks', openNet === kimNet, false);
  await app.ask({ save_agent: { ...saved, network: false } });
  is('closed network again', (await app.ask({ box_restart: { agent: saved.id } })).computer.running, true);
  is('closed network applied again', inspectBox(bname, '{{range $k, $v := .NetworkSettings.Networks}}{{$k}} {{end}}').trim().endsWith('-net'), true);

  // Probe runs in a temporary box too.
  const probed = (await app.ask({ brain: { id: 'plain', options: {} } })).brain;
  is('probe in a box works', [probed.settings.map((s) => s.id), probed.problem], [['model'], '']);
  const probeLeft = shQuiet(`docker ps -a --filter name=${imagePrefix}- --format '{{.Names}}'`).split(/\s+/).filter((n) => n.includes('probe-')).length;
  is('probe box cleaned up', probeLeft, 0);

  // Disk limit stops a full computer and a clear gives a fresh one.
  out = await runBox(bob, "sudo sh -c 'mv /usr/bin/du /usr/bin/du.real; printf \"#!/bin/sh\\necho 0\\n\" > /usr/bin/du; chmod +x /usr/bin/du'");
  is('agent sabotages its du', out.status, 0);
  let compAfter = (await app.ask({ computer: { agent: bob.id } })).computer;
  is('outside measurement ignores sabotaged du', compAfter.used_bytes > 0, true);
  await app.send(bob.chat, 'run dd if=/dev/zero of=big bs=1M count=5 2>/dev/null; echo made');
  await app.answer(bob.chat);
  let stopped = false;
  for (let i = 0; i < 80; i++) {
    const c = (await app.ask({ computer: { agent: bob.id } })).computer;
    if (c.exists && !c.running) { stopped = true; break; }
    await wait(150);
  }
  is('disk limit stops the box', stopped, true);
  // A message while it is full does not silently fall back; it fails with a clear notice.
  m = await app.talk(bob.chat, 'still there?');
  is('full box refuses to start', [m.state, notice(m).startsWith('#box')], ['failed', true]);
  const cleared = (await app.ask({ box_clear: { agent: bob.id } })).computer;
  is('clear removes the computer', [cleared.exists, cleared.used_bytes], [false, 0]);
  const freshTook = Date.now();
  m = await app.talk(bob.chat, 'fresh', undefined, 60000);
  const freshSeconds = ((Date.now() - freshTook) / 1000).toFixed(1);
  is('fresh computer answers', [m.state, text(m).endsWith('fresh')], ['done', true]);
  is('fresh computer starts within the relaxed limit', Number(freshSeconds) < 60, true);
  console.log(`fresh computer start took ${freshSeconds}s`);
  is('old big file is gone', (await runBox(bob, 'ls big keep.txt')).status === 0, false);
  is('new home is empty', (await runBox(bob, 'ls -A')).stdout.trim(), 'inbox');

  // 3b 2: an image update recreates the computer between turns and keeps the home folder.
  out = await runBox(bob, 'echo keep-across-image > keep-image.txt; test -e /new-image-marker && echo old-image || echo old-image-ok');
  is('old image has no new marker', out.stdout.includes('old-image-ok'), true);
  const slowImage = app.talk(bob.chat, 'slow');
  await wait(300);
  writeFileSync(`${runRoot}/boxes2.toml`, readFileSync(`${runRoot}/boxes.toml`, 'utf8').replaceAll(boxImage, box2Image));
  sh(`docker cp ${runRoot}/boxes2.toml ${resource('boxes')}:/boxes/boxes.toml`);
  sh(`docker restart ${resource('boxes')}`);
  await wait(900);
  const slowDone = await slowImage;
  is('image update does not cut off a running turn', slowDone.state, 'done');
  m = await app.talk(bob.chat, 'run cat keep-image.txt; test -e /new-image-marker && echo new-image');
  is('next turn uses the new image and keeps home', [m.state, JSON.parse(text(m)).stdout.includes('keep-across-image'), JSON.parse(text(m)).stdout.includes('new-image'), notice(m)], ['done', true, true, '']);
  is('computer container runs the new image', inspectBox(boxOf(bob.id), '{{.Config.Image}}'), box2Image);

  // Accounts and vault work inside shielded computers too.
  const accountsOf = async () => (await app.ask('accounts')).accounts;
  const loginBox = async (service, name, code) => {
    const a = (await app.ask({ start_account_login: { service, name } })).account;
    for (let i = 0; i < 200; i++) {
      const cur = (await accountsOf()).find((x) => x.id === a.id);
      if (cur?.detail.includes('https://')) break;
      await wait(50);
    }
    is('box login code sent', await app.ask({ account_code: { id: a.id, code } }), 'done');
    for (let i = 0; i < 200; i++) {
      const cur = (await accountsOf()).find((x) => x.id === a.id);
      if (cur?.status === 'connected') return cur;
      await wait(50);
    }
    throw new Error('box login did not finish');
  };
  const boxAcc = await loginBox('claude', 'Box Claude', 'one');
  is('box account connected', [boxAcc.status, boxAcc.problem], ['connected', '']);
  const acctAgent = await makeAgent('Account agent');
  await app.ask({ save_agent: { ...acctAgent, account: boxAcc.id } });
  let am = await app.talk(acctAgent.chat, 'run test -f "$CLAUDE_CONFIG_DIR/.credentials.json" && grep -q box-one "$CLAUDE_CONFIG_DIR/.credentials.json" && echo got || echo none');
  is('box agent gets only its login file', JSON.parse(text(am)).stdout.trim(), 'got');
  am = await app.talk(acctAgent.chat, 'run printf \'{"token":"box-%s"}\' new > "$CLAUDE_CONFIG_DIR/.credentials.json"');
  let grew = false;
  for (let i = 0; i < 100; i++) {
    const cur = (await accountsOf()).find((x) => x.id === boxAcc.id);
    if (cur?.generation >= 2) { grew = true; break; }
    await wait(60);
  }
  is('box refreshes login back to account', grew, true);
  is('box login stays encrypted in db', shQuiet(`docker exec ${resource('server')} sh -c "grep -aq 'box-new' /data/smidvi.db /data/smidvi.db-wal && echo yes || echo no"`), 'no');
  const keyAcc = (await app.ask({ account_key: { service: 'qwen_token_plan', name: 'Box key', key: 'box-key-123456' } })).account;
  await app.ask({ save_agent: { ...acctAgent, account: keyAcc.id } });
  am = await app.talk(acctAgent.chat, 'run test -n "$QWEN_TOKEN_PLAN_API_KEY" && echo key || echo none');
  is('box agent gets key account env', JSON.parse(text(am)).stdout.trim(), 'key');
  const boxSecret = 'box-vault-secret-777';
  await app.ask({ save_secret: { id: '', name: 'BOX_SECRET', value: boxSecret, agents: [acctAgent.id] } });
  am = await app.talk(acctAgent.chat, 'run echo "[$BOX_SECRET]"');
  is('box secret reaches allowed agent and is redacted', [text(am).includes(boxSecret), text(am).includes('***')], [false, true]);
  am = await app.talk(bob.chat, 'run echo "[${BOX_SECRET:-}]"');
  is('box secret stays away from other agent', JSON.parse(text(am)).stdout.trim(), '[]');

  // 2b 6: switching an account cleans the old login files in a running box, and in a
  // stopped box the cleanup is done at the next start before the brain runs.
  const cleanAgent = await makeAgent('Clean agent');
  await app.ask({ save_agent: { ...cleanAgent, account: boxAcc.id } });
  let cm = await app.talk(cleanAgent.chat, 'run test -f "$CLAUDE_CONFIG_DIR/.credentials.json" && echo seen || echo none');
  is('cleanup agent gets old login', JSON.parse(text(cm)).stdout.trim(), 'seen');
  await app.ask({ save_agent: { ...cleanAgent, account: keyAcc.id } });
  cm = await app.talk(cleanAgent.chat, 'run test -e "$CLAUDE_CONFIG_DIR/.credentials.json" && echo seen || echo none');
  is('switch cleans old box login while running', JSON.parse(text(cm)).stdout.trim(), 'none');
  await app.ask({ save_agent: { ...cleanAgent, account: boxAcc.id } });
  cm = await app.talk(cleanAgent.chat, 'run test -f "$CLAUDE_CONFIG_DIR/.credentials.json" && echo seen || echo none');
  is('old login arrives again', JSON.parse(text(cm)).stdout.trim(), 'seen');
  const cleanBox = boxOf(cleanAgent.id);
  sh(`docker stop ${cleanBox}`);
  await app.ask({ save_agent: { ...cleanAgent, account: keyAcc.id } });
  cm = await app.talk(cleanAgent.chat, 'run test -e "$CLAUDE_CONFIG_DIR/.credentials.json" && echo seen || echo none');
  is('cleanup runs at next start before the brain', JSON.parse(text(cm)).stdout.trim(), 'none');

  // Part 3: an agent's own SSH key reaches a disposable sshd container in its network.
  const bobSsh = (await app.ask({ ssh_agent_key: { agent: bob.id } })).ssh_agent_key;
  is('agent has its own SSH key', [bobSsh.public.startsWith('ssh-ed25519 '), bobSsh.fingerprint.startsWith('SHA256:')], [true, true]);
  writeFileSync(`${runRoot}/authorized_keys`, bobSsh.public + '\n');
  const liveBox = boxOf(bob.id);
  sh(`docker run -d --name ${resource('ssh')} --network container:${liveBox} ${sshImage}`);
  sh(`docker cp ${runRoot}/authorized_keys ${resource('ssh')}:/home/tester/.ssh/authorized_keys`);
  sh(`docker exec ${resource('ssh')} chown -R tester:tester /home/tester/.ssh`);
  await wait(500);
  out = await runBox(bob, 'ssh-keyscan -T 5 127.0.0.1');
  const scanLine = out.stdout.split('\n').map((l) => l.trim()).find((l) => l.includes('ssh-ed25519'));
  is('disposable SSH server has a host key', !!scanLine, true);
  const sshSrv = (await app.ask({ save_ssh_server: { id: '', name: 'Throwaway', host: '127.0.0.1', port: 22, user: 'tester', host_key: scanLine || '', agents: [bob.id] } })).ssh_server;
  is('saved SSH server has pinned fingerprint', [sshSrv.fingerprint.startsWith('SHA256:'), sshSrv.agents.includes(bob.id)], [true, true]);
  is('unreachable server is saved as unchecked', sshSrv.verified, false);
  const boxSshTest = await app.ask({ ssh_test: { id: sshSrv.id, agent: bob.id } });
  is('shielded connection test runs inside the agent computer', boxSshTest.ssh_test?.includes('Connection works from the computer'), true);
  const afterSshTest = (await app.ask('ssh_servers')).ssh_servers.find((x) => x.id === sshSrv.id);
  is('successful test marks the server key checked', afterSshTest.verified, true);
  const unreachable = (await app.ask({ save_ssh_server: { id: '', name: 'Unreachable', host: '192.0.2.1', port: 22, user: 'tester', host_key: scanLine || '', agents: [] } })).ssh_server;
  is('new unreachable server may be saved but stays unchecked', [unreachable.verified, unreachable.host_key.startsWith('ssh-')], [false, true]);
  const serverIpForTest = inspectBox(resource('server'), '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}').trim();
  const closedSrv = (await app.ask({ save_ssh_server: { id: '', name: 'Closed network', host: serverIpForTest, port: 22, user: 'tester', host_key: scanLine || '', agents: [bob.id] } })).ssh_server;
  const closedTest = await app.ask({ ssh_test: { id: closedSrv.id, agent: bob.id } });
  is('closed network test explains which switch to turn on', [closedTest.refused?.other?.includes('own network is closed') || closedTest.refused?.other?.includes('Own network open'), closedTest.ssh_test], [true, undefined]);
  is('SSH error has no command prefix', [closedTest.refused?.other?.includes('smidvi:'), closedTest.refused?.other?.includes('ssh:')], [false, false]);
  out = await runBox(bob, `ssh -o BatchMode=yes -o ConnectTimeout=5 ${sshSrv.id} 'echo ssh-ok'`);
  is('agent uses its key through the box SSH config', [out.status, out.stdout.trim()], [0, 'ssh-ok']);
  out = await runBox(bob, 'stat -c %a ~/.ssh/id_ed25519; grep -c StrictHostKeyChecking ~/.ssh/config');
  const [keyMode, strictCount] = out.stdout.trim().split(/\s+/);
  is('SSH key file is private and host key checking is strict', [keyMode, Number(strictCount) >= 1], ['600', true]);
  const noSsh = await makeAgent('No SSH');
  is('SSH test refuses an agent not on the server', await app.ask({ ssh_test: { id: sshSrv.id, agent: noSsh.id } }), { refused: { other: 'this agent may not use this SSH server' } });
  is('shielded sudo is not on the real computer', (await use('sudo', { command: 'echo no' })).startsWith('wrong'), true);

  // A stale key file left by a crash is cleaned when boxes starts again.
  sh(`docker exec ${resource('boxes')} sh -c 'echo OLD > /boxes/env-stale'`);
  const instance = shQuiet(`docker exec ${resource('boxes')} cat /boxes/instance`);
  // A measuring container that stays behind when boxes stops halfway a measurement.
  const leftMeasure = (id) => sh(`docker create --label smidvi.measure=${id} --label smidvi.instance=${instance} --entrypoint /usr/bin/du --mount type=volume,source=${imagePrefix}-${instance}-${id}-home,destination=/home/agent,readonly ${boxImage} -sb /home/agent`).trim();
  const staleMeasure = leftMeasure(kim.id);
  sh(`docker restart ${resource('boxes')}`);
  await wait(700);
  is('stale measuring container cleaned on start', shQuiet(`docker ps -aq --no-trunc`).includes(staleMeasure), false);
  is('stale env file cleaned on start', shQuiet(`docker exec ${resource('boxes')} sh -c 'test -e /boxes/env-stale && echo yes || echo no'`), 'no');

  // Deleting in full mode still removes an old computer if boxes is reachable.
  const old = await makeAgent('Old');
  is('old starts a box', [text(await app.talk(old.chat, 'hi')), (await app.ask({ computer: { agent: old.id } })).computer.exists], ['You said: hi', true]);
  const oldBox = boxOf(old.id);
  const oldVol = `${imagePrefix}-${shQuiet(`docker exec ${resource('boxes')} cat /boxes/instance`)}-${old.id}-home`;
  is('full rights chosen', await app.ask({ set_rights: { mode: 'full' } }), 'done');
  is('delete old in full mode', await app.ask({ delete_agent: { id: old.id } }), 'done');
  is('old container removed in full mode', shQuiet(`docker ps -a --format '{{.Names}}'`).includes(oldBox), false);
  is('old volume removed in full mode', shQuiet(`docker volume ls -q`).includes(oldVol), false);
  is('shielded again', await app.ask({ set_rights: { mode: 'shielded' } }), 'done');

  // Full mode: test a saved SSH server from the server itself, including host key checking.
  is('full rights for the SSH test', await app.ask({ set_rights: { mode: 'full' } }), 'done');
  sh(`docker run -d --name ${resource('ssh2')} ${sshImage}`);
  sh(`docker cp ${runRoot}/authorized_keys ${resource('ssh2')}:/home/tester/.ssh/authorized_keys`);
  sh(`docker exec ${resource('ssh2')} chown -R tester:tester /home/tester/.ssh`);
  await wait(500);
  const sshIp2 = inspectBox(resource('ssh2'), '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}').trim();
  const hk = (await app.ask({ ssh_host_key: { host: sshIp2, port: 22 } })).ssh_host_key;
  is('host key can be fetched before saving', [/^(ssh-|ecdsa-sha2-)/.test(hk.host_key), hk.fingerprint.startsWith('SHA256:')], [true, true]);
  const fullSsh = (await app.ask({ save_ssh_server: { id: '', name: 'Full SSH', host: sshIp2, port: 22, user: 'tester', host_key: hk.host_key, agents: [bob.id] } })).ssh_server;
  is('saved reachable server is verified', fullSsh.verified, true);
  sh(`docker exec ${resource('server')} sh -c 'mkdir -p ~/.ssh && printf "Host *\n  ProxyCommand false\n  User wronguser\n" > ~/.ssh/config'`);
  const tested = await app.ask({ ssh_test: { id: fullSsh.id, agent: bob.id } });
  is('full mode test ignores the user ssh config', tested.ssh_test?.includes('Connection works'), true);
  is('SSH test refuses an agent not allowed', await app.ask({ ssh_test: { id: fullSsh.id, agent: kim.id } }), { refused: { other: 'this agent may not use this SSH server' } });
  is('wrong host key is refused', await app.ask({ save_ssh_server: { ...fullSsh, host_key: bobSsh.public } }), { refused: { other: 'the host key does not match what the server offers; check the fingerprint' } });
  is('percent in host or user is refused', [await app.ask({ save_ssh_server: { ...fullSsh, id: '', host: 'bad%host' } }), await app.ask({ save_ssh_server: { ...fullSsh, id: '', host: sshIp2, user: 'bad%user' } })], [{ refused: { other: 'the SSH server address is not valid' } }, { refused: { other: 'the SSH user name is not valid' } }]);
  // Removing an agent takes the server out of its running config on the next turn.
  await app.talk(bob.chat, 'hi');
  await app.ask({ save_ssh_server: { ...fullSsh, agents: [] } });
  m = await app.talk(bob.chat, 'run cat "$AGENT_SSH_CONFIG" | grep -c ' + fullSsh.id + ' || true');
  const cfgRaw = text(m);
  if (!cfgRaw.trim().startsWith('{')) throw new Error('config check failed: ' + cfgRaw + ' / ' + notice(m));
  is('removing an agent updates its SSH config on the next turn', JSON.parse(cfgRaw).stdout.trim(), '0');
  shQuiet(`docker rm -f ${resource('ssh')} ${resource('ssh2')}`);

  // Deleting an agent removes its computer and volume.
  const kimBox = boxOf(kim.id);
  const kimVol = `${imagePrefix}-${shQuiet(`docker exec ${resource('boxes')} cat /boxes/instance`)}-${kim.id}-home`;
  leftMeasure(kim.id);
  is('delete kim', await app.ask({ delete_agent: { id: kim.id } }), 'done');
  is('kim container removed', shQuiet(`docker ps -a --format '{{.Names}}'`).includes(kimBox), false);
  is('kim volume removed', shQuiet(`docker volume ls -q`).includes(kimVol), false);
  app.close();
}

try {
  await runTests();
} catch (e) {
  wrong.push(e.stack ?? String(e));
} finally {
  try { hostListener.close(); } catch {}
  if (!process.env.SMIDVI_TEST_KEEP) {
    cleanAll();
    shQuiet(`docker image rm ${boxImage} ${box2Image} ${ctlImage} ${sshImage}`);
    shQuiet(`rm -rf ${root}`);
  } else {
    console.log(`kept build in ${root}, server on ${base}`);
  }
}
for (const w of wrong) console.log(`WRONG ${w}`);
  if (wrong.length) console.log(shQuiet(`docker logs ${resource('server')} 2>&1`).slice(-2500));
console.log(`${good} good, ${wrong.length} wrong`);
process.exit(wrong.length ? 1 : 0);
