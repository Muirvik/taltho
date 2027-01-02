// Run with Node 26 and CHROME pointing to a Chromium executable.
// node test/languages.mjs web/dist output-folder target/release/smidvi
import { resolve } from 'node:path';
import { randomBytes } from 'node:crypto';
import { createServer } from 'node:http';
import { spawn } from 'node:child_process';
import { mkdirSync, readFileSync, rmSync, writeFileSync, mkdtempSync } from 'node:fs';
const [web, out, program] = process.argv.slice(2).map(x=>resolve(x));
const repo = resolve(import.meta.dirname,'..');
const root = mkdtempSync('/tmp/smidvi-ui-');
const probe = createServer();
await new Promise(r=>probe.listen(0,'127.0.0.1',r));
const port = probe.address().port;
await new Promise(r=>probe.close(r));
const base = `http://127.0.0.1:${port}`;
mkdirSync(out, { recursive: true });
writeFileSync(root + '/smidvi.toml', `listen = "127.0.0.1:${port}"\ndata = "${root}/data"\nweb = "${web}"\nzone = "Europe/Dublin"\ntrusted_proxy = "127.0.0.1"\n[rights]\nmode = "full"\ncontainer = true\n[work]\nmost = 3\nhops = 3\n[push]\npublic_url = ""\n[[brain]]\nid = "plain"\nname = "Plain"\ncommand = "${process.execPath}"\nargs = ["${repo}/test/brain.mjs"]\n[[brain]]\nid = "codex"\nname = "Codex"\ncommand = "${process.execPath}"\nargs = ["${repo}/test/brain.mjs"]\nenv = { FAKE = "pool" }\n`);
const server = spawn(program, ['serve', root + '/smidvi.toml'], { cwd: root, env: { HOME: root, PATH: '/usr/local/bin:/usr/bin:/bin', ...(process.env.SSL_CERT_FILE ? { SSL_CERT_FILE: process.env.SSL_CERT_FILE } : {}) }, stdio: ['ignore', 'ignore', 'pipe'] });
server.stderr.resume();
const nap = ms => new Promise(r => setTimeout(r, ms));
const browser = spawn(process.env.CHROME || 'chromium', ['--remote-debugging-port=0', ...(process.env.CHROME_TEST_CONTAINER==='1'?['--no-sandbox']:[]), '--disable-gpu', `--user-data-dir=${root}/browser`, 'about:blank']);
const stop = () => { server.kill('SIGKILL'); browser.kill('SIGKILL'); setTimeout(() => { try { rmSync(root, { recursive: true, force: true }); } catch {} process.exit(process.exitCode ?? 0); }, 300); };
process.on('uncaughtException', e => { console.error(e.name, 'UI check failed',e.stack.split('\n').slice(1,4)); process.exitCode = 1; stop(); });
const ws0 = await new Promise(r => browser.stderr.on('data', d => { const m = /ws:\S+/.exec(d); if (m) r(m[0]); }));
const host = new URL(ws0).host;
for (let i = 0; i < 100 && !(await fetch(base + '/health').then(r => r.ok, () => false)); i++) await nap(50);
const code = readFileSync(root + '/data/setup-code', 'utf8').trim();

async function tab() {
  const info = await (await fetch(`http://${host}/json/new?about:blank`, { method: 'PUT' })).json();
  const ws = new WebSocket(info.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
  let n = 0; const wait = new Map(), errors = [];
  ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id) wait.get(m.id)?.(m.result ?? m.error); else if (/exceptionThrown/.test(m.method)) errors.push(m.params.exceptionDetails.exception?.description); else if (/entryAdded/.test(m.method) && m.params.entry.level === 'error') errors.push(m.params.entry.text + ' ' + (m.params.entry.url ?? '')); };
  const call = (method, params = {}) => new Promise(r => { wait.set(++n, r); ws.send(JSON.stringify({ id: n, method, params })); });
  const js = async x => { const r = await call('Runtime.evaluate', { expression: x, awaitPromise: true, returnByValue: true }); if (r.exceptionDetails) throw new Error(x.slice(0, 120) + ': ' + r.exceptionDetails.exception?.description); return r.result?.value; };
  const until = async (x, ms = 12000) => { for (const end = Date.now() + ms; Date.now() < end; await nap(40)) if (await js(x).catch(() => false)) return true; return false; };
  await Promise.all(['Page', 'Runtime', 'Log'].map(d => call(d + '.enable')));
  return { call, js, until, errors, shot: async f => writeFileSync(`${out}/${f}.png`, Buffer.from((await call('Page.captureScreenshot', { format: 'png' })).data, 'base64')) };
}
const expected={
 nl:['Welkom bij Smidvi','Voorkeuren','Opslaan','Waar staat Smidvi?'],
 en:['Welcome to Smidvi','Preferences','Save','Where is Smidvi?'],
 de:['Willkommen bei Smidvi','Voreinstellungen','Speichern','Wo ist Smidvi?'],
 fr:['Bienvenue dans Smidvi','Préférences','Enregistrer','Où est Smidvi'],
 es:['Te damos la bienvenida a Smidvi','Preferencias','Guardar','¿Dónde está Smidvi?']
};
const hasText=(selector,word)=>'document.querySelector('+JSON.stringify(selector)+')?.innerText.includes('+JSON.stringify(word)+')';
const first = await tab();
await first.call('Page.navigate', { url: base + '/' });
await first.until(`!!document.querySelector('.door')`);
const checkExpr=async x=>{if(!await first.until(x,8000))throw Error(x)}
await first.call('Emulation.setDeviceMetricsOverride',{width:320,height:675,deviceScaleFactor:1,mobile:true})
await checkExpr("document.querySelectorAll('.door-language button').length===5")
for (let l of ['fr','es','de','en','nl']){
 await first.js("document.querySelector('.door-language button[lang="+l+"]').click()")
 await checkExpr("document.documentElement.lang==='"+l+"' && document.documentElement.scrollWidth<=innerWidth")
 await checkExpr(hasText('main',expected[l][0]))
 console.log('setup',l,await first.js("document.querySelector('main').innerText.slice(0,98)"))
}
await first.shot('door-nl')
await first.js("localStorage.removeItem('language')")
await first.js(`fetch('/api/setup',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({name:'Tester',device:'UI',password:${JSON.stringify(randomBytes(18).toString('hex'))},code:${JSON.stringify(code)},mode:'full'})}).then(r=>{if(!r.ok)throw Error('setup')})`);
const {call,js,until,errors,shot}=first;
await call('Page.navigate',{url:base+'/settings/preferences'});
const wait=async x=>{if(!await until(x,7000))throw Error(x+" "+errors.join().slice(-300)+" "+await js('document.body.innerText.slice(0,250)'))}
const sel="document.querySelector('select[name=language]')";
await wait(sel); await nap(500);await wait(sel)
for(const l of ['nl','de','fr','es','en']){
 console.log('before',await js('[document.documentElement.lang,localStorage.language,'+sel+'.value]'))
 await js(`{let s=${sel};s.value='${l}';s.dispatchEvent(new Event('change',{bubbles:true}));s.form.requestSubmit()}`)
 await nap(500);
 await wait(`${sel} && document.documentElement.lang==='${l}'`)
 await call('Page.reload'); await nap(300);await wait(`${sel}?.value==='${l}'&&document.documentElement.lang==='${l}'`)
 console.log(l,await js('document.body.innerText.slice(0,240)'))
 await wait("document.documentElement.scrollWidth<=innerWidth && !document.body.innerText.includes('▁')")
 await shot('prefs-'+l)
 await js("localStorage.removeItem('language')")
 await call('Page.reload')
 await nap(400)
 await wait(sel+"?.value==='"+l+"' && document.documentElement.lang==='"+l+"' && localStorage.language==='"+l+"'")
 await wait(hasText('body',expected[l][1])+' && '+hasText('body',expected[l][2]))
 console.log('restored',l)

}
// Regional system tags must resolve to a supported language on every load.
await call('Page.addScriptToEvaluateOnNewDocument',{source:"Object.defineProperty(navigator,'language',{get:()=> 'de-AT'})"});
await js(`{let s=${sel};s.value='system';s.dispatchEvent(new Event('change',{bubbles:true}));s.form.requestSubmit()}`)
await wait(sel+"?.value==='system' && document.documentElement.lang==='de' && localStorage.language==='system'")
await call('Page.reload')
await nap(400)
await wait(sel+"?.value==='system' && document.documentElement.lang==='de' && document.body.innerText.includes('Speichern')")
console.log('system de-AT OK')
if (errors.length) throw Error('Browser errors');
const local = createServer((req,res)=>{
 const file = req.url==='/'?'index.html':req.url.slice(1);
 if(!/^[a-zA-Z0-9._-]+\.(html|css|js|png|woff2)$/.test(file)){res.writeHead(404);res.end();return}
 try{
   const data=readFileSync(resolve(repo,'desktop/dist',file));
   res.setHeader('content-type',({'html':'text/html','js':'text/javascript','css':'text/css','png':'image/png','woff2':'font/woff2'})[file.split('.').pop()]);
   res.end(data)
 }catch{res.writeHead(404);res.end()}
});
await new Promise(r=>local.listen(0,'127.0.0.1',r));
await call('Page.addScriptToEvaluateOnNewDocument',{source:"window.__TAURI__={core:{invoke:async (key,args)=>{if(key==='wizard_language')window.saved=args.language;return {lang:'en',docker:{available:true,image:true},programs:[]}}}}"});
await call('Page.navigate',{url:'http://127.0.0.1:'+local.address().port+'/'});
await wait("!!document.querySelector('#choose-title')?.textContent");
for(const lang of ['nl','de','es','fr','en']){
  await js("{let s=document.querySelector('#lang');s.value='"+lang+"';s.dispatchEvent(new Event('change'))}");
  await wait("window.saved==='"+lang+"' && document.documentElement.lang===window.saved");
  await call('Page.reload'); await nap(350);
  await wait("document.documentElement.lang==='"+lang+"' && document.querySelector('#lang')?.value==='"+lang+"'");
  await wait(hasText('#choose-title',expected[lang][3]))
  console.log('wizard',lang,await js("document.querySelector('#choose-title').textContent"));
  await shot('desktop-'+lang)
}
local.close();
console.log(errors.map(e=>e.slice(0,125)));if(errors.some(e=>!e.includes('favicon.ico')))throw Error('Desktop browser errors: '+errors.join(','));
console.log('PASS');
stop()

