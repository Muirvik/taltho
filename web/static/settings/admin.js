import {t,el,ask,div,note,section,actions,row,link,date,input,button,form,group,fields,editor,selector,names,byId,select,filtered,confirmChange,saveLabel,edit,remove,auto,off,empty,media,fileUrl,configOnly,download,report} from './ui.js';
import {members,provider,review,cleanup} from './actions.js';
import {connectionStatus,profiles,siteTools,google,speechInfo,updates} from './connect.js';
import {csvImport} from './vault.js';
import {providerPage} from './provider.js';

const add=t('Toevoegen','Add'),name=t('Naam','Name'),description=t('Beschrijving','Description');
const nameField=['name',name,'text',null,{required:true,maxLength:80}];
const access=[['none',t('Geen toegang','No access')],['chat',t('Kan chatten','Can chat')],['manage',t('Kan beheren','Can manage')]];
const def=t('Standaard','Default');
const yes=(k,n,e,h)=>[k,t(n,e),'bool',h];
const num=(k,n,e,min,max,h)=>[k,t(n,e),'number',h,{min,max}];
function settings(c,part,method,title,defs,redraw=false){
  return editor(title,c.s[part],defs,v=>c.write({[method]:{...c.s[part],...v}},redraw));
}
function general(c){
  const g=c.s.server,logo=media(t('Serverlogo','Server logo'),g.server_logo);
  return [editor(t('Identiteit','Identity'),g,[
    ['server_name',t('Servernaam','Server name'),'text',null,{required:true,maxLength:80}],
    g.server_logo?el('img',{src:fileUrl(g.server_logo),alt:g.server_name,class:'set-portrait'}):null,logo
  ],async v=>c.write({save_server_general:{...c.s.server,...v,server_logo:await logo.valueAsync()}},true)),
  connectionStatus(c),settings(c,'server','save_server_general',t('Verbinding en privacy','Connection and privacy'),[
    note(t('Externe afbeeldingen openen na controle in een nieuw tabblad. Een mailadres opent na bevestiging een leeg concept. Geen automatisch laden, ophalen van mail of gekoppelde signaalserver.','Review external pictures before opening a new tab. Confirm email links to open a blank draft. No automatic loading, mail retrieval or signal connection.')),
    ['signal_server',t('Signal-server','Signal server'),[['auto',auto],['custom',t('Aangepast','Custom')],['off',off]],t('Voorkeur voor een eventuele signaalserver voor directe apparaatkoppeling. Standaard volstaat Automatisch.','Preference for an optional signal server for direct device signalling. Automatic is fine by default.')],
    yes('external_content','Externe inhoud in chats','External content in chats',t('Staat gecontroleerde links naar externe afbeeldingen in berichten toe; afbeeldingen worden niet stil geladen.','Allows reviewed links to external images in messages; images are never loaded silently.')),
    yes('email_enabled','E-mailconcepten via mailadres','Email drafts from mail links',t('Laat klikken op een e-mailadres in chats na bevestiging een leeg e-mailconcept openen.','Lets clicking an email address in chats open a blank email draft after confirmation.'))
  ]),section(t('Beveiliging','Security'),c.navlink('device',t('Apparaten, wachtwoord en systeemrechten','Devices, password and system access')),link('SSH','/ssh'))];
}
function collection(c,list,key,defs,options={}){
  const change=x=>{
    const allowed=selector(key==='site'?t('Tonen aan','Show to'):t('Agents met toegang','Allowed agents'),names(c.start.agents),x.agents);
    if(key==='site')allowed.prepend(note(t('Zonder selectie krijgen alle agents deze site in hun instructies.','If you select no agents, all agents receive this site in their instructions.')));
    const form=editor(x.id?edit:add,x,[...defs,...(options.agents?[allowed]:[])],async v=>{
      if(v.url||v.proxy){
        let u;try{u=new URL(v.url||v.proxy)}catch{throw t('Vul een geldige URL in.','Enter a valid URL.')}
        if(u.username||u.password||u.search||u.hash)throw t('Gebruik een adres zonder inloggegevens of parameters.','Use an address without credentials or parameters.');
      }
      const updated={...x,...v,...(options.agents?{agents:allowed.values()}:{})};
      if(options.save)return options.save(updated);
      return c.write({['save_'+key]:updated},true);
    });
    const del=x.id?button(remove,()=>confirmChange(remove,x.name,()=>options.drop?options.drop(x):
      c.write({['delete_'+key]:{id:x.id,confirm:true}},true)),'danger'):null;
    return group(x.name||options.newTitle||add,x.id&&key==='site'?siteTools(c,x):null,form,del);
  };
  return [change({id:''}),filtered(t('Zoeken','Search'),list.map(x=>[[x.name,x.description,x.url,x.server].join(' '),x]),change)];
}
function providers(c){
  if(c.sub)return providerPage(c,c.sub);
  const p=c.s.providers;
  const items=p.providers.map(x=>[[x.name,x.kind,...(x.models||[])].join(' '),x]);
  const rescan=button(t('Opnieuw scannen','Rescan'),()=>c.write('refresh_providers',true));
  rescan.disabled=!p.scan_hosts.length;
  return [
    editor(t('Standaardmodel','Default model'),p,[
      ['default_provider',t('Aanbieder','Provider'),[['',auto],...names(p.providers)]],
      ['default_model',t('Model','Model'),'text',t('Voor nieuwe agents, als de gekozen AI dit model en denkniveau aanbiedt. Vul de model-ID in.','For new agents if supported by their AI. Enter the model ID and effort value.'),{placeholder:auto}],['default_effort',t('Inspanning','Effort'),'text',null,{placeholder:auto}],
      yes('auto_discover_local','Bij openen lokale modellen zoeken','Discover local models when opening this page'),
      ['scan_hosts',t('Lokale adressen','Local addresses'),'lines',t('Eén lokaal adres met poort per regel. Sla op vóór het scannen.','One loopback address with port per line. Save before scanning.'),{placeholder:'127.0.0.1:11434'}]
    ],v=>c.write({save_provider_settings:v},true)),
    section(t('Beschikbaar op deze server','Available on this server'),actions(link(t('AI-accounts beheren','Manage AI accounts'),'/accounts'),c.navlink('updates',t('Updates','Updates'))),
      filtered(t('Aanbieders zoeken','Search providers'),items,provider)),
    section(t('Lokale modellen','Local models'),row(t('Laatste controle','Last check'),rescan,date(p.refreshed_at)||t('Nog niet uitgevoerd','Not checked yet')),
      p.scan_hosts.length?(p.local_models.length?p.local_models.map(m=>row(m.name,m.provider,m.endpoint)):empty()):note(t('Vul eerst een lokaal adres in en sla op.','Save a local address first.'))),
    section(t('Lokaal ACP-register','Local ACP registry'),note(t('Alleen vertrouwde programma’s op de server. Gebruik geen geheimen in opdrachten of argumenten. Installatie en updates gebeuren op de host.','Only trusted programs on the server. Keep secrets out of commands and arguments. Installation and updates are managed on the host.')),
      collection(c,p.acp_agents,'acp_agent',[nameField,['description',description,'area',null,{maxLength:300}],
        ['command',t('Programma','Program'),'text',null,{required:true,maxLength:200}],['args',t('Argumenten','Arguments'),'lines',t('Eén per regel','One per line')]],{newTitle:t('Eigen agent toevoegen','Add custom agent')}))
  ];
}
function defaults(c){
  const d=c.s.defaults,agents=c.start.agents;
  const steer=[['steer',t('Bijsturen','Steer')],['queue',t('Wachtrij','Queue')],['off',off]];
  const policies=[
    yes('local_scripts','Lokale scripts','Local scripts',t('Geef de agent de instructie om lokale scripts toe te staan. De rechten van de agent blijven gelden.','Give the agent the instruction to allow local scripts. The agent’s permissions still apply.')),
    yes('start_new_chats','Nieuwe chats starten','Start new chats',t('Sta toe dat de agent zelf nieuwe chats kan starten.','Allow the agent to start new chats itself.')),
    yes('plan_before_long_tasks','Plan tonen voor lange taken','Show a plan for long tasks',t('Laat de agent bij lange taken eerst een plan maken.','Have the agent make a plan first for long tasks.')),
    ['steer_while_working',t('Tijdens het werk','While working'),steer,t('Kies of de agent tijdens het werk bijstuurt, taken in de wachtrij zet of dit uitzet.','Choose whether the agent steers while working, queues work or does not steer.')]
  ];
  const zones=Array.from(new Set(['UTC',...(Intl.supportedValuesOf?.('timeZone')||[])]));
  const save=v=>c.write({save_agent_defaults:{...c.s.defaults,...v}});
  const key=input(t('Gemini-sleutel','Gemini key'),'',{type:'password',required:true,autocomplete:'new-password'});
  const voices=()=>window.speechSynthesis?.getVoices().filter(v=>v.localService)||[];
  const individual=a=>{
    const policy=d.agents.find(o=>o.agent===a.id)||{};
    const voice=d.voices.find(o=>o.agent===a.id)||{};
    const choices=[['',def],...voices().map(v=>[v.name,v.name+' · '+v.lang])];
    const defs=policies.map(([k,label,type])=>[k,label,[['',def],...(type==='bool'?[['true',t('Aan','On')],['false',off]]:type)]]);
    const card=group(a.name,link(t('Model en inspanning','Model and effort'),'/agent/'+encodeURIComponent(a.id)),
      editor(t('Afwijkingen en stemmen','Overrides and voices'),{...policy,...voice},[...defs,
        ['speech',t('Gesprek','Conversation'),choices],['answer',t('Antwoorden','Replies'),choices]
      ],v=>{
        const {speech,answer,...rest}=v;
        const o={agent:a.id};
        for(const [k,val] of Object.entries(rest))o[k]=val===''?null:k==='steer_while_working'?val:val==='true';
        return save({agents:[...c.s.defaults.agents.filter(x=>x.agent!==a.id),o],voices:[...c.s.defaults.voices.filter(x=>x.agent!==a.id),{agent:a.id,speech,answer}]});
      }));
    for(const box of card.querySelectorAll('select[name=speech],select[name=answer]')){
      if(!voices().length){box.disabled=true;continue}
      const sample=button(t('Beluisteren','Preview'),()=>{
        const chosen=voices().find(v=>v.name===box.value)||voices()[0];
        if(!chosen)throw t('Geen lokale stem beschikbaar.','No local voice available.');
        const msg=new SpeechSynthesisUtterance(t('Welkom bij Smidvi.','Welcome to Smidvi.'));
        msg.lang=chosen.lang;msg.voice=chosen;
        msg.onerror=()=>report(t('Voorlezen is mislukt.','Preview failed.'),true);
        speechSynthesis.speak(msg);
      });
      sample.setAttribute('aria-label',box.getAttribute('aria-label')+' · '+sample.textContent);
      box.after(sample);
    }
    return card;
  };
  return [
    section(t('Model en inspanning','Model and effort'),c.navlink('providers',t('Standaardmodel kiezen','Choose default model'))),
    editor(t('Threads en tijdzone','Threads and time zone'),d,[
      ['timezone',t('Tijdzone','Time zone'),[['',auto+' ('+c.start.zone+')'],...zones.map(x=>[x,x])],t('Wordt gebruikt voor geplande routines en tijdstippen in gesprekken.','Used for scheduled routines and timestamps in conversations.')],
      num('threads_total','Threads tegelijk','Concurrent threads',0,256,'0 = '+auto+t('. Maximaal aantal taken dat tegelijk op deze server draait. Geldt voor nieuwe taken.','. Maximum number of jobs running at once on this server. Applies to new jobs.')),
      num('parallel_per_agent','Parallel per agent','Parallel per agent',1,64,t('Hoeveel taken één agent tegelijk mag doen. Meer taken gebruiken meer geheugen.','How many jobs one agent may run at once. More jobs use more memory.')),
      num('max_agents','Maximum aantal agents','Maximum agents',1,10000,t('Huidig aantal','Current count')+' '+agents.length+' '+t('. Nieuwe agents boven deze grens worden geweigerd.','. New agents above this limit are refused.')),
      yes('credits_enabled','Credits toestaan','Allow credits',t('Schakelt lokale tegoedcontroles in voor taken met een geschatte kostprijs.','Enables local credit checks for jobs with an estimated cost.')),
      num('ask_above_credits','Eerst vragen boven','Ask first above',0,1000000,t('Vraagt eerst jouw goedkeuring zodra een actie boven dit lokale creditaantal uitkomt.','Asks your approval first when an action exceeds this local credit threshold.'))
    ],save),
    editor(t('Gedrag','Behaviour'),d,[note(t('Deze instructies gelden voor alle agents, tenzij je hieronder afwijkt.','These instructions apply to all agents unless overridden below.')),...policies,
      yes('include_in_commits','Smidvi vermelden in commits','Credit Smidvi in commits',t('Voegt Smidvi als co-auteur toe wanneer een agent git-commits maakt.','Adds Smidvi as co-author when an agent creates git commits.'))],save),
    section(t('Spraak naar tekst','Speech to text'),
      note(t('TinyASR herkent spraak op dit apparaat in de taal van de app.','TinyASR recognises speech on this device in the app language.')),speechInfo()),
    section('Gemini Live',note(t('Optionele API-sleutel voor experimentele live spraak via Gemini. TinyASR werkt zonder sleutel.','Optional API key for experimental Gemini Live voice. TinyASR works without a key.')),form(d.gemini_key_set?t('Sleutel vervangen','Replace key'):saveLabel,async()=>{
      await c.write({set_gemini_live_key:{key:key.value}},true);key.value='';
    },row(t('API-sleutel','API key'),key,d.gemini_key_set?t('Opgeslagen','Saved'):t('Niet ingesteld','Not set'))),
      d.gemini_key_set?button(remove,()=>confirmChange(remove,t('Gemini-sleutel verwijderen?','Remove Gemini key?'),()=>c.write('clear_gemini_live_key',true)),'danger'):null),
    section(t('Per agent en agentstemmen','Per-agent settings and voices'),note(voices().length?t('Beluister de lokale stemmen. Start een spraakgesprek via de microfoon in een directe chat.','Preview local voices. Start a voice conversation from the microphone in a direct chat.'):t('Deze browser biedt nu geen lokale stemmen. Opgeslagen keuzes blijven behouden.','This browser currently has no local voices. Saved choices are preserved.')),
      agents.length&&voices().length?button(t('Stemmen willekeurig verdelen','Randomise voices'),async()=>{
        const list=voices();if(!list.length)return;
        for(let i=list.length-1;i>0;i--){const j=Math.floor(Math.random()*(i+1));[list[i],list[j]]=[list[j],list[i]]}
        await save({voices:agents.map((a,i)=>({agent:a.id,speech:list[i%list.length].name,answer:list[i%list.length].name}))});await c.render();
      }):null,filtered(t('Agents zoeken','Search agents'),agents.map(a=>[a.name,a]),individual))
  ];
}
function roles(c){
  const draw=x=>{
    const picks=c.start.agents.map(a=>{
      const choices=x.builtin?access:[['',t('Niet toegewezen','Unassigned')],...access];
      const current=x.agents.find(it=>it.agent===a.id)?.access??choices[0][0];
      const box=select(a.name,current,choices);
      return {node:row(a.name,box),read:()=>({agent:a.id,access:box.value})};
    });
    const refresh=async msg=>{await c.write(msg);await c.write('settings',true)};
    return group((x.builtin&&x.name==='Everyone'?t('Iedereen','Everyone'):x.name)||t('Rol maken','Create role'),editor(x.id?edit:add,x,[nameField,['description',description,'area',null,{maxLength:300}],...picks.map(p=>p.node)],
      v=>refresh({save_role:{...x,...v,agents:picks.map(p=>p.read()).filter(y=>y.access)}})),
      x.id&&!x.builtin?button(remove,()=>confirmChange(remove,x.name,()=>refresh({delete_role:{id:x.id,confirm:true}})),'danger'):null);
  };
  return [note(t('Per agent geldt het hoogste recht uit alle rollen. Beheren omvat routines maken en verwijderen.','The highest permission across roles wins. Management includes creating and deleting routines.')),
    draw({id:'',agents:[]}),filtered(t('Rollen zoeken','Search roles'),c.s.roles.map(x=>[x.name,x]),draw)];
}
async function audit(){
  const q=input(t('Zoeken','Search'),'',{type:'search',placeholder:t('Zoeken','Search')});
  const filter=select(t('Actie','Action'),'',[['',t('Alle wijzigingen','All changes')]]);
  const list=div('set-list'),more=button(t('Meer laden','Load more'),()=>load(true));
  let cursor=null;
  const load=async append=>{
    const {audit:a}=await ask({audit:{query:q.value,action:filter.value,before:append?cursor:null,limit:50}});
    if(!append)list.replaceChildren();
    for(const entry of a.entries){
      if(![...filter.options].some(o=>o.value===entry.action))filter.add(el('option',{value:entry.action},entry.action));
      list.append(row(entry.action+' · '+entry.target,date(entry.at),entry.actor+' · '+entry.before+' → '+entry.after));
    }
    if(!list.childElementCount)list.append(empty());
    cursor=a.entries.at(-1)?.at;more.hidden=!a.more;
  };
  await load(false);
  return [form(t('Zoeken','Search'),()=>load(false),filter,q),list,more];
}
const bytes=n=>{
  const k=Math.max(0,Math.min(4,Math.floor(Math.log(Math.max(n,1))/Math.log(1024))));
  return (n/1024**k).toLocaleString(document.documentElement.lang,{maximumFractionDigits:2})+' '+['B','KiB','MiB','GiB','TiB'][k];
};
function storage(c){
  const s=c.s.storage;
  const label={trash:t('Prullenbak','Deleted agents'),chat_history:t('Chatgeschiedenis','Chat history'),chat_files:t('Chatbestanden','Chat files'),
    agent_workspaces:t('Agentwerkruimten','Agent workspaces'),runtimes:t('Aanbieders','Provider runtimes'),app_data:t('Appgegevens','App data')};
  const size=x=>{
    const title=label[x.id]||x.name;
    const part=s.total_bytes?Math.round(1000*x.bytes/s.total_bytes)/10:null;
    return row(title,div('',bytes(x.bytes)+(part==null?'':' · '+part+'%'),el('meter',{'aria-label':title,max:Math.max(s.total_bytes,x.bytes,1),value:x.bytes})),
      x.agent?x.files+t(' bestanden · ',' files · ')+x.chats+t(' chats',' chats'):'');
  };
  return [section(c.s.server.server_name,row(bytes(s.total_bytes),button(t('Opnieuw meten','Measure again'),()=>c.write('remeasure_storage',true)),
    date(s.measured_at)+' · '+(s.disk_free_bytes?bytes(s.disk_free_bytes)+t(' vrij',' free'):t('Vrije ruimte onbekend','Free space unknown'))),s.categories.map(size)),
    cleanup(c,bytes),section(t('Agents','Agents'),s.agents.length?s.agents.map(size):empty())];
}

function transfer(c){
  // Deliberately exclude secrets, login references, profile, files and agent IDs.
  const allowed=['send_key','chat_sort','show_steps','show_acp_notices','compact_messages','language','theme','bubble_style','chat_background','text_weight','letter_spacing','chat_text_size','chat_line_height','chat_width','glass','moving_faces','pixel_animations','start_animation'];
  const prefs=c.s.preferences;
  const pick=x=>Object.fromEntries(allowed.map(k=>[k,x[k]]));
  if(c.key==='transfer')return [
    section(t('Voorkeuren overdragen','Transfer preferences'),note(t('Exporteert weergave en chatbediening zonder bestanden, accounts, gesprekken of kluis.','Exports appearance and chat controls without files, accounts, chats or vault.')),
      actions(button(t('Voorkeuren downloaden','Download preferences'),()=>download('smidvi.json',{format:'smidvi.preferences.1',values:pick(prefs)})),c.navlink('import',t('Importeren','Import')))),
    section(t('Ander apparaat','Another device'),c.navlink('device',t('Apparaat koppelen','Pair device')))];
  const file=input(t('Voorkeurenbestand','Preferences file'),'',{type:'file',required:true,accept:'.json'});
  return [csvImport(c),section(t('Smidvi-voorkeuren','Smidvi preferences'),form(t('Bestand controleren','Check file'),async()=>{
    const f=file.files[0],bad=t('Ongeldig voorkeurenbestand.','Invalid preferences file.');
    if(f.size>16384)throw bad;
    let data;try{data=JSON.parse(await f.text())}catch{throw bad}
    if(data?.format!=='smidvi.preferences.1'||!data.values||allowed.some(k=>typeof data.values[k]!==typeof prefs[k]))throw bad;
    const values=pick(data.values);
    const changed=allowed.filter(k=>values[k]!==prefs[k]);
    if(!changed.length){report(t('Voorkeuren zijn al gelijk.','Preferences already match.'));return}
    confirmChange(t('Voorkeuren vervangen','Replace preferences'),changed.join(', '),async()=>{
      await c.write({save_preferences:{...prefs,...values}});
      localStorage.setItem('settings.theme','1');localStorage.setItem('settings.language','1');
      if(values.theme==='system')localStorage.removeItem('theme');
      localStorage.setItem('language',values.language);
      location.reload();
    });
  },file))];
}
export function admin(c){
  const s=c.s;
  switch(c.key){
    case 'general':return general(c);
    case 'providers':return providers(c);
    case 'personality':return settings(c,'personality','save_personality',t('Agents','Agents'),[
      note(t('Hier stel je de basisstijl en vaste afspraken in die elke agent op deze server meekrijgt.','Set the baseline reply style and standing rules shared with every agent on this server.')),
      note(t('Een eigen karakter geef je per agent, bij Agent aanpassen.','Give each agent its own character under Edit agent.')),
      ['answer_style',t('Antwoordstijl','Reply style'),[['natural',t('Natuurlijk','Natural')],['classic',t('Klassiek','Classic')]],t('Natuurlijk schrijft direct en vlot; Klassiek houdt antwoorden strakker en formeler.','Natural writes directly and conversationally; Classic keeps replies tighter and more formal.')],
      yes('own_behavior','Eigen gedrag','Custom behaviour',t('Deel deze instructies met alle agents op deze server.','Share these instructions with all agents on this server.')),
      ['about_me',t('Over mij','About me'),'area',t('Korte achtergrond over jou, je voorkeuren en werkcontext die agents mogen meenemen.','Short background about you, your preferences and context that agents can use.')],
      ['rules',t('Regels voor elke agent','Rules for every agent'),'area',t('Vaste afspraken voor toon, werkwijze en grenzen die gelden voor alle agents.','Standing rules for tone, workflow and boundaries that apply to all agents.'),{rows:8}]
    ]);
    case 'defaults':return defaults(c);
    case 'memory':return [settings(c,'memory','save_memory_settings',t('Herinneringen en leren','Memories and learning'),[
      note(t('Bepaalt hoeveel herinneringen en skills agents mogen bewaren en hoe ze nieuwe skills leren.','Controls how many memories and skills agents may keep and how they learn new skills.')),
      num('memories_per_agent','Herinneringen per agent','Memories per agent',1,100000,t('Maximaal aantal herinneringen dat één agent mag bewaren.','The maximum number of memories one agent may keep.')),
      num('review_every_turns','Controle na aantal beurten','Turns between reviews',0,1000,t('Na dit aantal beurten krijgt een agent de opdracht om herinneringen op te schonen en samen te vatten. 0 zet dit uit.','After this many turns, an agent is asked to tidy and consolidate its memories. 0 disables periodic reviews.')),
      num('skills_per_agent','Maximum aantal skills','Maximum number of skills',1,10000,t('Maximaal aantal skills dat elke agent kan gebruiken. Een skill voor alle agents telt voor ieder van hen.','The maximum number of skills each agent can use. A skill for all agents counts for each of them.')),
      ['skill_learning',t('Skills leren','Learn skills'),[['ask',t('Eerst vragen','Ask first')],['auto',auto],['off',off]],t('Bepaal of agents nieuwe skills eerst aan jou voorleggen, automatisch opslaan of geen skills leren.','Choose whether agents ask you to approve new skills, save them automatically or do not learn skills.')],
      yes('learn_from_browser','Leren van browsen','Learn from browsing',t('Mag een agent nieuwe skills leren van websites die hij bezoekt.','May an agent learn new skills from websites it visits.')),
    ]),review(c),actions(link(t('Herinneringen beheren','Manage memories'),'/memory'),link(t('Skills','Skills'),'/skills'))];
    case 'browsers':return [profiles(c),
      c.start.agents.length?collection(c,s.browser_profiles,'browser_profile',[nameField,['agent',t('Agent','Agent'),[['',t('Kies een agent','Choose an agent')],...names(c.start.agents)],null,{required:true}],['proxy','Proxy','text',t('Zonder wachtwoord','Without password')],['user_agent',t('User agent','User agent')],yes('enabled','Actief','Enabled')]):link(t('Eerst een agent maken','Create an agent first'),'/agent/new')];
    case 'sites':return [configOnly(t('Voeg websites toe die agents als vaste verwijzing in hun instructies krijgen. De lijst publiceert geen websites en beperkt geen netwerkverkeer.','Add websites that agents receive as standing references in their instructions. This list does not publish sites or restrict network traffic.')),
      collection(c,s.sites,'site',[nameField,['url','URL','url',null,{required:true,pattern:'https?://.+'}],['note',t('Notitie','Note'),'area']],{agents:true})];
    case 'members':return members(c);
    case 'roles':return roles(c);
    case 'mcp':{
      const update=rules=>c.write({save_mcp_access:{...c.s.mcp_access,rules}},true);
      return [configOnly(t('MCP geeft agents toegang tot extra tools en databronnen. Deze regels leggen vast welke agent welke MCP-server mag gebruiken, maar openen zelf geen externe verbinding.','MCP gives agents access to extra tools and data sources. These rules record which agent may use which MCP server, without opening external connections by themselves.')),
        settings(c,'mcp_access','save_mcp_access','MCP',[yes('enabled','MCP-toegang','MCP access',t('Schakelt MCP-toegangsregels voor agents in of uit.','Enables or disables MCP access rules for agents.'))]),
        collection(c,s.mcp_access.rules,'mcp',[nameField,['server',t('Server','Server'),'text',null,{required:true}],['access',t('Toegang','Access'),access,null,{required:true}]],
          {agents:true,save:x=>update([...c.s.mcp_access.rules.filter(r=>r.id!==x.id),x]),drop:x=>update(c.s.mcp_access.rules.filter(r=>r.id!==x.id))})];
    }
    case 'audit':return audit();
    case 'storage':return storage(c);
    case 'google':return [google(c),settings(c,'google_apps','save_google_apps','Google',[
      configOnly(t('Geen aanmelding of toegang tot Google-gegevens.','No sign-in or access to Google data.')),yes('enabled','Google-apps tonen','Show Google apps')],true)];
    case 'updates':return [...updates(c),
      editor(t('Voorkeur','Preference'),s.updates.settings,[yes('check_on_start','Bij opstarten controleren','Check at startup')],v=>c.write({save_update_settings:v}))];
    case 'desktop':return settings(c,'external_desktop','save_external_desktop',t('Scherm delen','Share screen'),[
      note(t('Na inschakelen kies je in de chat via de microfoon een venster. Kies één beeld of start na controle een reeks in een directe chat. Maximaal 12 beelden in twee minuten. Alleen de eigenaar kan delen. Geen bediening op afstand.','Once enabled, open the microphone menu and choose a window. Choose a single shot or preview and start a series in a direct chat. Up to 12 images in two minutes. Owner only. No remote control.')),
      note(navigator.mediaDevices?.getDisplayMedia?t('Deze browser biedt vensterkeuze.','Window selection is supported.'):t('Deze browser biedt geen schermopname.','Screen capture is unavailable in this browser.')),
      ['access',t('Toegang','Access'),[['nobody',off],['admins',t('Eigenaar met toestemming per opname of sessie','Owner with consent per capture or session')],...(s.external_desktop.access==='all'?[['all',t('Alle leden (oude instelling, alleen eigenaar kan delen)','All members (legacy, only the owner can share)')]]:[])]]]);
    case 'import':case 'transfer':return transfer(c);
    case 'experimental':{
      const labels={live_speech:t('Live spraak','Live speech'),browser_automation:t('Browserbediening','Browser automation'),proactive_sources:t('Proactieve bronnen','Proactive sources')};
      const hints={
        live_speech:t('Testfunctie voor directe spraakgesprekken met ondersteunde aanbieders.','Preview option for live voice sessions with supported providers.'),
        browser_automation:t('Testfunctie voor uitgebreide browseracties door agents.','Preview option for extended browser actions by agents.'),
        proactive_sources:t('Testfunctie om extra bronnen mee te nemen bij proactieve controles.','Preview option to include additional sources during proactive checks.')
      };
      return editor(t('Experimentele functies','Experimental features'),Object.fromEntries(s.experimental.flags.map(x=>[x.id,x.enabled])),
        [configOnly(t('Beschikbaarheid hangt af van de server.','Availability depends on the server.')),...s.experimental.flags.map(x=>[x.id,labels[x.id]||x.description,'bool',hints[x.id]||null])],
        v=>c.write({save_experimental:{flags:s.experimental.flags.map(x=>({...x,enabled:v[x.id]}))}}));
    }
  }
}
