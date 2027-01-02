// The pages beside the chats: threads, planning, dashboard, usage and computers.
// Workflows, the marketplace and email have files of their own.
import {t,el,ask,div,note,section,actions,row,link,date,input,toggle,button,confirmChange,failure,empty,go,inside,report} from './ui.js';
import {accountCard,limitName,money,service} from './provider.js';
import {workflows,marketplace} from './flows.js';
import {email} from './mail.js';
import {about} from './about.js';

const number=n=>(n||0).toLocaleString(document.documentElement.lang);
const clock=v=>new Date(v).toLocaleTimeString(document.documentElement.lang,{hour:'2-digit',minute:'2-digit'});
const day=v=>{
  const d=new Date(v),now=new Date(),n=Math.round((new Date(d.getFullYear(),d.getMonth(),d.getDate())-new Date(now.getFullYear(),now.getMonth(),now.getDate()))/864e5);
  return n===0?t('Vandaag','Today'):n===1?t('Morgen','Tomorrow'):n===-1?t('Gisteren','Yesterday'):d.toLocaleDateString(document.documentElement.lang,{weekday:'long',day:'numeric',month:'long'});
};
const chatUrl=id=>'/chat/'+encodeURIComponent(id);
const who=(c,id)=>c.start.agents.find(a=>a.id===id)?.name||t('Verwijderde agent','Deleted agent');
const title=(c,x)=>x.title||x.members.map(m=>who(c,m)).join(', ');
const item=(href,name,below,side)=>inside(href,{class:'page-item'},el('b',{},name),below?el('small',{},below):null,side?el('span',{},side):null);

function threads(c){
  const q=input(t('Threads zoeken','Search threads'),'',{type:'search',placeholder:t('Threads zoeken','Search threads')});
  const body=div('set-list');
  let old=false;
  const tab=(name,v)=>{const b=button(name,()=>{old=v;paint()});return b};
  const keys=[tab(t('Actief','Active'),false),tab(t('Archief','Archive'),true)];
  const paint=()=>{
    keys.forEach((k,i)=>k.setAttribute('aria-pressed',String(!!i===old)));
    const list=c.start.chats.filter(x=>x.kind==='thread'&&x.archived===old&&(title(c,x)+' '+x.last).toLowerCase().includes(q.value.toLowerCase().trim())).sort((a,b)=>b.at-a.at);
    body.replaceChildren(...(list.length?list.map(x=>{
      const busy=c.start.working.some(w=>w[0]===x.id),parent=c.start.chats.find(p=>p.id===x.parent);
      return div('page-line',item(chatUrl(x.id),title(c,x),[parent?t('Uit ','From ')+title(c,parent):'',x.last].filter(Boolean).join(' · '),busy?t('Is bezig','Is working'):x.unread?x.unread+t(' nieuw',' new'):date(x.at)),
        button(old?t('Terugzetten','Restore'):t('Archiveren','Archive'),async()=>{await ask({save_chat:{...x,archived:!old}});await c.reload()}));
    }):[note(old?t('Het archief is leeg.','The archive is empty.'):t('Nog geen threads. Begin er een vanuit een bericht in een gesprek.','No threads yet. Start one from a message in a chat.'))]));
  };
  q.oninput=paint;paint();
  return [actions(keys),q,body];
}

function planning(c){
  const list=c.start.routines;
  const line=r=>div('page-line',item('/routine/'+encodeURIComponent(r.id),r.name||t('Zonder naam','No name'),[who(c,r.agent),r.last?t('laatst ','last ')+date(r.last):''].filter(Boolean).join(' · '),r.on&&r.next?clock(r.next):''),
    button(t('Nu starten','Run now'),async()=>{await ask({run_routine:{id:r.id}});report(t('Gestart.','Started.'));await c.reload()}),
    toggle(r.name+' · '+t('aan','on'),r.on,async v=>{await ask({save_routine:{...r,on:v}});await c.reload()}));
  const ahead=list.filter(r=>r.on&&r.next).sort((a,b)=>a.next-b.next);
  const days=new Map();
  for(const r of ahead){const d=day(r.next);days.set(d,[...(days.get(d)||[]),r])}
  const called=list.filter(r=>r.on&&!r.next),off=list.filter(r=>!r.on);
  const part=(name,rows)=>rows.length?section(name,rows.map(line)):null;
  return [actions(link(t('Nieuwe routine','New routine'),'/routine'),link(t('Alle routines','All routines'),'/routines')),
    list.length?null:note(t('Nog niets gepland. Maak een routine om een agent op vaste tijden iets te laten doen.','Nothing is planned. Make a routine to let an agent do something at set times.')),
    [...days].map(([d,rows])=>part(d,rows)),part(t('Op aanroep','When called'),called),part(t('Uit','Off'),off)];
}

async function dashboard(c){
  const s=c.start,[{workflows:f},{accounts}]=await Promise.all([ask('workflows'),ask('accounts')]);
  const card=(name,href,...rows)=>el('section',{class:'page-card'},el('h2',{},inside(href,{},name)),...rows);
  const fact=(n,name)=>div('page-fact',el('b',{},n),el('span',{},name));
  const unread=s.chats.reduce((n,x)=>n+x.unread,0);
  const waits=f.runs.filter(r=>['waiting','failed'].includes(r.state));
  const next=s.routines.filter(r=>r.on&&r.next).sort((a,b)=>a.next-b.next).slice(0,5);
  const seen=accounts.filter(a=>a.status==='connected'&&(a.meters||[]).length).slice(0,4);
  const recent=s.chats.filter(x=>x.last&&!x.archived).sort((a,b)=>b.at-a.at).slice(0,5);
  return [div('page-facts',fact(number(s.agents.length),t('Agents','Agents')),fact(number(s.working.length),t('nu bezig','working now')),fact(number(unread),t('ongelezen','unread')),fact(number(s.questions.length+waits.length),t('wacht op jou','waiting for you'))),
    div('page-grid',
      card(t('Wacht op jou','Waiting for you'),'/workflows',...(s.questions.length+waits.length?[...s.questions.map(q=>item(chatUrl(q.chat),q.title||t('Vraag','Question'),who(c,q.agent))),...waits.map(r=>item('/workflows',r.name,r.state==='failed'?t('Mislukt','Failed'):t('Wacht op akkoord','Waits for approval')))]:[note(t('Niets. Je bent bij.','Nothing. You are up to date.'))])),
      card(t('Nu bezig','Working now'),'/threads',...(s.working.length?s.working.map(([chat,agent])=>{const x=s.chats.find(y=>y.id===chat);return item(chatUrl(chat),who(c,agent),x?title(c,x):'')}):[note(t('Niemand is aan het werk.','Nobody is working.'))])),
      card(t('Gepland','Planned'),'/planning',...(next.length?next.map(r=>item('/routine/'+encodeURIComponent(r.id),r.name,who(c,r.agent),day(r.next)+' '+clock(r.next))):[note(t('Nog niets gepland.','Nothing planned.'))])),
      card(t('Limieten','Limits'),'/usage',...(seen.length?seen.map(a=>item('/settings/providers/'+service(a),a.name,(a.meters||[]).filter(m=>m.used!=null&&!m.id.includes('/')).map(m=>limitName(m)+' '+Math.round(m.used)+'%').join(' · '))):[note(t('Nog geen limieten gelezen.','No limits read yet.'))])),
      card(t('Recent','Recent'),'/',...(recent.length?recent.map(x=>item(chatUrl(x.id),title(c,x),x.last)):[note(t('Nog geen gesprekken.','No chats yet.'))])))];
}

async function usage(c){
  const [{settings},{accounts}]=await Promise.all([ask('settings'),ask('accounts')]),u=settings.stats;
  const fact=(n,name)=>div('page-fact',el('b',{},n),el('span',{},name));
  const share=(list,name)=>{
    const top=Math.max(1,...list.map(x=>x.value));
    return section(name,list.length?list.map(x=>row(x.name||t('Onbekend','Unknown'),div('page-bar',number(x.value),el('meter',{min:0,max:top,value:x.value,'aria-label':x.name})))):empty());
  };
  const live=accounts.filter(a=>a.status==='connected');
  const names=Object.fromEntries(settings.providers.providers.map(p=>[p.id,p.name]));
  return [div('page-facts',fact(number(u.tokens_today),t('tokens vandaag','tokens today')),fact(number(u.tokens_year),t('tokens dit jaar','tokens this year')),fact(number(u.messages_total),t('berichten','messages')),fact(number(u.current_streak),t('dagen op rij','days in a row'))),
    u.tokens_estimated?note(t('Een deel van de tokens is een schatting op basis van de tekst.','Part of the tokens is an estimate from the text.')):null,
    section(t('Limieten per account','Limits by account'),live.length?live.map(a=>accountCard({...a,name:(names[service(a)]||service(a))+' · '+a.name},()=>c.reload())):note(t('Nog geen account gekoppeld.','No account connected.')),
      actions(live.length>1?button(t('Alle limieten lezen','Read all limits'),async()=>{
        // One by one: each of them starts a program for a moment.
        for(const a of live)await ask({account_limits:{id:a.id}}).catch(()=>{});
        await c.reload();
      }):null,link(t('Accounts beheren','Manage accounts'),'/accounts'))),
    section(t('Kosten volgens de AI','Cost as the AI reports it'),u.costs.length?u.costs.map(x=>row(names[x.provider]||x.provider,money(x.month,x.currency),t('Deze maand. In totaal ','This month. In total ')+money(x.total,x.currency))):note(t('Nog geen kosten gemeld.','No cost reported yet.')),
      note(t('Bij een abonnement is dit vaak de waarde van het gebruik, niet wat je betaalt.','With a subscription this is often what the usage is worth, not what you pay.'))),
    share(u.teammates.map(x=>({name:x.name,value:x.tokens})).sort((a,b)=>b.value-a.value),t('Tokens per agent','Tokens by agent')),
    share(u.models,t('Tokens per model','Tokens by model'))];
}

const size=n=>{const k=Math.max(0,Math.min(4,Math.floor(Math.log(Math.max(n,1))/Math.log(1024))));return (n/1024**k).toLocaleString(document.documentElement.lang,{maximumFractionDigits:1})+' '+['B','KiB','MiB','GiB','TiB'][k]};
async function computers(c){
  const shielded=c.start.rights==='shielded';
  if(!shielded)return [section(t('Deze computer','This computer'),row(t('Volledige rechten','Full rights'),null,t('De agents werken direct op de computer van de server en delen alles.','The agents work directly on the computer of the server and share everything.')),
    actions(link(t('Rechten wijzigen','Change rights'),'/settings/device'),link('SSH','/ssh'),link(t('Scherm delen','Share screen'),'/settings/desktop')))];
  const agents=c.start.agents.filter(a=>!a.parent);
  const seen=await Promise.all(agents.map(a=>ask({computer:{agent:a.id}}).then(r=>r.computer,()=>null)));
  const draw=(a,x)=>{
    const full=x?.limit_bytes?Math.min(100,100*x.used_bytes/x.limit_bytes):0;
    return div('set-account',el('header',{},el('b',{},a.name),el('span',{class:'badge'+(x?.running?' good':'')},!x?t('Onbekend','Unknown'):x.running?t('Aan','On'):x.exists?t('Slaapt','Asleep'):t('Nog niet gemaakt','Not made yet'))),
      x?.problem?note(x.problem.startsWith('#')?t('Deze computer heeft een probleem. Start hem opnieuw.','This computer has a problem. Restart it.'):x.problem):null,
      x?.exists?div('limit'+(full>=90?' full':''),el('span',{},t('Opslag','Storage')),el('meter',{min:0,max:100,value:full,'aria-label':t('Opslag','Storage')}),el('span',{},Math.round(full)+'%'),el('small',{},size(x.used_bytes)+(x.limit_bytes?t(' van ',' of ')+size(x.limit_bytes):''))):null,
      actions(link(t('Agent openen','Open agent'),'/agent/'+encodeURIComponent(a.id)),x?.exists?button(t('Herstarten','Restart'),async()=>{await ask({box_restart:{agent:a.id}});report(t('Herstart.','Restarted.'));await c.reload()}):null,
        x?.exists?button(t('Leegmaken','Empty'),()=>confirmChange(t('Computer leegmaken','Empty computer'),t('Alle bestanden van ','All files of ')+a.name+t(' op deze computer gaan verloren.',' on this computer will be lost.'),async()=>{await ask({box_clear:{agent:a.id}});await c.reload()}),'danger'):null));
  };
  return [note(t('Elke agent heeft een eigen afgeschermde computer. Alleen die agent kan erbij.','Every agent has its own shielded computer. Only that agent can reach it.')),
    agents.length?agents.map((a,i)=>draw(a,seen[i])):empty(),actions(link('SSH','/ssh'),link(t('Scherm delen','Share screen'),'/settings/desktop'))];
}

const views={threads,planning,dashboard,usage,computers,workflows,marketplace,email};
class Page extends HTMLElement {
  connectedCallback(){
    // The same for everyone, without a question to the server.
    if(this.dataset.view==='about'){this.replaceChildren(div('set-content about',about()));return}
    const draw=views[this.dataset.view];
    if(!draw)return;
    const status=div('set-status');status.setAttribute('role','status');
    const content=div('set-content');
    this.replaceChildren(status,content);
    content.replaceChildren(note(t('Laden...','Loading...')));
    let epoch=0;
    const c={go,alive:()=>this.isConnected};
    c.render=async()=>{
      const n=++epoch,body=await draw(c);
      if(n!==epoch||!this.isConnected)return;
      // What the person is writing stays as it is.
      const open=[...content.querySelectorAll('details[data-key][open]')].map(d=>d.dataset.key);
      content.replaceChildren(...[body].flat(Infinity).filter(Boolean));
      for(const d of content.querySelectorAll('details[data-key]'))if(open.includes(d.dataset.key))d.open=true;
    };
    c.reload=async()=>{c.start=(await ask('start')).start;if(this.isConnected)await c.render()};
    const load=async()=>{
      try{await c.reload()}
      catch(e){if(typeof e!=='string')console.error(e);if(this.isConnected){failure(e);content.replaceChildren(button(t('Opnieuw proberen','Try again'),load))}}
    };
    load();
  }
  disconnectedCallback(){clearTimeout(this.timer)}
}
customElements.define('smidvi-page',Page);
