import {canDictate} from './dictation.js';
import {t,el,ask,div,note,section,actions,row,date,button,group,link,download,byId,read,save,select,empty} from './ui.js';

// The server gives English text; the same facts in the language of this screen.
function updateNote(u){
  if(u.check_error)return t('Laatste controle mislukt: ','Last check failed: ')+u.check_error+t('. Er is niets gedownload of geïnstalleerd.','. Nothing was downloaded or installed.');
  if(u.latest_version&&u.update_available)return t('Versie {0} is beschikbaar. Werk de server bij op de host met "smidvi update". De desktop-app werkt zichzelf bij met de eigen knop.','Version {0} is available. Update the server on its host with "smidvi update". The desktop app updates itself with its own button.').replace('{0}',()=>u.latest_version);
  if(u.latest_version)return t('Smidvi {0} is de nieuwste bekende versie. Er is niets gedownload of geïnstalleerd.','Smidvi {0} is the latest known version. Nothing was downloaded or installed.').replace('{0}',()=>u.latest_version);
  return t('Werk de server bij op de host met "smidvi update". De desktop-app werkt zichzelf bij met de eigen knop.','Update the server on its host with "smidvi update". The desktop app updates itself with its own button.');
}
// Only direct user navigation. No background fetches, credentials or referrer.
export function safeUrl(raw){
  try{
    const u=new URL(raw);
    if(u.protocol==='https:'&&!u.username&&!u.password&&!u.search&&!u.hash)return u;
  }catch{}
}
export function visit(raw,label=t('Openen','Open')){
  const url=safeUrl(raw);
  if(!url)return note(t('Gebruik een HTTPS-adres zonder inloggegevens of parameters.','Use HTTPS without credentials or parameters.'));
  return group(label+' · '+url.host,note(url.href),
    el('a',{class:'button',href:url.href,target:'_blank',rel:'noreferrer noopener',referrerPolicy:'no-referrer'},
      t('Open in huidige browser','Open in current browser')));
}
export function siteTools(c,x){
  const area=div('set-list');
  const match=button(t('Bijpassende logins zoeken','Find matching logins'),async()=>{
    const origin=safeUrl(x.url)?.origin;
    if(!origin)return;
    const {vault_items:items}=await ask('vault_items');
    const matches=items.filter(v=>v.kind==='login'&&safeUrl(v.url)?.origin===origin);
    area.replaceChildren(...matches.map(v=>row(v.name,v.username)),matches.length?c.navlink('vault',t('Kluis openen','Open vault')):empty());
  });
  return div('set-list',visit(x.url),safeUrl(x.url)?match:null,area);
}
export function profiles(c){
  const active=c.s.browser_profiles.filter(p=>p.enabled);
  const title=t('Startlijst per profiel','Launch list by profile');
  const help=note(t('Dit filtert de sites per agent. Links gebruiken je huidige browser en cookies. Smidvi kan daar geen apart cookieprofiel, proxy of browseridentiteit afdwingen. Voor een eigen browserprogramma kun je de opties downloaden.','This filters sites by agent. Links use your current browser and cookies. Smidvi cannot enforce separate cookies, proxy or browser identity here. Download options for a separate browser program.'));
  if(!active.length)return section(title,help,note(t('Schakel eerst een profiel in.','Enable a profile first.')));
  const key='smidvi.profile',body=div('set-list');
  const chosen=active.find(p=>p.id===read(key))?.id||active[0].id;
  const draw=id=>{
    const p=active.find(x=>x.id===id);
    const sites=c.s.sites.filter(x=>!x.agents.length||x.agents.includes(p.agent));
    const exportOptions=button(t('Browseropties downloaden','Download browser options'),()=>{
      const options={};
      if(p.user_agent)options.userAgent=p.user_agent;
      if(p.proxy){
        let u;
        try{u=new URL(p.proxy)}catch{}
        if(!u||!['http:','https:','socks5:'].includes(u.protocol)||u.username||u.password||u.search||u.hash||!['','/'].includes(u.pathname))throw t('Controleer de proxy.','Check proxy settings.');
        options.proxy={server:u.protocol+'//'+u.host};
      }
      download('browser-context.json',options);
    });
    body.replaceChildren(row(byId(c.start.agents,p.agent),exportOptions),...(sites.length?sites.map(x=>visit(x.url,x.name)):[empty()]));
  };
  const chooser=select(title,chosen,active.map(x=>[x.id,x.name]),id=>{save(key,id);draw(id)});
  draw(chosen);
  return section(title,help,chooser,body,c.navlink('sites',t('Sites beheren','Manage sites')));
}
export function connectionStatus(c){
  const result=div('set-list');
  const check=button(t('Status ophalen','Get status'),async()=>{
    const {connections:r}=await ask('connection_status');
    result.replaceChildren(row(t('Gekoppelde AI-accounts','Connected AI accounts'),r.accounts_connected+' / '+r.accounts_total),row('SSH',r.ssh_servers),
      row(t('Browserprofielen','Browser profiles'),r.browser_profiles),row(t('Sites','Sites'),r.sites),row(t('MCP-regels','MCP rules'),r.mcp_rules),note(r.note));
  });
  return section(t('Koppelingen','Connections'),note(t('Leest alleen de serverstatus.','Reads server status only.')),check,result,
    actions(link(t('AI-accounts','AI accounts'),'/accounts'),link('SSH','/ssh'),c.navlink('mcp','MCP'),c.navlink('google','Google')));
}
export function google(c){
  if(!c.s.google_apps.enabled)return null;
  return section(t('In de browser','In the browser'),note(t('Opent je eigen Google-sessie. Agents krijgen geen toegang.','Opens your own Google session. No access is granted to agents.')),
    visit('https://mail.google.com/','Gmail'),visit('https://calendar.google.com/','Calendar'),visit('https://drive.google.com/','Drive'));
}
export function speechInfo(){
  const output=el('p',{role:'status'});
  const check=button(t('Spraak controleren','Check voice'),()=>{
    output.textContent=[canDictate()?t('Dicteren ondersteund','Dictation supported'):t('Geen dicteerfunctie','Dictation unavailable'),
      (window.speechSynthesis?.getVoices().filter(v=>v.localService).length||0)+t(' lokale stemmen',' local voices')].join(' · ');
  });
  return div('set-list',check,output);
}
let desktopUpdateState=typeof window!=='undefined'?(window.__SMIDVI_UPDATE_STATE__||null):null;
const desktopUpdateListeners=new Set();
if(typeof window!=='undefined'&&!window.__smidviUpdateListening){
  window.__smidviUpdateListening=true;
  window.addEventListener('smidvi-desktop-update',e=>{
    desktopUpdateState=e.detail||window.__SMIDVI_UPDATE_STATE__||null;
    for(const paint of [...desktopUpdateListeners])paint(desktopUpdateState);
  });
}
const updateBusy=st=>!!st&&['checking','downloading','verifying','installing','restarting'].includes(st.phase);
export function desktopUpdateText(st){
  if(!st||!st.phase)return '';
  const pct=st.percent!=null?' '+st.percent+'%':'';
  switch(st.phase){
    case 'checking':return t('Controleren op updates...','Checking for updates...');
    case 'downloading':return t('Downloaden...','Downloading...')+pct;
    case 'verifying':return t('Checksum controleren...','Verifying checksum...');
    case 'installing':return t('Bezig met installeren. Bevestig eventueel je wachtwoord in het systeemvenster.','Installing. Confirm your password in the system prompt if asked.');
    case 'restarting':return t('Smidvi wordt afgesloten en opnieuw gestart.','Smidvi is closing and will start again.');
    case 'uptodate':return t('Smidvi is up to date.','Smidvi is up to date.')+(st.version?' ('+st.version+')':'');
    case 'error':{
      const detail=st.detail==='the downloaded file did not match SHA256SUMS'
        ?t('Het controlegetal klopt niet. Het pakket is niet geïnstalleerd.','Checksum mismatch. The package was not installed.')
        :st.detail||t('Onbekende fout.','Unknown error.');
      return t('Bijwerken mislukt: ','Update failed: ')+detail;
    }
    default:return st.detail||'';
  }
}
export function updates(c){
  const u=c.s.updates;
  const desktop=typeof window!=='undefined'&&!!window.__SMIDVI_DESKTOP__;
  const selfUpdate=desktop?(window.__SMIDVI_DESKTOP_SELF_UPDATE__||''):'';
  const current=window.__SMIDVI_DESKTOP_VERSION__||'';
  const latest=u.check_error?'':u.latest_version;
  const versionLine=(label,from,to)=>div('release-line',
    el('span',{class:'hint'},label),div('release-values',el('bdi',{},from),
      to?el('span',{'aria-hidden':'true'},'→'):null,
      to?el('strong',{},el('span',{class:'sr-only'},t('Nieuwe versie','New version')+' '),el('bdi',{},to)):null));
  const app=div('release-app');
  const progress=el('progress',{max:100,hidden:true,'aria-label':t('Downloaden...','Downloading...')});
  const check=button(t('Versie controleren','Check version'),()=>c.write('check_updates',true));
  let trigger=null,status=null,paint=()=>{};
  if(selfUpdate){
    trigger=el('button',{type:'button',class:'main'},t('Controleren en bijwerken','Check and update'));
    status=el('p',{class:'hint',role:'status','aria-live':'polite'});
    paint=st=>{
      desktopUpdateState=st||desktopUpdateState;
      const state=desktopUpdateState;
      // The server can use a private feed. Only the native updater knows its target.
      const target=state?.phase!=='uptodate'?state?.version:'';
      if(app.dataset.target!==(target||'')){
        app.dataset.target=target||'';
        app.replaceChildren(versionLine(t('Desktop-app','Desktop app'),current||'Smidvi',target));
      }
      progress.hidden=state?.phase!=='downloading'||!Number.isFinite(state.percent);
      if(!progress.hidden)progress.value=state.percent;
      status.textContent=desktopUpdateText(state);
      status.className=desktopUpdateState?.phase==='error'?'bad':'hint';
      status.setAttribute('role',desktopUpdateState?.phase==='error'?'alert':'status');
      trigger.disabled=updateBusy(desktopUpdateState);
    };
    let checkTimer=0;
    trigger.onclick=()=>{
      clearTimeout(checkTimer);
      desktopUpdateState={phase:'checking'};
      paint(desktopUpdateState);
      checkTimer=setTimeout(()=>{
        if(desktopUpdateState?.phase==='checking'){
          desktopUpdateState={phase:'error',detail:t('Geen reactie van de desktop-app.','No response from the desktop app.')};
          paint(desktopUpdateState);
        }
      },20000);
      location.href='https://smidvi-notify.invalid/update';
    };
    const listener=st=>{
      clearTimeout(checkTimer);
      if(!status.isConnected){desktopUpdateListeners.delete(listener);return}
      paint(st);
    };
    desktopUpdateListeners.add(listener);
    paint(desktopUpdateState);
  }
  const help=desktop
    ?(selfUpdate
      ?t('De desktop-app controleert de nieuwste versie op GitHub, downloadt het pakket, controleert de SHA-256-checksum en installeert de update. Je gegevens en gesprekken blijven staan.','The desktop app checks the latest version on GitHub, downloads the package, verifies the SHA-256 checksum and installs the update. Your data and chats stay.')
      :t('Automatisch bijwerken is alleen beschikbaar in officiële pakketinstallaties. Werk deze kopie anders bij via de releasepagina.','Automatic updates are only available in official package installations. Update this copy manually through the release page instead.'))
    :t('De server vraagt versiegegevens op bij de ingestelde bron, standaard GitHub. Alleen de host kan installeren.','The server contacts its configured release source, GitHub by default. Installation is managed on the host.');
  const server=versionLine(t('Serverversie','Server version'),u.current_version,latest&&u.update_available?latest:'');
  const notes=!u.check_error&&safeUrl(u.release_url)?el('a',{href:u.release_url,target:'_blank',rel:'noreferrer noopener',referrerPolicy:'no-referrer'},t('Versie-informatie','Release notes')):null;
  return [section(c.s.server.server_name,
    desktop?div('release-block',selfUpdate?app:versionLine(t('Desktop-app','Desktop app'),current||'Smidvi',''),
      progress,status,trigger,note(help)):null,
    div('release-block',server,
      latest&&!u.update_available?note(t('Geen nieuwere versie','No newer version')+' · '+latest):null,
      u.check_error?el('p',{class:'bad',role:'alert'},updateNote(u)):null,
      u.checked_at?note(t('Laatst gecontroleerd','Last checked')+' · '+date(u.checked_at)):null,
      actions(check,notes),
      latest&&u.update_available?el('code',{},'smidvi update'):null,
      !desktop&&!u.check_error?note(latest&&u.update_available?help:updateNote(u)):null))];
}
