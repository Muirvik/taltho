// Workflows: steps that agents do one after the other. And the marketplace with skills and examples.
import {t,el,ask,div,note,section,actions,row,link,date,input,text,select,toggle,button,form,confirmChange,report,empty,go,names,remove} from './ui.js';

const states={working:t('Bezig','Working'),waiting:t('Wacht op akkoord','Waits for approval'),done:t('Klaar','Done'),failed:t('Mislukt','Failed'),stopped:t('Gestopt','Stopped')};
// The same codes as notice() in web/src/words.rs.
const problems={
  '#workflow_agent':t('De agent van deze stap bestaat niet meer.','The agent of this step no longer exists.'),
  '#restarted':t('De server herstartte tijdens deze stap.','The server restarted during this step.'),
  '#changed':t('De agent is gewijzigd tijdens deze stap.','The agent was changed during this step.'),
  '#refused':t('Het AI-model wilde deze stap niet doen.','The AI did not want to do this step.'),
  '#limit':t('Het antwoord was te lang en is afgebroken.','The answer was too long and got cut off.'),
  '#empty':t('Er kwam geen antwoord.','There was no answer.'),
  '#silent':t('Het AI-model gaf geen teken van leven meer.','The AI gave no sign of life any more.'),
  '#quota':t('De limiet van dit AI-account is bereikt.','This AI account reached its limit.'),
  '#pool_empty':t('Er is geen vrij account in de pool.','There is no free account in the pool.'),
  '#sign_in':t('Deze AI is niet aangemeld.','This AI is not signed in.'),
  '#no_brain':t('Deze agent heeft geen geldige AI.','This agent has no valid AI.'),
  '#brain':t('Het AI-programma gaf een fout.','The AI program gave an error.'),
  '#box':t('De afgeschermde computer kon niet starten.','The shielded computer could not start.'),
  '#rights':t('De rechten zijn niet ingesteld.','The rights are not set.'),
  '#vault':t('De kluis of het AI-account kon niet worden gebruikt.','The vault or AI account could not be used.')};
export function problem(text){
  const at=text.search(/\s/),code=at<0?text:text.slice(0,at);
  let more=at<0?'':text.slice(at+1);
  if(!problems[code])return text;
  if(code==='#quota'){
    const [until,said='']=more.split('\t');
    more=(Number(until)>Date.now()?t('Weer vrij ','Free again ')+date(Number(until))+'. ':'')+said;
  }
  return (problems[code]+' '+more).trim();
}
const chatUrl=id=>'/chat/'+encodeURIComponent(id);

/// Ready examples. The owner chooses the agents before anything is saved.
export const examples=[
  {name:t('Schrijven en nakijken','Write and review'),description:t('De eerste schrijft, de tweede controleert, de eerste verbetert.','One writes, another checks, the first improves.'),steps:[
    {who:0,prompt:t('Schrijf een eerste versie op basis van de opdracht.','Write a first version based on the request.')},
    {who:1,prompt:t('Controleer de tekst op fouten, gaten en onduidelijkheden. Geef een korte lijst.','Check the text for mistakes, gaps and unclear parts. Give a short list.')},
    {who:0,prompt:t('Verwerk de opmerkingen en geef de definitieve versie.','Process the remarks and give the final version.'),ask_first:true}]},
  {name:t('Uitzoeken en samenvatten','Research and summarise'),description:t('Zoekt bronnen, controleert ze en maakt een samenvatting.','Finds sources, checks them and makes a summary.'),steps:[
    {who:0,prompt:t('Zoek betrouwbare bronnen over de opdracht en noteer de feiten met hun bron.','Find reliable sources about the request and write down the facts with their source.')},
    {who:1,prompt:t('Controleer of de bronnen de feiten ondersteunen. Streep weg wat niet klopt.','Check that the sources support the facts. Drop what is wrong.')},
    {who:0,prompt:t('Maak een samenvatting van één pagina met de conclusie bovenaan.','Make a one page summary with the conclusion first.')}]},
  {name:t('Bouwen met akkoord','Build with approval'),description:t('Maakt een plan, wacht op jou, bouwt en test.','Makes a plan, waits for you, builds and tests.'),steps:[
    {who:0,prompt:t('Maak een kort plan voor de opdracht, met risico’s. Voer nog niets uit.','Make a short plan for the request, with risks. Do not carry out anything yet.')},
    {who:0,prompt:t('Voer het plan uit.','Carry out the plan.'),ask_first:true},
    {who:1,prompt:t('Test het resultaat en meld wat niet werkt.','Test the result and report what does not work.')}]}
];
const people=[
  {name:t('Onderzoeker','Researcher'),role:t('Zoekt uit en noemt bronnen','Finds out and names sources'),color:'#38a889',accessory:'glasses',instructions:t('Zoek eerst in betrouwbare bronnen. Noem bij elk feit de bron en zeg wat je niet kon controleren.','Look in reliable sources first. Name the source with each fact and say what you could not check.')},
  {name:t('Redacteur','Editor'),role:t('Maakt teksten helder','Makes texts clear'),color:'#6c86ea',accessory:'bow_tie',instructions:t('Schrijf kort en gewoon. Verander de betekenis niet en laat zien wat je wijzigde.','Write short and plain. Do not change the meaning and show what you changed.')},
  {name:t('Controleur','Reviewer'),role:t('Zoekt fouten in werk van anderen','Looks for mistakes in the work of others'),color:'#e5675c',accessory:'shades',instructions:t('Controleer het werk zoals een kritische collega. Meld alleen echte problemen, met bewijs en een voorstel.','Check the work like a critical colleague. Report only real problems, with evidence and a proposal.')},
  {name:t('Planner','Planner'),role:t('Maakt van wensen een plan','Turns wishes into a plan'),color:'#c9a227',accessory:'cap',instructions:t('Splits een wens op in kleine stappen met een volgorde. Vraag door als een keuze van de eigenaar nodig is.','Split a wish into small steps in order. Ask when the owner has to choose.')}
];

function flowEditor(c,w,done){
  const agents=names(c.start.agents);
  const name=input(t('Naam','Name'),w.name,{required:true,maxLength:80});
  const about=input(t('Waarvoor','What for'),w.description||'',{maxLength:300});
  const steps=w.steps.length?w.steps.map(s=>({...s})):[{agent:agents[0][0],prompt:'',ask_first:false}];
  const list=el('ol',{class:'flow-steps'});
  const paint=()=>list.replaceChildren(...steps.map((s,i)=>{
    const swap=by=>{[steps[i],steps[i+by]]=[steps[i+by],steps[i]];paint()};
    const box=select(t('Agent van stap ','Agent of step ')+(i+1),s.agent,agents);
    if(box.selectedIndex<0){box.selectedIndex=0;s.agent=box.value}
    box.addEventListener('change',()=>{s.agent=box.value});
    return el('li',{},row(t('Stap ','Step ')+(i+1),box),
      text(t('Opdracht van stap ','Task of step ')+(i+1),s.prompt,{rows:3,required:true,maxLength:20000,placeholder:t('Wat moet deze agent doen?','What should this agent do?'),oninput:e=>{s.prompt=e.target.value}}),
      row(t('Eerst akkoord vragen','Ask for approval first'),toggle(t('Eerst akkoord vragen bij stap ','Ask for approval first at step ')+(i+1),!!s.ask_first,v=>{s.ask_first=v})),
      actions(i?button(t('Omhoog','Up'),()=>swap(-1)):null,i<steps.length-1?button(t('Omlaag','Down'),()=>swap(1)):null,steps.length>1?button(remove,()=>{steps.splice(i,1);paint()},'danger'):null));
  }));
  paint();
  return form(t('Opslaan','Save'),async()=>{
    await ask({save_workflow:{...w,name:name.value.trim(),description:about.value.trim(),steps}});
    report(t('Opgeslagen','Saved'));await done();
  },el('label',{class:'field'},t('Naam','Name'),name),el('label',{class:'field'},t('Waarvoor','What for'),about),list,
    actions(button(t('Stap toevoegen','Add step'),()=>{if(steps.length>=20)throw t('Een workflow heeft hooguit 20 stappen.','A workflow has at most 20 steps.');steps.push({agent:agents[0][0],prompt:'',ask_first:false});paint()})));
}

const filled=(c,x)=>({id:'',name:x.name,description:x.description,steps:x.steps.map(s=>({agent:(c.start.agents[s.who]||c.start.agents[0]).id,prompt:s.prompt,ask_first:!!s.ask_first}))});

let drafted=null;
export async function workflows(c){
  if(!c.start.agents.length)return [note(t('Maak eerst een agent.','Make an agent first.')),actions(link(t('Nieuwe agent','New agent'),'/agent'))];
  const {workflows:f}=await ask('workflows');
  const redraw=()=>c.render();
  const act=(r,goOn)=>async()=>{await ask({continue_workflow:{run:r.id,go:goOn}});await redraw()};
  const run=r=>div('set-account',el('header',{},el('b',{},r.name),el('span',{class:'badge'+(r.state==='done'?' good':'')},states[r.state])),
    note([t('Stap ','Step ')+Math.min(r.step+1,r.steps.length)+t(' van ',' of ')+r.steps.length,c.start.agents.find(a=>a.id===r.steps[Math.min(r.step,r.steps.length-1)]?.agent)?.name,date(r.at)].filter(Boolean).join(' · ')),
    r.problem?note(problem(r.problem)):null,
    r.state==='waiting'?el('blockquote',{},r.steps[r.step]?.prompt):null,
    actions(link(t('Gesprek openen','Open chat'),chatUrl(r.chat)),
      r.state==='waiting'?button(t('Akkoord, ga door','Approve and go on'),act(r,true),'main'):r.state==='failed'?button(t('Stap opnieuw proberen','Try the step again'),act(r,true)):null,
      ['waiting','failed','working'].includes(r.state)?button(t('Stoppen','Stop'),act(r,false),'danger'):null));
  const card=w=>{
    const wish=text(t('Opdracht voor ','Request for ')+w.name,'',{rows:2,placeholder:t('Waar gaat het deze keer over? (mag leeg)','What is it about this time? (may be empty)')});
    const gone=w.steps.some(s=>!c.start.agents.some(a=>a.id===s.agent));
    return el('details',{class:'set-group','data-key':w.id},el('summary',{},w.name),note([w.description,w.steps.length+t(' stappen',' steps'),w.last?t('laatst ','last ')+date(w.last):''].filter(Boolean).join(' · ')),
      gone?note(t('Een agent uit deze workflow bestaat niet meer. Kies een andere.','An agent of this workflow no longer exists. Choose another one.')):null,
      gone?null:form(t('Starten','Start'),async()=>{const {workflow_run:r}=await ask({run_workflow:{id:w.id,input:wish.value}});go(chatUrl(r.chat))},wish),
      el('details',{class:'set-group','data-key':w.id+'-edit'},el('summary',{},t('Stappen wijzigen','Change steps')),flowEditor(c,w,redraw)),
      actions(button(remove,()=>confirmChange(t('Workflow verwijderen','Delete workflow'),w.name+t('. Lopende runs stoppen. De gesprekken blijven staan.','. Its runs stop. The chats stay.'),async()=>{await ask({delete_workflow:{id:w.id}});await redraw()}),'danger')));
  };
  const fresh=drafted;drafted=null;
  const first=el('details',{class:'set-group','data-key':'new'},el('summary',{},t('Nieuwe workflow','New workflow')),flowEditor(c,fresh||{id:'',name:'',description:'',steps:[]},async()=>{first.open=false;await redraw()}));
  if(fresh)first.open=true;
  const live=f.runs.filter(r=>['working','waiting','failed'].includes(r.state)),past=f.runs.filter(r=>!live.includes(r)).slice(0,10);
  // A run goes on by itself, so the page looks again while the person is not writing here.
  const look=()=>{
    if(!c.alive())return;
    const busy=document.activeElement?.closest?.('smidvi-page :is(form,details)')||document.querySelector('smidvi-page details[open]');
    if(busy)setTimeout(look,4000);else redraw().catch(()=>{});
  };
  clearTimeout(workflows.timer);
  if(live.some(r=>r.state==='working'))workflows.timer=setTimeout(look,4000);
  return [note(t('Een workflow laat agents na elkaar werken in één gesprek. Elke stap krijgt het antwoord van de vorige.','A workflow lets agents work one after the other in one chat. Each step gets the answer of the one before it.')),
    live.length?section(t('Loopt nu','Running now'),live.map(run)):null,
    el('section',{},el('h2',{},t('Jouw workflows','Your workflows')),div('page-group',f.list.map(card),first)),
    section(t('Voorbeelden','Examples'),examples.map(x=>row(x.name,button(t('Gebruiken','Use'),()=>{drafted=filled(c,x);return redraw()}),x.description))),
    past.length?section(t('Eerder','Earlier'),past.map(run)):null];
}

const category=id=>({coaching:t('Coaching','Coaching'),engineering:t('Techniek','Engineering'),everyday:t('Dagelijks','Everyday'),learning:t('Leren','Learning'),operations:t('Organisatie','Operations'),product:t('Product','Product'),research:t('Onderzoek','Research'),work:t('Werk','Work')})[id]||id;

/// A ready agent with what it brings: shown first, added with one button.
function offered(o,have,brain){
  const box=div('set-list');
  const block=(title,list)=>list.length?[el('h3',{},title),el('ul',{},list.map(x=>el('li',{},x)))]:null;
  const parts=list=>list.map(p=>p.description?p.name+': '+p.description:p.name);
  const show=()=>box.replaceChildren(...[
    o.job?note(o.job):null,o.not_job?note(o.not_job):null,
    o.limit?el('p',{class:'hint'},el('b',{},o.limit)):null,
    o.needs.length?note(t('Werkt ook met: ','Also works with: ')+o.needs.join(', ')):null,
    block(t('Probeer te vragen','Try asking'),o.starters),
    block(t('Skills','Skills'),parts(o.skills)),
    block(t('Routines, uit tot jij ze aanzet','Routines, off until you turn them on'),parts(o.routines)),
    el('details',{},el('summary',{},t('Instructies','Instructions')),el('pre',{class:'output'},o.instructions)),
    actions(brain?button(t('Toevoegen','Add'),async()=>{
      const {agent:a}=await ask({add_library_agent:{id:o.id,brain}});
      go('/agent/'+encodeURIComponent(a.id));
    },'main'):null,button(t('Sluiten','Close'),()=>box.replaceChildren()))
  ].flat().filter(Boolean));
  const about=[category(o.category),o.summary,have.has(o.name.toLowerCase())?t('Toegevoegd','Added'):''].filter(Boolean).join(' · ');
  return div('set-list',row(o.name,button(t('Bekijken','View'),show),about),box);
}

export async function marketplace(c){
  const q=input(t('Skills zoeken','Search skills'),'',{type:'search',placeholder:t('Skills zoeken','Search skills')});
  const list=div('set-list'),count=note('');
  let turn=0,wait;
  const have=new Set(c.start.skills.map(s=>s.name.toLowerCase()));
  const open=async(s,box)=>{
    const {skill_preview:p}=await ask({skill_library_preview:{index:s.index}});
    box.replaceChildren(el('pre',{class:'output'},p.body.slice(0,6000)),p.files?note(p.files+t(' extra bestanden uit de bron doen niet mee.',' extra files of the source are not included.')):null,
      actions(button(t('Toevoegen voor alle agents','Add for all agents'),async()=>{
        await ask({save_skill:{id:'',name:p.name,description:p.description,body:p.body,on:true,all_agents:true,agents:[],at:0,updated:0}});
        report(t('Toegevoegd. Je vindt hem bij Skills.','Added. You find it under Skills.'));have.add(p.name.toLowerCase());await find();
      },'main'),button(t('Sluiten','Close'),()=>box.replaceChildren())));
  };
  const find=async()=>{
    const n=++turn,{library:r}=await ask({skill_library:{query:q.value.trim(),source:null}});
    if(n!==turn)return;
    count.textContent=r.problem||r.matched.toLocaleString(document.documentElement.lang)+t(' skills gevonden',' skills found');
    list.replaceChildren(...r.skills.slice(0,40).map(s=>{
      const box=div('set-list');
      return div('set-list',row(s.name,have.has(s.name.toLowerCase())?t('Toegevoegd','Added'):button(t('Bekijken','View'),()=>open(s,box)),[s.description,r.sources[s.source]?.name].filter(Boolean).join(' · ')),box);
    }));
  };
  q.oninput=()=>{clearTimeout(wait);wait=setTimeout(()=>find().catch(()=>{}),250)};
  await find();
  const brain=c.start.brains.find(b=>!b.problem)?.id||c.start.brains[0]?.id;
  const {agent_library:ready}=await ask('agent_library');
  const names=new Set(c.start.agents.map(a=>a.name.toLowerCase()));
  return [section(t('Kant-en-klare agents','Ready-made agents'),note(t('Met instructies, skills en routines. De teksten zijn Engels. Lees ze voordat je een agent toevoegt.','With instructions, skills and routines. The texts are in English. Read them before you add an agent.')),
      ready.map(o=>offered(o,names,brain)),
      actions(el('a',{class:'button',href:'https://hermesagent.com/marketplace?kind=agents',target:'_blank',rel:'noopener noreferrer',referrerPolicy:'no-referrer'},t('Uit de catalogus van Hermes Agent (MIT)','From the Hermes Agent catalog (MIT)')))),
    section(t('Eenvoudige agents','Simple agents'),people.map(p=>row(p.name,brain?button(t('Toevoegen','Add'),async()=>{
      const {agent:a}=await ask({save_agent:{name:p.name,role:p.role,color:p.color,accessory:p.accessory,instructions:p.instructions,brain,trust:'ask'}});
      go('/agent/'+encodeURIComponent(a.id));
    }):null,p.role))),
    section(t('Werkstromen','Workflows'),examples.map(x=>row(x.name,button(t('Gebruiken','Use'),()=>{drafted=c.start.agents.length?filled(c,x):null;go('/workflows')}),x.description))),
    section(t('Skills','Skills'),note(t('Lees een skill voordat je hem toevoegt: je agents volgen wat erin staat.','Read a skill before you add it: your agents follow what it says.')),q,count,list,actions(link(t('Mijn skills','My skills'),'/skills')))];
}
