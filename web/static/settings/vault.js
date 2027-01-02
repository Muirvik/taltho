import {t,el,ask,privateDisplay,div,note,section,actions,row,date,input,button,form,group,fields,selector,names,byId,select,filtered,confirmChange,saveLabel,edit,remove,report} from './ui.js';

const kinds=[
  ['login',t('Login','Login')],['card',t('Kaart','Card')],['contact',t('Contactgegevens','Contact')],
  ['api_key',t('API-sleutel','API key')],['crypto','Crypto']
];
const labels={
  login:[['password',t('Wachtwoord','Password')],['two_step_key',t('Tweestapssleutel','Two-step key')]],
  card:[['number',t('Kaartnummer','Card number')],['holder',t('Kaarthouder','Cardholder')],['expiry',t('Vervaldatum','Expiry date')]],
  contact:[['name',t('Volledige naam','Full name')],['email',t('E-mail','Email')],['phone',t('Telefoon','Phone')],['address',t('Adres','Address')]],
  api_key:[['value',t('Sleutel','Key')]],
  crypto:[['value',t('Geheime waarde','Secret value')]]
};
const titleOf=kind=>kinds.find(x=>x[0]===kind)?.[1]||kind;
function secretField(key,label,exists){
  const box=input(label,'',{type:'password',autocomplete:'new-password',spellcheck:false,autocapitalize:'off',name:'secret_'+key});
  const mode=select(label+' '+t('bewerking','action'),exists?'keep':'replace',
    [['keep',t('Behouden','Keep')],['replace',t('Vervangen','Replace')],['remove',remove]]);
  const refresh=()=>{
    box.hidden=box.disabled=exists&&mode.value!=='replace';
    box.required=exists&&!box.disabled;
    box.value='';
  };
  mode.onchange=refresh;refresh();
  return {node:div('set-list',row(label,exists?mode:box),exists?box:null),
    read:()=>exists&&mode.value!=='replace'?{name:key,change:mode.value}:
      box.value?{name:key,change:{replace:box.value}}:null};
}
function vaultEdit(c,x){
  const htmlName=t('Naam','Name');
  const api=x.kind==='api_key';
  const details=fields(x,[
    ['name',htmlName,'text',null,{required:true,maxLength:120}],
    ...(x.kind==='login'?[['username',t('Gebruikersnaam','Username'),'text',null,{maxLength:300}]]:[]),
    ...(x.kind==='login'||api||x.url?[['url','URL','url',null,{pattern:'https?://.+',maxLength:1000}]]:[]),
    ...(api?[['env_name',t('Omgevingsvariabele','Environment variable'),'text',
      t('Alleen met deze naam krijgt een toegestane agent de sleutel als omgevingsvariabele.','Permitted agents receive the key as an environment variable only with this name.'),
      {pattern:'[A-Za-z_][A-Za-z0-9_]*'}]]:[])
  ]);
  const access=selector(t('Toegestane agents','Allowed agents'),names(c.start.agents),x.agents);
  const defs=new Map(labels[x.kind]);
  for(const key of x.secret_names)if(!defs.has(key))defs.set(key,key);
  const secrets=[...defs].map(([key,title])=>secretField(key,title,x.secret_names.includes(key)));
  const back=button(t('Annuleren','Cancel'),async()=>{c.vaultEdit=null;await c.render(true)});
  const saveItem=async f=>{
    const v=details.values();
    if(v.url){
      const u=new URL(v.url);
      if(u.username||u.password||u.search||u.hash)throw t('Gebruik een URL zonder inloggegevens, query of fragment.','Use a URL without credentials, query or fragment.');
    }
    const changes=secrets.map(a=>a.read()).filter(Boolean);
    if(!changes.some(a=>a.change!=='remove'))throw t('Vul ten minste één geheim veld in.','Enter at least one secret field.');
    if(api&&!changes.some(a=>a.name==='value'&&a.change!=='remove')&&!x.id)throw t('Vul de sleutel in.','Enter the key.');
    const data={id:x.id,kind:x.kind,username:x.username,url:x.url,env_name:x.env_name,...v,agents:access.values(),fields:changes};
    const commit=async()=>{
      if(!c.alive())return;
      const {vault_item}=await c.write({save_vault_item:data});
      if(!vault_item)return;
      f.reset();c.vaultEdit=null;c.filter='';await c.render(true);
    };
    if(changes.some(a=>a.change==='remove'))return confirmChange(t('Velden verwijderen','Remove fields'),v.name+' · '+changes.filter(a=>a.change==='remove').map(a=>defs.get(a.name)).join(', '),commit);
    await commit();
  };
  return section(titleOf(x.kind)+' · '+(x.id?edit:t('Nieuw item','New item')),form(saveLabel,saveItem,
    note(t('Naam, gebruikersnaam en URL zijn zichtbaar. Zet geheimen alleen in de afgeschermde velden.','Name, username and URL are visible. Only enter secrets in the protected fields.')),
    details.rows,el('h3',{},t('Afgeschermde velden','Protected fields')),
    x.id?note(t('Bestaande waarden worden niet opgehaald. Kies per veld wat er moet gebeuren.','Stored values are never fetched. Choose how to handle each field.')):null,
    secrets.map(a=>a.node),access,back));
}
export function csvImport(c){
  const title=t('Kluis importeren uit CSV','Import vault from CSV');
  const file=input(title,'',{type:'file',required:true,accept:'.csv,text/csv'});
  const help=t('Maximaal 1.000 regels met één veld per nieuw item. Gebruik agent-ID’s gescheiden door een puntkomma. Leeg geeft niemand toegang.','Up to 1,000 rows, one field per new item. Separate agent IDs with semicolons. Blank grants no access.');
  return group(title,note(help),el('code',{},'name,kind,username,url,env_name,agents,secret_name,secret_value'),
    note(kinds.map(x=>x[0]).join(', ')),note(t('Zet geheimen alleen in secret_value. De andere kolommen zijn zichtbaar.','Only put secrets in secret_value. Other columns are visible.')),c.start.agents.map(a=>row(a.name,el('code',{},a.id))),
    form(t('Importeren','Import'),async()=>{
      const f=file.files[0];
      if(f.size>2*1024*1024)throw t('Kies een CSV van maximaal 2 MB.','Choose a CSV of up to 2 MB.');
      confirmChange(t('Importeren','Import'),f.name+' · '+t('Nieuwe items worden toegevoegd.','New items will be added.'),async()=>{
        const csv=await f.text();
        if(csv.trim().split(/\r?\n/).length>1001)throw t('Te veel regels.','Too many rows.');
        const {vault_import:r}=await c.write({import_vault_csv:{csv,confirm:true}});
        file.value='';
        if(c.key==='vault')await c.render(true);
        report(t('Toegevoegd ','Added ')+r.imported+t(', overgeslagen ',', skipped ')+r.skipped);
      });
    },file));
}
// Keep one code in this dialog only. Do not copy, log or auto-renew it.
function showCode(item){
  const title=t('Tweestapscode','Two-step code');
  const box=el('dialog',{class:'set-confirm','aria-label':title});
  const display=el('b',{class:'vault-code',translate:false});
  const status=el('p',{class:'hint'});
  const request=el('button',{type:'button',class:'main'},t('Code tonen','Show code'));
  const close=button(t('Sluiten','Close'),()=>dismiss());
  let timer,release,active=true;
  const listeners=new AbortController();
  function dismiss(){
    active=false;
    clearInterval(timer);display.replaceChildren();
    release?.();release=null;listeners.abort();box.close();box.remove();
  }
  request.onclick=async()=>{
    if(!active||document.hidden||request.disabled)return;
    const began=performance.now();
    request.disabled=true;
    status.textContent=t('Code ophalen...','Fetching code...');
    try{
      release=await privateDisplay();
      if(!active||document.hidden||!box.open||!box.isConnected){dismiss();return}
      if(!release){
        request.disabled=false;
        status.textContent=t('Stop eerst schermdelen of sluit de code in het andere tabblad.','Stop sharing or close the code in the other tab first.');
        return;
      }
      const {totp}=await ask({vault_totp:{id:item.id}});
      if(!active||document.hidden||!box.open||!box.isConnected){dismiss();return}
      if(totp?.item_id!==item.id||!/^\d{6,8}$/.test(totp.code)||!Number.isInteger(totp.seconds_left)||
        totp.seconds_left<1||totp.seconds_left>120||!Number.isSafeInteger(totp.at))throw Error();
      const until=began+1000*totp.seconds_left-(totp.at%1000);
      display.textContent=totp.code;
      const tick=()=>{
        const left=Math.ceil((until-performance.now())/1000);
        if(!active||!box.isConnected||document.hidden){dismiss();return}
        if(left<=0){
          clearInterval(timer);display.replaceChildren();release?.();release=null;request.disabled=false;
          status.textContent=t('Code verlopen.','Code expired.');return
        }
        status.textContent=t('Geldig voor ','Valid for ')+left+' s';
      };
      timer=setInterval(tick,150);tick();close.focus();
    }catch{
      display.replaceChildren();release?.();release=null;request.disabled=false;
      status.textContent=t('Geen code beschikbaar. Controleer de tweestapssleutel en je verbinding.','No code available. Check the two-step key and connection.');
    }
  };
  box.append(el('h2',{},title),el('strong',{},item.name),
    note(t('Alleen voor jou. Stop schermdeling en controleer de website voordat je de code zelf invult. Geef hem nooit aan een agent.','For your eyes only. Stop screen sharing and check the site before entering the code yourself. Never give it to an agent.')),
    display,status,actions(close,request));
  for(const name of ['pagehide','blur','popstate','smidvi-disconnected','offline'])
    window.addEventListener(name,dismiss,{signal:listeners.signal});
  document.addEventListener('visibilitychange',dismiss,{signal:listeners.signal});
  box.oncancel=box.onclose=()=>{if(active)dismiss()};
  document.querySelector('smidvi-settings').append(box);box.showModal();close.focus();
}
export async function vault(c){
  if(c.vaultEdit)return vaultEdit(c,c.vaultEdit);
  const {vault_items:items}=await ask('vault_items');
  const newItem=kind=>{c.vaultEdit={id:'',name:'',kind,url:'',username:'',env_name:'',agents:[],secret_names:[]};return c.render(true)};
  const list=div('set-list'),tabs=actions();
  const paint=()=>{
    const entries=items.filter(x=>!c.filter||x.kind===c.filter);
    for(const b of tabs.children)b.setAttribute('aria-pressed',b.dataset.kind===(c.filter||''));
    list.replaceChildren(filtered(t('Kluis doorzoeken','Search vault'),entries.map(x=>[[x.name,x.username,x.env_name,x.url].join(' '),x]),x=>{
      const rights=x.agents.map(id=>byId(c.start.agents,id)).join(', ')||t('Geen agents','No agents');
      const details=[titleOf(x.kind),x.username,x.env_name,x.url,rights,date(x.updated)].filter(Boolean).join(' · ');
      const update=button(edit,async()=>{c.vaultEdit=(await ask({vault_item:{id:x.id}})).vault_item;await c.render(true)});
      const del=button(remove,()=>confirmChange(t('Item verwijderen','Delete item'),x.name+' · '+t('Alle geheime velden gaan definitief verloren.','All secret fields will be permanently lost.'),async()=>{
        await c.write({delete_vault_item:{id:x.id,confirm:true}});await c.render(true);
      }),'danger');
      update.setAttribute('aria-label',edit+' '+x.name);del.setAttribute('aria-label',remove+' '+x.name);
      const code=!c.start.member&&x.secret_names.some(k=>['two_step_key','totp','two_factor_key'].includes(k))
        ?button(t('Tweestapscode','Two-step code'),()=>showCode(x)):null;
      return row(x.name,actions(code,update,del),details);
    }));
  };
  for(const [kind,name] of [['',t('Alle','All')],...kinds]){
    const b=button(name+' ('+items.filter(x=>!kind||x.kind===kind).length+')',()=>{c.filter=kind;paint()});
    b.dataset.kind=kind;tabs.append(b);
  }
  paint();
  return [group(t('Nieuw item','New item'),actions(kinds.map(([kind,name])=>button(name,()=>newItem(kind))))),
    section(t('Opgeslagen items','Saved items'),note(t('Alleen API-sleutels met een variabelenaam worden doorgegeven. Tweestapscodes kun je zelf tonen. Geen automatisch invullen.','Only API keys with a variable name are passed through. View two-step codes on request. No autofill.')),tabs,list),csvImport(c)];
}
