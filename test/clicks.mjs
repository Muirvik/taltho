// node test/clicks.mjs <web folder> <output folder> <program>: uses the main screens the way a person does.
// Needs Node 26. CHROME points to a Chromium. Every step waits for its result, so a busy computer
// makes the test slower and never wrong.
import { spawn } from 'node:child_process';
import { resolve } from 'node:path';
import { createServer } from 'node:http';
import { mkdirSync, readFileSync, rmSync, writeFileSync, mkdtempSync } from 'node:fs';
const [web, out, program] = process.argv.slice(2).map(x => resolve(x));
const repo = resolve(import.meta.dirname, '..');
const free = createServer();
await new Promise(r => free.listen(0, '127.0.0.1', r));
const root = mkdtempSync('/tmp/smidvi-clicks-'), port = free.address().port, base = `http://127.0.0.1:${port}`;
await new Promise(r => free.close(r));
mkdirSync(out, { recursive: true });
writeFileSync(root + '/smidvi.toml', `listen = "127.0.0.1:${port}"\ndata = "${root}/data"\nweb = "${web}"\nzone = "Europe/Dublin"\ntrusted_proxy = "127.0.0.1"\n[rights]\nmode = "full"\ncontainer = true\n[work]\nmost = 3\nhops = 3\n[push]\npublic_url = ""\n[[brain]]\nid = "plain"\nname = "Plain"\ncommand = "${process.execPath}"\nargs = ["${repo}/test/brain.mjs"]\n[[brain]]\nid = "codex"\nname = "Codex"\ncommand = "${process.execPath}"\nargs = ["${repo}/test/brain.mjs"]\nenv = { FAKE = "pool" }\n`);
const server = spawn(program, ['serve', root + '/smidvi.toml'], { cwd: root, env: { HOME: root, PATH: '/usr/local/bin:/usr/bin:/bin' }, stdio: ['ignore', 'ignore', 'pipe'] });
let log = ''; server.stderr.on('data', d => log += d);
const nap = ms => new Promise(r => setTimeout(r, ms));
const browser = spawn(process.env.CHROME || 'chromium', [// Every step has its own tab. Keep timers and animations running in all of them.
  '--disable-background-timer-throttling', '--disable-renderer-backgrounding', '--disable-backgrounding-occluded-windows', '--remote-debugging-port=0', ...(process.env.CHROME_TEST_CONTAINER === '1' ? ['--no-sandbox'] : []), '--disable-gpu', `--user-data-dir=${root}/browser`, 'about:blank']);
const stop = () => { server.kill('SIGKILL'); browser.kill('SIGKILL'); setTimeout(() => { try { rmSync(root, { recursive: true, force: true }); } catch {} process.exit(process.exitCode ?? 0); }, 300); };
process.on('uncaughtException', e => { console.error(e, log.slice(-800)); process.exitCode = 1; stop(); });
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
  const js = async x => { const r = await call('Runtime.evaluate', { expression: x, awaitPromise: true, returnByValue: true }); if (!r || r.code) throw new Error('browser: ' + r?.message); if (r.exceptionDetails) throw new Error(x.slice(0, 120) + ': ' + r.exceptionDetails.exception?.description); return r.result?.value; };
  const until = async (x, ms = 30000) => { for (const end = Date.now() + ms; Date.now() < end; await nap(40)) if (await js(x).catch(() => false)) return true; return false; };
  await Promise.all(['Page', 'Runtime', 'Log'].map(d => call(d + '.enable')));
  await call('Page.addScriptToEvaluateOnNewDocument', { source: `try{localStorage.setItem('language','nl');localStorage.setItem('motion.boot','off')}catch{}
    window.asked=0;{const send=WebSocket.prototype.send,mine=new WeakMap();WebSocket.prototype.send=function(x){let id;try{id=JSON.parse(x).id}catch{}if(id!==undefined){if(!mine.has(this)){const open=new Set();mine.set(this,open);this.addEventListener('message',({data})=>{try{const m=JSON.parse(data),s=m.answer??m.refused;if(s&&open.delete(s.id))asked--}catch{}});this.addEventListener('close',()=>{asked-=open.size;open.clear()})}mine.get(this).add(id);asked++}return send.call(this,x)}}` });
  return { call, js, until, errors, shot: async f => writeFileSync(`${out}/${f}.png`, Buffer.from((await call('Page.captureScreenshot', { format: 'png' })).data, 'base64')) };
}
const first = await tab();
await first.call('Page.navigate', { url: base + '/' });
await first.until(`!!document.querySelector('.door')`);
await first.js(`fetch('/api/setup',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({name:'Tester',device:'UI',password:'test-password-12345',code:${JSON.stringify(code)},mode:'full'})}).then(r=>{if(!r.ok)throw Error('setup')})`);
// Fill it the way a real owner would.
const seeded = await first.js(`(async()=>{
  const ws=new WebSocket(location.origin.replace('http','ws')+'/ws'),w=new Map(),ev=[];let n=0;
  await new Promise(r=>ws.onopen=r);
  ws.onmessage=({data})=>{const m=JSON.parse(data);if(m.event)ev.push(m.event);else{const s=m.answer??m.refused;w.get(s.id)?.(m.answer?s.answer:{refused:s.why})}};
  const ask=a=>new Promise(r=>{w.set(++n,r);ws.send(JSON.stringify({id:n,ask:a}))});
  const nap=ms=>new Promise(r=>setTimeout(r,ms));
  const people=[['Genie','Bouwt en onderhoudt servers','#e08a3c','crown',true],['Henry','Controleert alles nog een keer, ook als niemand erom vroeg','#6c86ea','glasses',false],['Deeper','Zoekt oorzaken','#38a889','headphones',true],['Magnum','IJs, orde en discipline','#cf6bc4','wizard',true],['Wolfeschlegelsteinhausen Bergerdorff','','#8b8f98','none',false],['Bo','','#c9a227','beanie',false],['Zed','Tuin en huis','#6fae4f','flower',false],['Ada','Rekent','#9a75e6','top_hat',false],['Pip','Muziek','#e5675c','bow_tie',false],['Kit','Sport','#3d9fd1','cap',true]];
  const a=[];for(const [name,role,color,accessory,glow] of people){const r=await ask({save_agent:{name,role,color,accessory,glow,brain:'plain',trust:'allow'}});if(!r.agent)throw Error(JSON.stringify(r));a.push(r.agent)}
  const sub=(await ask({save_agent:{name:'Loper',role:'Zoekt dingen op',brain:'plain',parent:a[0].id,color:'#e5675c',accessory:'shades',fallbacks:[{brain:'plain',options:{model:'large'},local_login:false}]}})).agent;
  const room=(await ask({save_chat:{kind:'room',title:'Verbouwing en planning',members:[a[0].id,a[1].id,a[2].id]}})).chat;
  await nap(300);
  const start=(await ask('start')).start,chat=start.chats.find(c=>c.members[0]===a[0].id&&c.kind==='direct');
  const say=async(c,text)=>{await ask({send:{id:Math.random().toString(16).slice(2)+'abcdef',chat:c,text,files:[]}});await nap(700)};
  await say(chat.id,'Hoe staat de server ervoor? Graag kort.');await say(chat.id,'chart-demo');await say(chat.id,'Dank je, en morgen weer.');await say(room.id,'Wie pakt de badkamer op?');
  const extra=[await ask({save_memory:{text:'Koffie zonder suiker.',agent:null}}),await ask({save_routine:{name:'Ochtendoverzicht',prompt:'Vat het nieuws samen',agent:a[0].id,on:true,when:{daily:{hour:8,minute:0,days:[1,2,3,4,5]}}}})];
  const flow=await ask({save_workflow:{id:'',name:'Nieuwsbrief maken',description:'Schrijven, nakijken en afronden',steps:[{agent:a[0].id,prompt:'Schrijf een eerste versie.',ask_first:false},{agent:a[1].id,prompt:'Controleer de tekst.',ask_first:true}]}});
  const ran=await ask({run_workflow:{id:flow.workflow.id,input:'Onderwerp: ijs'}});extra.push(ran);
  for(const name of ['Werk','Prive','Reserve'])extra.push(await ask({account_key:{service:'codex',name,key:'sk-test-'+name+'-0123456789'}}));
  for(const x of extra.slice(-3))if(x.account)await ask({account_limits:{id:x.account.id}});
  await ask({save_routine:{name:'Back-up nakijken',prompt:'Kijk de back-up na',agent:a[1].id,on:true,when:{every:{minutes:90}}}});
  await ask({save_routine:{name:'Maandoverzicht',prompt:'x',agent:a[1].id,on:false,when:{every:{minutes:900}}}});
  await nap(500);
  await ask({save_chat:{kind:'thread',title:'Tegels uitzoeken',members:[a[0].id],parent:room.id}});
  return {chat:chat.id,room:room.id,pool:a[3].id,poolChat:start.chats.find(c=>c.members[0]===a[3].id&&c.kind==='direct').id,sub:sub.id,extra:extra.map(x=>JSON.stringify(x).slice(0,160))};
})()`);

let good=0;const wrong=[];const is=(n,a,b=true)=>{JSON.stringify(a)===JSON.stringify(b)?good++:wrong.push(n+': '+JSON.stringify(a)?.slice(0,300)+' instead of '+JSON.stringify(b))};
// Asks again until it is so, and only then looks at the next thing.
const soon=async(t,n,x,b=true,ms=30000)=>{let a;for(const end=Date.now()+ms;Date.now()<end;await nap(50)){a=await t.js(x).catch(e=>'failed: '+e.message);if(JSON.stringify(a)===JSON.stringify(b))break}is(n,a,b)};
// Does something as soon as it can be done.
const act=async(t,x,ms=30000)=>{for(const end=Date.now()+ms;;await nap(50)){try{return await t.js(x)}catch(e){if(Date.now()>end)throw e}}};
const on=async(url,w=1280,h=900)=>{const t=await tab();await t.call('Emulation.setDeviceMetricsOverride',{width:w,height:h,deviceScaleFactor:1,mobile:w<800});await t.call('Page.navigate',{url:base+url});await t.until(`document.readyState==='complete'&&!!document.querySelector('.side')&&!document.querySelector('.splash')`);await nap(300);
  await t.js(`window.press=(re,root=document)=>{const b=[...root.querySelectorAll('button,a,summary')].filter(x=>x.getClientRects().length).find(x=>re.test(x.textContent.trim())||re.test(x.getAttribute('aria-label')||''));if(!b)throw Error('no '+re);b.click();return true};window.put=(e,v)=>{const s=typeof e==='string'?document.querySelector(e):e;Object.getOwnPropertyDescriptor(Object.getPrototypeOf(s),'value').set.call(s,v);s.dispatchEvent(new Event('input',{bubbles:true}));s.dispatchEvent(new Event('change',{bubbles:true}))};true`);return t};
const errors=[];
const step=async(name,url,w,f)=>{let t;try{t=await on(url,w,w<800?844:900);await f(t)}catch(e){wrong.push(name+': '+(e.message||e));if(t)await t.shot('wrong-'+name)}if(t)errors.push(...t.errors.map(x=>name+': '+x))};
const visit=(t,path)=>t.js(`history.pushState(null,'','${path}');dispatchEvent(new PopStateEvent('popstate'));true`);
// A tab of its own for questions to the server, so a check never depends on what a page shows.
const desk=first;
await desk.js(`(async()=>{const ws=new WebSocket(location.origin.replace('http','ws')+'/ws'),w=new Map();let n=0;await new Promise(r=>ws.onopen=r);ws.onmessage=({data})=>{const m=JSON.parse(data),s=m.answer??m.refused;if(s&&!m.event)w.get(s.id)?.(m.answer?s.answer:{refused:s.why})};window.ask=a=>new Promise(r=>{w.set(++n,r);ws.send(JSON.stringify({id:n,ask:a}))})})()`);
// Waits until the server answered everything this page asked.
const settled=async t=>{for(let calm=0;calm<5;await nap(60))calm=await t.js('window.asked===0')?calm+1:0};
await Promise.all([
step('drawer','/',390,async t=>{
  const closed=`getComputedStyle(document.querySelector('.rail')).visibility==='hidden'`;
  await act(t,`press(/^Menu$/)`);
  await soon(t,'drawer open',`document.querySelector('.rail').getBoundingClientRect().left===0&&document.querySelector('.app > .side').getBoundingClientRect().left>200`);
  await soon(t,'focus in the menu',`document.querySelector('.rail').contains(document.activeElement)`);
  await t.js(`dispatchEvent(new KeyboardEvent('keydown',{key:'Escape'}))`);
  await soon(t,'closed by escape',closed+`&&document.activeElement.className==='menu-key'`);
  await act(t,`press(/^Menu$/)`);
  await t.until(`document.querySelector('.rail').getBoundingClientRect().left===0`);
  await act(t,`document.querySelector('.rail-veil').click()`);
  await soon(t,'closed by the side',closed);
  for(const [name,path] of [['Threads','/threads'],['Planning','/planning'],['Leden','/settings/members'],['Bibliotheek','/files'],['Computers','/computers']]){
    await visit(t,'/');await t.until(`location.pathname==='/'&&`+closed);
    await act(t,`press(/^Menu$/)`);await t.until(`document.querySelector('.rail').getBoundingClientRect().left===0`);
    await act(t,`press(/^${name}$/,document.querySelector('.rail'))`);
    await soon(t,'menu '+name,'location.pathname',path);
  }
  await act(t,`document.querySelector('.me').click()`);await soon(t,'user row','location.pathname','/settings/profile');
}),
step('workflow','/workflows',1280,async t=>{
  const card=`[...document.querySelectorAll('.set-account')].find(x=>x.querySelector('b').textContent==='Test flow')`;
  await t.until(`/Nieuwe workflow/.test(document.body.innerText)`);
  await act(t,`document.querySelector('details[data-key=new] > summary').click()`);
  await act(t,`{const f=document.querySelector('details[data-key=new] form');put(f.querySelector('input[required]'),'Test flow');put(f.querySelector('textarea'),'Zeg hallo');press(/Stap toevoegen/,f)}`);
  await t.until(`document.querySelectorAll('details[data-key=new] form textarea').length===2`);
  await act(t,`{const f=document.querySelector('details[data-key=new] form');put(f.querySelectorAll('textarea')[1],'Zeg dag');const s=f.querySelectorAll('li')[1].querySelector('input[role=switch]');if(!s.checked)s.click()}`);
  await t.until(`document.querySelectorAll('details[data-key=new] form li')[1].querySelector('input[role=switch]').checked`);
  await act(t,`document.querySelector('details[data-key=new] form button[type=submit]').click()`);
  await soon(t,'saved',`[...document.querySelectorAll('details > summary')].some(x=>x.textContent==='Test flow')`);
  await act(t,`{const d=[...document.querySelectorAll('details')].find(x=>x.querySelector('summary').textContent==='Test flow');d.open=true;put(d.querySelector('textarea'),'over ijs');press(/^Starten$/,d)}`);
  await soon(t,'goes to the chat',`location.pathname.startsWith('/chat/')`);
  await soon(t,'waits in words',`/Stap 2 wacht op je akkoord/.test(document.body.innerText)`);
  await act(t,`press(/^Werkstromen$/,document.querySelector('.rail'))`);
  await soon(t,'two waited',`[...document.querySelectorAll('button')].filter(b=>/Akkoord, ga door/.test(b.textContent)).length`,2);
  await act(t,`press(/Akkoord/,${card})`);
  await soon(t,'goes on by itself',`/Klaar/.test(${card}.innerText)`);
  await act(t,`press(/^Gebruiken$/)`);
  await soon(t,'an example fills the form',`document.querySelector('details[data-key=new]').open&&document.querySelector('details[data-key=new] input').value.length>3`);
}),
// An agent is edited while it works on a step: the run says why it stopped and can go on.
step('edited','/workflows',1280,async t=>{
  const card=`[...document.querySelectorAll('.set-account')].find(x=>x.querySelector('b').textContent==='Langzaam werk')`;
  const id=await desk.js(`(async()=>{const a=(await ask('start')).start.agents.find(x=>x.name==='Bo');const w=(await ask({save_workflow:{id:'',name:'Langzaam werk',description:'',steps:[{agent:a.id,prompt:'slow',ask_first:false}]}})).workflow;return (await ask({run_workflow:{id:w.id,input:''}})).workflow_run.chat})()`);
  await desk.until(`(async()=>JSON.stringify(await ask({messages:{chat:'${id}',before:null}})).includes('word3'))()`);
  await desk.js(`(async()=>{const a=(await ask('start')).start.agents.find(x=>x.name==='Bo');const r=await ask({save_agent:{...a,brain:'codex'}});if(!r.agent)throw Error(JSON.stringify(r))})()`);
  await visit(t,'/');await t.until(`location.pathname==='/'`);await visit(t,'/workflows');
  await soon(t,'an edit during a step is explained',`/Mislukt/.test(${card}.innerText)&&/De agent is gewijzigd tijdens deze stap/.test(${card}.innerText)`);
  await act(t,`press(/^Stap opnieuw proberen$/,${card})`);
  await soon(t,'and the step can be done again',`/Klaar/.test(${card}.innerText)`);
}),
step('provider','/settings/providers',1280,async t=>{
  await t.until(`/Codex/.test(document.querySelector('.set-content')?.innerText||'')`);
  await act(t,`[...document.querySelectorAll('.set-content a')].find(a=>a.getAttribute('href')==='/settings/providers/codex').click()`);
  await soon(t,'title',`document.querySelector('.set-scroll h1').textContent`,'Codex');
  const next=`[...document.querySelectorAll('.set-content input[role=switch]')].find(x=>/Volgend bericht/.test(x.getAttribute('aria-label')))`;
  const names=`[...document.querySelectorAll('.set-account b')].map(x=>x.textContent)`;
  await act(t,next+'.click()');await soon(t,'suggestion on',next+'.checked');await settled(t);
  await act(t,`put([...document.querySelectorAll('select')].find(s=>/comprimeren bij/i.test(s.getAttribute('aria-label'))),'200000')`);await settled(t);
  await act(t,`put([...document.querySelectorAll('select')].find(s=>/Verdeling/.test(s.getAttribute('aria-label'))),'in_order')`);await settled(t);
  const was=await t.js(names);await act(t,`press(/^Omlaag$/)`);
  await soon(t,'order changed',names+'.slice(0,2)',[was[1],was[0]]);await settled(t);
  await act(t,`press(/^Pauzeren$/)`);await soon(t,'paused',`/Gepauzeerd/.test(document.querySelector('.set-account').innerText)`);await settled(t);
  await act(t,`{const a=document.querySelector('.set-content form textarea');put(a,'FOO=bar');a.closest('form').querySelector('[type=submit]').click()}`);await settled(t);
  await t.js(`window.old=true;location.reload()`);
  await t.until(`!window.old&&document.querySelector('.set-scroll h1')?.textContent==='Codex'&&!!document.querySelector('.set-account')`);
  await soon(t,'all kept',`[document.querySelector('.set-content form textarea').value,[...document.querySelectorAll('select')].map(s=>s.value).filter(v=>/200000|in_order/.test(v)).sort(),/Gepauzeerd/.test(document.querySelector('.set-account').innerText)]`,['FOO=bar',['200000','in_order'],true]);
}),
step('planning','/planning',820,async t=>{
  await t.until(`document.querySelectorAll('smidvi-page input[role=switch]').length>2`);
  await act(t,`document.querySelector('smidvi-page input[role=switch]').click()`);
  await soon(t,'one more off',`[...document.querySelectorAll('smidvi-page input[role=switch]')].filter(x=>!x.checked).length`,2);
}),
step('mail','/email',390,async t=>{
  await t.until(`!!document.querySelector('smidvi-page input[type=email]')`);
  await soon(t,'icloud known',`[...document.querySelectorAll('smidvi-page input')].some(i=>i.value==='imap.mail.me.com')`);
  await act(t,`{const s=document.querySelector('smidvi-page select');s.value='other';s.onchange();const g=n=>document.querySelector('smidvi-page input[aria-label="'+n+'"]');put(g('IMAP'),'127.0.0.1');put(g('SMTP'),'127.0.0.1');g('IMAP-poort').value=1;put(document.querySelector('input[type=email]'),'a@example.org');put(document.querySelector('smidvi-page input[type=password]'),'secret-word');document.querySelector('smidvi-page form [type=submit]').click()}`);
  await soon(t,'says why not',`(document.querySelector('.set-status')?.textContent||'').length>8`);
  is('no password on the page',await t.js(`/secret-word/.test(document.body.innerText)`),false);
}),
step('market','/marketplace',1280,async t=>{
  await t.until(`/Onderzoeker/.test(document.body.innerText)`);
  await soon(t,'library there',`/skills gevonden/.test(document.body.innerText)`);
  await act(t,`[...document.querySelectorAll('.set-row')].find(x=>/Onderzoeker/.test(x.innerText)).querySelector('button').click()`);
  await soon(t,'new agent opens',`location.pathname.startsWith('/agent/')`);
}),
// This one changes the AI of an agent. It has an agent of its own, because that stops a running answer.
step('pool','/agent/'+seeded.pool,1280,async t=>{
  const pool=`[...document.querySelectorAll('main select option')].find(o=>/pool: alle accounts/.test(o.textContent))`;
  await soon(t,'the pool is a choice',`!!${pool}`);
  await act(t,`{const o=${pool};put(o.closest('select'),o.value)}`);
  await act(t,`press(/^Bewaar$/,document.querySelector('main'))`);
  await desk.until(`(async()=>(await ask('start')).start.agents.find(x=>x.id==='${seeded.pool}').brain==='codex')()`);
  await visit(t,'/chat/${0}'.replace('${0}',seeded.poolChat));await t.until(`!!document.querySelector('.composer textarea')`);
  await act(t,`put('.composer textarea','dag')`);
  await act(t,`{const b=document.querySelector('.composer .round:not([disabled])[type=submit],.composer .round:last-of-type');if(b.disabled)throw Error('not yet');b.click()}`);
  await soon(t,'pool answers',`/\\S/.test([...document.querySelectorAll('.theirs')].at(-1)?.innerText||'')`);
  await t.shot('pool-chat');
})]);
// The sidebar itself, on its own because it changes the menu of every open page.
await step('menu','/',1280,async t=>{
  const other=await on('/'),top=`document.querySelector('.rail a[data-part]').dataset.part`;
  const at=x=>act(t,`(()=>{const r=document.querySelector(${JSON.stringify(x)}).getBoundingClientRect();return [r.x+r.width/2,r.y+r.height/2]})()`);
  const mouse=(type,[x,y],buttons=0)=>t.call('Input.dispatchMouseEvent',{type,x,y,buttons,button:type==='mouseMoved'&&!buttons?'none':'left',clickCount:type==='mouseMoved'?0:1});
  const key=async k=>{for(const type of ['keyDown','keyUp'])await t.call('Input.dispatchKeyEvent',{type,key:k,code:k,windowsVirtualKeyCode:{Home:36}[k]})};
  await mouse('mouseMoved',await at('.rail [data-part=library]'));
  await soon(t,'a part explains itself',`document.querySelector('.peek')?.innerText.includes('Bibliotheek')`);
  const from=await at('.rail [data-part=email]'),to=await at('.rail [data-part=chats]');to[1]-=7;
  await mouse('mousePressed',from,1);await mouse('mouseMoved',to,1);
  await soon(t,'dragging shows the new place',top,'email');
  await mouse('mouseReleased',to);
  // Straight away, the way a quick hand does it.
  const pencil=await at('.arrange-key');await mouse('mouseMoved',pencil);await mouse('mousePressed',pencil,1);await mouse('mouseReleased',pencil);
  await soon(t,'the pencil works right after a drag',`!!document.querySelector('dialog.arrange[open]')`);
  await soon(other,'the other page follows',top,'email');
  await act(t,`document.querySelector('dialog.arrange [data-part=library] input').click()`);
  await soon(other,'a part can hide',`!document.querySelector('.rail [data-part=library]')`);
  await act(t,`document.querySelector('dialog.arrange [data-part=planning] .grip').focus()`);await key('Home');
  await soon(other,'the keys move a part',top,'planning');
  const small=await on('/',375);
  await soon(small,'a phone has the same menu',`!document.querySelector('.rail [data-part=library]')&&${top}==='planning'`);
  await act(small,`document.querySelector('.menu-key').click()`);await small.until(`document.querySelector('.rail').getBoundingClientRect().left===0`);
  await act(small,`document.querySelector('.arrange-key').click()`);
  await soon(small,'it fits on a phone',`document.querySelector('dialog[open]').scrollWidth<=innerWidth`);
  await act(t,`document.querySelector('dialog.arrange .quiet').click()`);
  await soon(other,'and back to the start',`!!document.querySelector('.rail [data-part=library]')&&${top}==='chats'`);
  errors.push(...other.errors,...small.errors);
});
// Signed out, the form comes at another moment than on a new server. The smithy has to be there too.
const gone=await tab();await gone.call('Network.clearBrowserCookies');await gone.call('Page.navigate',{url:base+'/'});
await soon(gone,'the smithy stands behind the sign-in form',`document.querySelectorAll('.door .forge').length`,1);
console.log(good+' good, '+wrong.length+' wrong');for(const w of wrong)console.log('- '+w);console.log('errors',[...new Set(errors)].slice(0,12));
process.exitCode=wrong.length?1:0;stop();
