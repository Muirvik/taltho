// The mailbox of the owner against a real IMAP and SMTP server. Start it with test/mail.sh.
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { createServer } from 'node:net';
import { connect } from 'node:tls';

const program = process.argv[2] ?? 'target/debug/smidvi';
const here = new URL('.', import.meta.url).pathname;
const root = mkdtempSync(`${tmpdir()}/smidvi-mail-`);
const port = await new Promise((r) => { const s = createServer().listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => r(port)); }); });
const [imap, smtp] = [Number(process.env.IMAP_PORT), Number(process.env.SMTP_PORT)];
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
let good = 0;
const wrong = [];
if (process.env.TRACE) setInterval(() => console.error(new Date().toISOString(), at, good, wrong), 4000).unref();
let at = '';
const is = (what, a, b = true) => { JSON.stringify(a) === JSON.stringify(b) ? good++ : wrong.push(`${what}: ${JSON.stringify(a)?.slice(0, 500)} instead of ${JSON.stringify(b)}`); };
mkdirSync(`${root}/web`);
mkdirSync(`${root}/home`);
writeFileSync(`${root}/web/index.html`, '<p>Smidvi');
writeFileSync(`${root}/smidvi.toml`, `listen = "127.0.0.1:${port}"\ndata = "${root}/data"\nweb = "${root}/web"\nzone = "Europe/Amsterdam"\ntrusted_proxy = "127.0.0.1"\n[[brain]]\nid = "plain"\nname = "plain"\ncommand = "${process.execPath}"\nargs = ["${here}brain.mjs"]\n`);
const base = `http://127.0.0.1:${port}`;
let log = '';
const ca = readFileSync(process.env.SSL_CERT_FILE);

/** Delivers a raw message the way another server would. */
async function deliver(raw) {
  const s = connect({ host: 'localhost', port: smtp, ca });
  let text = '';
  s.on('data', (d) => (text += d));
  const heard = async (code) => {
    for (let i = 0; i < 500; i++) {
      const last = text.match(/^(\d{3}) .*$/m);
      if (last) { text = ''; if (last[1] !== code) throw new Error(last[0]); return; }
      await wait(10);
    }
    throw new Error(`no ${code}`);
  };
  await heard('220');
  for (const [line, code] of [['EHLO test', '250'], ['MAIL FROM:<kim@example.test>', '250'], ['RCPT TO:<sam@example.test>', '250'], ['DATA', '354'], [raw.replace(/\n/g, '\r\n') + '\r\n.', '250'], ['QUIT', '221']]) { s.write(line + '\r\n'); await heard(code); }
  s.end();
}

let server;
try {
  server = spawn(program, ['serve', `${root}/smidvi.toml`], { env: { HOME: `${root}/home`, PATH: process.env.PATH, SSL_CERT_FILE: process.env.SSL_CERT_FILE } });
  for (const s of [server.stdout, server.stderr]) s.on('data', (d) => (log += d));
  for (let i = 0; i < 200 && !(await fetch(`${base}/health`).then((r) => r.ok, () => false)); i++) await wait(25);
  const made = await fetch(`${base}/api/setup`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: readFileSync(`${root}/data/setup-code`, 'utf8'), mode: 'full', name: 'Sam', password: 'long enough', device: 'Test' }) });
  const ws = new WebSocket(`${base.replace('http', 'ws')}/ws`, { headers: { cookie: made.headers.get('set-cookie').split(';')[0] } });
  const waiting = new Map();
  let next = 1;
  ws.addEventListener('message', ({ data }) => { const m = JSON.parse(data); if (m.event) return; const s = m.answer ?? m.refused; waiting.get(s.id)(m.answer ? s.answer : { refused: s.why }); });
  ws.addEventListener('close', () => { for (const r of waiting.values()) r({ refused: 'closed' }); });
  await new Promise((r) => ws.addEventListener('open', r));
  const ask = (a) => (at = JSON.stringify(a).slice(0, 90), 0) || new Promise((r) => { waiting.set(next, r); ws.send(JSON.stringify({ id: next++, ask: a })); });

  const box = { id: '', name: 'Sam', address: 'sam@example.test', user: '', imap_host: 'localhost', imap_port: imap, smtp_host: 'localhost', smtp_port: smtp };
  for (let i = 0; i < 12; i++) { const r = await ask({ save_mail_account: { account: box, password: 'geheim123' } }); if (!JSON.stringify(r).includes('closed the connection') && !JSON.stringify(r).includes('refused')) break; if (i === 11) is('the mailbox opens', r, 'ok'); await wait(500); }
  const list = (await ask('mail_accounts')).mail_accounts;
  is('the mailbox is kept without its password', [list?.length, JSON.stringify(list).includes('geheim123')], [1, false]);
  const wrongPassword = await ask({ save_mail_account: { account: { ...box, address: 'tom@example.test' }, password: 'nope' } });
  is('a wrong password is not kept', [!!wrongPassword.refused, (await ask('mail_accounts')).mail_accounts.length], [true, 1]);
  const moved = await ask({ save_mail_account: { account: { ...list[0], imap_host: 'evil.example.test' }, password: '' } });
  is('a stored password never goes to another server', moved.refused?.other?.includes('password again'), true);
  const account = list[0].id;
  const raw = (n, more = '') => `From: =?utf-8?q?Kim_J=C3=B3zef?= <kim@example.test>\nTo: sam@example.test\nSubject: Rekening ${n}\nDate: Fri, 1 Jan 2027 10:0${n % 10}:00 +0100\nMessage-ID: <m${n}@example.test>\n${more}`;
  for (let n = 1; n <= 3; n++) await deliver(raw(n, 'Content-Type: text/plain; charset=utf-8\n\nHallo, dit is bericht ' + n));
  await deliver(raw(4, 'MIME-Version: 1.0\nContent-Type: multipart/mixed; boundary=b\n\n--b\nContent-Type: text/html; charset=utf-8\n\n<p>Betaal <b>vandaag</b></p><script>alert(1)</script>\n--b\nContent-Type: application/pdf; name="nota.pdf"\nContent-Disposition: attachment; filename="nota.pdf"\nContent-Transfer-Encoding: base64\n\naGVsbG8=\n--b--'));
  const view = async (more = {}) => (await ask({ mail: { account, query: '', before: null, ...more } }));
  let v = (await view()).mail;
  is('four messages, the newest first', [v?.total, v?.unread, v?.heads.map((h) => h.subject)], [4, 4, ['Rekening 4', 'Rekening 3', 'Rekening 2', 'Rekening 1']]);
  is('names are readable', v.heads[0].from, 'Kim Józef');
  is('older than', (await view({ before: v.heads[1].uid })).mail.heads.length, 2);
  is('search', (await view({ query: 'bericht 2' })).mail?.heads.map((h) => h.subject), ['Rekening 2']);
  const got = await ask({ mail_message: { account, uid: v.heads[0].uid } });
  if (got.refused) throw new Error(JSON.stringify(got));
  const m = got.mail_message;
  is('html becomes text and nothing runs', [m.text.includes('Betaal'), m.text.includes('alert'), m.files.map((f) => f.name)], [true, false, ['nota.pdf']]);
  v = (await view()).mail;
  is('reading marks it', [v.unread, v.heads[0].seen], [3, true]);
  is('unread again', [await ask({ mark_mail: { account, uid: v.heads[0].uid, action: 'unread' } }), (await view()).mail.unread], ['done', 4]);
  // Another device reads and unreads one message while this one searches. The server may tell that in between.
  const flips = (async () => { for (let i = 0; i < 24; i++) await ask({ mark_mail: { account, uid: v.heads[0].uid, action: i % 2 ? 'unread' : 'read' } }); })();
  const strange = [];
  const looks = Array.from({ length: 3 }, async () => { for (let i = 0; i < 12; i++) {
    const seen = (await view({ query: 'bericht 2' })).mail?.heads.map((h) => h.subject);
    if (JSON.stringify(seen) !== '["Rekening 2"]') strange.push(seen ?? 'none');
    const one = await ask({ mail_message: { account, uid: v.heads[0].uid } });
    if (!one.mail_message?.text.includes('Betaal')) strange.push(one);
  } });
  await Promise.all([flips, ...looks]);
  is('news about other messages is not a message', strange, []);
  await ask({ mark_mail: { account, uid: v.heads[0].uid, action: 'unread' } });
  is('no trash, nothing moved', [!!(await ask({ mark_mail: { account, uid: v.heads[0].uid, action: 'trash' } })).refused, (await view()).mail.total], [true, 4]);
  const s = connect({ host: 'localhost', port: imap, ca });
  let heard = '';
  s.on('data', (d) => (heard += d));
  for (const [line, want] of [['a LOGIN sam@example.test geheim123', 'a OK'], ['b CREATE Trash', 'b OK'], ['c LOGOUT', 'c OK']]) { s.write(`${line}\r\n`); for (let i = 0; i < 200 && !heard.includes(want); i++) await wait(10); }
  const old = v.heads[3].uid;
  is('with a trash it moves', [await ask({ mark_mail: { account, uid: old, action: 'trash' } }), (await view()).mail.heads.map((h) => h.subject)], ['done', ['Rekening 4', 'Rekening 3', 'Rekening 2']]);
  const sent = await ask({ send_mail: { account, to: 'sam@example.test', cc: '', subject: 'Re: Rekening 4', text: 'Dank je, geregeld.\nGroet', answers: v.heads[0].uid } });
  is('an answer is sent', sent, 'done');
  v = (await view()).mail;
  is('it arrives, and the first is marked', [v.heads[0].subject, v.heads[1].answered], ['Re: Rekening 4', true]);
  is('a bad address', !!(await ask({ send_mail: { account, to: 'not an address', cc: '', subject: 'x', text: 'y', answers: null } })).refused, true);
  const agent = (await ask({ save_agent: { id: '', name: 'Post', brain: 'plain' } })).agent;
  const chat = (await ask({ mail_to_agent: { account, uid: v.heads[1].uid, agent: agent.id, task: 'context: vat samen' } })).chat;
  let messages = [];
  for (let i = 0; i < 200 && !messages.some((x) => x.author.agent && x.state === 'done'); i++) { await wait(30); messages = (await ask({ messages: { chat: chat.id } })).messages.list; }
  is('an agent gets the message as data', [chat.title, messages[0].parts[1].text.includes('Betaal'), messages.at(-1).state], ['Rekening 4', true, 'done']);
  is('delete asks first', [!!(await ask({ delete_mail_account: { id: account, confirm: false } })).refused, (await ask({ delete_mail_account: { id: account, confirm: true } })).mail_accounts], [true, []]);
  is('no password in the log', log.includes('geheim123'), false);
} catch (e) { wrong.push(`${e.stack}\n${log.slice(-800)}`); } finally { server?.kill('SIGKILL'); rmSync(root, { recursive: true, force: true }); }
console.log(`${good} good, ${wrong.length} wrong`);
for (const w of wrong) console.log(`- ${w}`);
process.exit(wrong.length ? 1 : 0);
