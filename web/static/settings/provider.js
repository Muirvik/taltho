// One AI provider: everything the owner can choose for it, and how its accounts share the work.
import {t,el,ask,div,note,section,actions,row,link,date,select,toggle,button,form,lines,text,input,confirmChange,report,group,empty} from './ui.js';

const clamp=n=>Math.max(0,Math.min(100,Math.round(n)));
export const money=(v,c)=>{try{return v.toLocaleString(document.documentElement.lang,{style:'currency',currency:c})}catch{return v.toFixed(2)+' '+c}};
export const service=a=>a.service.startsWith('qwen')?'qwen':a.service;
export const limitName=m=>m.id.includes('/')?m.label:m.window==='PT5H'?t('5 uur','5 hours'):m.window==='P7D'?t('Week','Week'):m.label;
const rests={limit:t('Limiet bereikt','Limit reached'),sign_in:t('Opnieuw inloggen nodig','Needs to sign in again'),problem:t('Werkte net niet','Did not work just now')};

/// What an account used of its limits, as the service itself says it.
export function limits(a){
  const list=(a.meters||[]).filter(m=>m.used!=null||m.full).map(m=>{
    const used=m.full?100:clamp(m.used),name=limitName(m);
    return el('div',{class:'limit'+(used>=90?' full':'')},el('span',{},name),el('meter',{min:0,max:100,value:used,'aria-label':name}),el('span',{},used+'%'),
      m.resets?el('small',{},t('nieuw ','resets ')+date(m.resets)):null);
  });
  return list.length?list:[note(a.metered?t('Deze dienst meldt geen limieten.','This service does not report limits.'):t('Nog niet gelezen.','Not read yet.'))];
}

/// The accounts of one service with their limits. `order` adds the keys to change the pool.
export function accountCard(a,redraw,extra=[]){
  const resting=a.resting&&a.resting>Date.now();
  const state=a.status!=='connected'?t('Niet verbonden','Not connected'):a.paused?t('Gepauzeerd','Paused'):resting?rests[a.rest_why]||rests.problem:t('Beschikbaar','Available');
  return div('set-account',
    el('header',{},el('b',{},a.name),el('span',{class:'badge'+(a.status==='connected'&&!resting&&!a.paused?' good':'')},state)),
    resting?note(t('De pool slaat dit account over tot ','The pool skips this account until ')+date(a.resting)+'.'):null,
    a.status==='connected'?limits(a):note(a.problem||t('Log opnieuw in bij AI-accounts.','Sign in again under AI accounts.')),
    actions(extra,
      a.status==='connected'?button(t('Limieten lezen','Read limits'),async()=>{await ask({account_limits:{id:a.id}});await redraw()}):null,
      resting?button(t('Nu weer gebruiken','Use it again now'),async()=>{await ask({wake_account:{id:a.id}});await redraw()}):null));
}

function models(c,x,o,save){
  const all=x.choices||[],ids=all.map(m=>m.value);
  const fetchList=button(all.length?t('Lijst vernieuwen','Refresh the list'):t('Lijst ophalen','Get the list'),async()=>{
    const {brain:b}=await ask({brain:{id:x.id,options:{},account:null}});
    await c.write('settings',true);
    if(b?.problem)report(t('De AI kon niet starten. Controleer het account.','The AI could not start. Check the account.'),true);
  });
  if(!all.length)return row(t('Modellen','Models'),fetchList,t('Start de AI even om te vragen welke modellen er zijn.','Starts the AI for a moment to ask which models it has.'));
  const on=new Set(o.models.length?o.models.filter(m=>ids.includes(m)):ids);
  const count=()=>t('Modellen ','Models ')+on.size+t(' van ',' of ')+ids.length;
  const q=input(t('Model zoeken','Search models'),'',{type:'search',placeholder:t('Model zoeken','Search models')});
  const list=div('set-models');
  const sum=el('summary',{},count());
  const paint=()=>list.replaceChildren(...all.filter(m=>(m.name+m.value).toLowerCase().includes(q.value.toLowerCase().trim())).map(m=>
    el('label',{class:'set-check'},input(m.name,m.value,{type:'checkbox',checked:on.has(m.value),onchange:e=>{e.target.checked?on.add(m.value):on.delete(m.value);sum.textContent=count()}}),m.name||m.value)));
  q.oninput=paint;paint();
  return el('details',{class:'set-group'},sum,note(t('Alleen aangevinkte modellen staan in de keuzelijsten.','Only checked models appear in the lists.')),q,list,
    actions(button(t('Opslaan','Save'),async()=>{
      if(!on.size)throw t('Kies minstens één model.','Choose at least one model.');
      await save({models:on.size===ids.length?[]:ids.filter(m=>on.has(m))});
    },'main'),button(t('Alles kiezen','Choose all'),()=>{ids.forEach(m=>on.add(m));paint();sum.textContent=count()}),fetchList));
}

export async function providerPage(c,id){
  const x=c.s.providers.providers.find(p=>p.id===id);
  if(x&&c.title)c.title.textContent=x.name;
  const back=c.navlink('providers',t('Alle aanbieders','All providers'));
  if(!x||!x.options?.id)return [note(t('Deze aanbieder bestaat niet meer.','This provider no longer exists.')),actions(back)];
  const {accounts:all}=await ask('accounts');
  const mine=x.can.pool?all.filter(a=>service(a)===id||id.includes(service(a))):[];
  const o=x.options,can=x.can,name=x.name;
  // A second choice can come before the server took the first one. Each one builds on the last.
  let now=x.options,turn=Promise.resolve();
  const save=change=>{
    now={...now,...change};
    const body=now;
    const mine=turn.then(()=>c.write({save_provider_options:body},true));
    turn=mine.catch(()=>{now=x.options});
    return mine;
  };
  const flag=(key,title,help,off=false)=>row(title,toggle(title,off?!o[key]:o[key],v=>save({[key]:off?!v:v})),help);
  const pick=(key,title,value,items,help,read=v=>v)=>row(title,select(title,value,items,v=>save({[key]:read(v)})),help);
  const p=c.s.providers;
  const connected=mine.filter(a=>a.status==='connected');
  const tokens=[32,64,100,150,200,300,400,600,800,1000];
  const sizes=tokens.filter(k=>id!=='claude'||k>=100).map(k=>[String(k*1000),k>=1000?'1M':k+'K']);
  const compactAt=String(o.compact_at||0);
  if(compactAt!=='0'&&!sizes.some(s=>s[0]===compactAt))sizes.push([compactAt,compactAt]);
  const head=div('set-provider',el('i',{'aria-hidden':'true'},name[0]),div('',el('b',{},name),
    note(x.agents===1?t('1 agent gebruikt deze','1 agent uses this'):x.agents+t(' agents gebruiken deze',' agents use this'))),
    el('span',{class:'badge'+(connected.length&&!o.off?' good':'')},o.off?t('Uit','Off'):connected.length?t('Verbonden','Connected'):can.pool?t('Geen account','No account'):x.connected?t('Aanwezig','Installed'):t('Niet verbonden','Not connected')));
  const env=text(t('Variabelen','Variables'),o.env.map(v=>v.name+'='+v.value).join('\n'),{rows:4,placeholder:'NAME=value',spellcheck:false});
  const conversation=section(t('Gesprekken','Conversations'),
    can.cache?pick('cache',t('Promptcache','Prompt cache'),o.cache,[['default',t('Standaard van de aanbieder','Provider default')],['short',t('5 minuten','5 minutes')],['long',t('1 uur','1 hour')]],
      t('Hoelang het begin van een gesprek klaarstaat voor je volgende bericht. Een uur kost bij het opslaan meer, maar scheelt na een pauze.','How long the start of a chat stays ready for your next message. One hour costs more to store, but saves after a pause.')):null,
    can.compact?flag('compact_before_expiry',t('Comprimeren voordat de cache verloopt','Compact before the cache expires'),
      t('Vat een groot rustig gesprek (meer dan 100.000 tokens) samen voordat de cache van een uur afloopt. Werkt alleen met een cache van 1 uur.','Summarises a large idle chat (over 100,000 tokens) before its one hour cache ends. Only works with a 1 hour cache.')):null,
    can.compact?flag('compact_background',t('Comprimeren op de achtergrond','Compact in the background'),
      t('Vat een bijna vol gesprek direct na een antwoord samen, zodat jij er niet op wacht.','Summarises a nearly full chat right after an answer, so you do not wait for it.')):null,
    flag('suggest',t('Volgend bericht voorstellen','Suggest the next message'),
      id.includes('claude')?t('Zet na een antwoord een voorstel boven het schrijfveld.','Puts a suggestion above the message box after an answer.'):t('Zet na een antwoord een voorstel boven het schrijfveld. Kost per antwoord één extra kort verzoek.','Puts a suggestion above the message box after an answer. Costs one extra short request per answer.')),
    can.compact_at?pick('compact_at',t('Chats comprimeren bij','Compact chats at'),compactAt,[['0',id.includes('claude')?t('Standaard van Claude','Claude default'):t('Modellimiet','Model limit')],...sizes],
      t('Bij dit aantal tokens vat de AI het begin van het gesprek samen. Lager kost minder per bericht, maar laat details weg.','At this many tokens the AI summarises the start of the chat. Lower costs less per message, but drops details.'),Number):null);
  const order=[...o.pool.accounts.map(a=>connected.find(m=>m.id===a)).filter(Boolean),...connected.filter(m=>!o.pool.accounts.includes(m.id))];
  const savePool=change=>save({pool:{...now.pool,...change}});
  const move=(i,by)=>{const ids=order.map(a=>a.id);[ids[i],ids[i+by]]=[ids[i+by],ids[i]];return savePool({accounts:ids})};
  const redraw=()=>c.render();
  const pool=can.pool?section(t('Pool van accounts','Pool of accounts'),
    note(t('Een agent op de pool gebruikt steeds een vrij account. Is een limiet bereikt of werkt een account niet, dan gaat het gesprek verder op het volgende.','An agent on the pool always uses a free account. When a limit is reached or an account fails, the chat goes on with the next one.')),
    connected.length<2?note(t('Koppel minstens twee accounts om te kunnen wisselen.','Connect at least two accounts to be able to switch.')):null,
    row(t('Verdeling','Order'),select(t('Verdeling','Order'),o.pool.order,[['spread',t('Gelijk verdelen','Spread evenly')],['in_order',t('Op volgorde','In order')]],v=>savePool({order:v})),
      o.pool.order==='in_order'?t('Het bovenste vrije account gaat voor.','The first free account goes first.'):t('Het account met de meeste ruimte gaat voor.','The account with the most room goes first.')),
    order.map((a,i)=>accountCard({...a,paused:o.pool.paused.includes(a.id)},redraw,[
      o.pool.order==='in_order'&&i>0?button(t('Omhoog','Up'),()=>move(i,-1)):null,
      o.pool.order==='in_order'&&i<order.length-1?button(t('Omlaag','Down'),()=>move(i,1)):null,
      button(o.pool.paused.includes(a.id)?t('Weer meedoen','Include again'):t('Pauzeren','Pause'),()=>savePool({paused:o.pool.paused.includes(a.id)?o.pool.paused.filter(v=>v!==a.id):[...o.pool.paused,a.id]}))])),
    actions(connected.length?button(t('Alle agents op de pool zetten','Put all agents on the pool'),()=>confirmChange(t('Alle agents op de pool','All agents on the pool'),
      t('Alle agents met ','All agents with ')+name+t(' gebruiken daarna elk vrij account in plaats van hun vaste account.',' will then use any free account instead of their fixed one.'),async()=>{await ask({pool_agents:{provider:id}});report(t('Alle agents gebruiken de pool.','All agents use the pool.'));await redraw()})):null)):section(t('Pool van accounts','Pool of accounts'),
    note(t('Dit programma regelt zijn eigen aanmelding, dus Smidvi kan er geen accounts in wisselen. Wil je toch overstappen bij een limiet? Voeg het programma nog een keer toe met een andere sleutel en kies dat bij een agent als reservemodel.','This program does its own sign-in, so Smidvi cannot switch accounts in it. To move on at a limit, add the program again with another key and choose that as a backup model of an agent.')));
  const version=row(t('Versie','Version'),button(t('Opnieuw controleren','Check again'),async()=>{
    const {provider_check:r}=await ask({check_provider_updates:{id}});
    report(r.version||r.detail||t('Geen versie gevonden.','No version found.'));
  }),x.version||t('Nog niet gelezen','Not read yet'));
  return [actions(back),head,
    section(t('Gebruik','Use'),
      flag('off',name+t(' gebruiken',' enabled'),t('Uit: niet te kiezen en agents kunnen er niet mee antwoorden.','Off: it cannot be chosen and agents cannot answer with it.'),true),
      models(c,x,o,save),
      row(t('Standaard voor nieuwe agents','Default for new agents'),toggle(t('Standaard voor nieuwe agents','Default for new agents'),p.default_provider===id,v=>c.write({save_provider_settings:{
        default_provider:v?id:'',default_model:'',default_effort:'',auto_discover_local:p.auto_discover_local,scan_hosts:p.scan_hosts}},true)))),
    pool,
    section(t('Aanmelden','Sign-in'),mine.length?mine.map(a=>row(a.name,a.status==='connected'?t('Opgeslagen','Saved'):t('Niet verbonden','Not connected'),a.kind==='key'?t('API-sleutel','API key'):t('Abonnement','Subscription'))):row(t('API-sleutel of account','API key or account'),can.pool?t('Niet opgeslagen','Not saved'):t('In het programma zelf','In the program itself')),
      !can.pool?null:actions(link(t('Accounts en sleutels beheren','Manage accounts and keys'),'/accounts'))),
    conversation,
    section(t('Omgeving','Environment'),form(t('Opslaan','Save'),()=>save({env:lines(env.value).map(l=>{
      const i=l.indexOf('=');if(i<1)throw t('Schrijf elke regel als NAAM=waarde.','Write each line as NAME=value.');
      return {name:l.slice(0,i).trim(),value:l.slice(i+1).trim()};
    })}),el('label',{class:'field'},t('Variabelen','Variables'),env,note(t('Eén per regel. Zet hier geen sleutels of wachtwoorden in, die horen in de Kluis.','One per line. Do not put keys or passwords here, they belong in the Vault.'))))),
    section(t('Runtime','Runtime'),version,note(t('Dit programma hoort bij de server en wordt samen met Smidvi bijgewerkt.','This program belongs to the server and is updated together with Smidvi.')),actions(c.navlink('updates',t('Zoek naar updates','Search for updates'))))];
}
