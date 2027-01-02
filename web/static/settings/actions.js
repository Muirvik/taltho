import {t,el,toggle,ask,div,note,section,actions,row,date,input,button,form,group,fields,editor,selector,names,filtered,confirmChange,saveLabel,remove,empty,report,link,download,privateDisplay} from './ui.js';

const roles=[['viewer',t('Alleen lezen','Read only')],['member',t('Chatten','Chat')]];
const roleName=id=>roles.find(x=>x[0]===id)?.[1]||id;

// Only deliver the one-time code to the person who just created the invitation.
// Never put it in a URL, a notification, browser storage or a draft.
function inviteCode(c,issued){
  if(!c.alive())return;
  const title=t('Uitnodigingscode','Invitation code');
  const dialog=el('dialog',{class:'set-confirm','aria-label':title});
  const code=input(title,issued.code,{type:'password',readOnly:true,spellcheck:false});
  const message=el('p',{role:'status'});
  let unlock=null;
  const hide=()=>{
    code.type='password';
    reveal.textContent=t('Tonen','Show');
    unlock?.();unlock=null;
  };
  const close=()=>{
    hide();
    code.value='';
    document.removeEventListener('visibilitychange',onHide);
    removeEventListener('pagehide',close);
    removeEventListener('smidvi-disconnected',close);
    dialog.close();dialog.remove();
  };
  const onHide=()=>{if(document.hidden)close()};
  const reveal=button(t('Tonen','Show'),async()=>{
    if(code.type==='password'){
      const release=await privateDisplay();
      if(!dialog.open){release?.();return}
      if(!release){message.textContent=t('Sluit de code of schermdeling in het andere tabblad.','Close the code or share in the other tab.');return}
      unlock=release;
      code.type='text';
      reveal.textContent=t('Verbergen','Hide');
    }else{
      hide();
    }
  });
  const copy=button(t('Code kopiëren','Copy code'),async()=>{
    try{await navigator.clipboard.writeText(code.value);message.textContent=t('Gekopieerd. Deel de code privé.','Copied. Share the code privately.')}
    catch{message.textContent=t('Kopiëren mislukt. Gebruik Tonen.','Copy failed. Use Show.')}
  });
  dialog.append(el('h2',{},title),note(issued.invite.label+' · '+roleName(issued.invite.role)+' · '+date(issued.invite.until)),
    note(t('Alleen nu beschikbaar. Deel de code privé. De ontvanger kiest op het inlogscherm Uitnodiging gebruiken. Wijs daarna agents toe bij Leden.','Available once. Share privately. The recipient selects Use an invitation at sign-in. Then grant agent access under Members.')),
    code,actions(reveal,copy),message,button(t('Sluiten','Close'),close));
  dialog.oncancel=close;
  document.addEventListener('visibilitychange',onHide);
  addEventListener('pagehide',close);
  addEventListener('smidvi-disconnected',close);
  document.querySelector('smidvi-settings').append(dialog);
  dialog.showModal();
}
export function invitations(c){
  const show=x=>{
    const state=x.revoked?t('Ingetrokken','Revoked'):x.uses>=x.max_uses?t('Opgebruikt','Used up'):x.until<=Date.now()?t('Verlopen','Expired'):'';
    const revoke=()=>confirmChange(t('Intrekken','Revoke'),x.label,()=>c.write({revoke_invite:{id:x.id}},true));
    return row(x.label,state||button(t('Intrekken','Revoke'),revoke,'danger'),
      [roleName(x.role),date(x.until),x.uses+' / '+x.max_uses].join(' · '));
  };
  return [note(t('Een code geeft toegang tot een nieuw account zonder agents. Je deelt de code zelf.','A code creates an account without agents. You share the code yourself.')),
    editor(t('Uitnodiging maken','Create invitation'),{hours:24,max_uses:1,role:'viewer'},[
      ['label',t('Omschrijving','Label'),'text',null,{required:true,maxLength:80}],['role',t('Rol','Role'),roles],
      ['hours',t('Geldig (uur)','Valid for (hours)'),'number',null,{min:1,max:720}],['max_uses',t('Maximaal gebruik','Maximum uses'),'number',null,{min:1,max:100}]
    ],async v=>{
      const {invite_made}=await c.write({create_invite:v});
      inviteCode(c,invite_made);
      await c.write('settings',true);
    },t('Code maken','Create code')),
    section(t('Uitnodigingen','Invitations'),c.s.invites.length?c.s.invites.map(show):empty()),
    c.navlink('members',t('Leden beheren','Manage members'))];
}
export function members(c){
  const list=c.s.members;
  const allowed=c.start.agents.filter(a=>c.s.roles.some(r=>r.agents.some(x=>x.agent===a.id&&['manage','chat'].includes(x.access))));
  const redraw=async msg=>{await c.write(msg);await c.write('settings',true)};
  const caution=t('Kies voor leden een afgeschermde agent. Bij volledige rechten staat de server alleen een expliciet veilig verklaard AI-programma toe, zonder lokale aanmelding of beheerdersrechten. Gebruik daar nooit een programma dat zelf bestanden kan lezen of opdrachten kan uitvoeren.','Choose an isolated agent. With full rights, the server only accepts a provider explicitly marked safe for members, without local sign-in or elevated privileges. Never mark a program safe if it can access files or run commands.');
  const apart=t('Elk lid werkt met een agent in een eigen, afgeschermde computer. Vink je een agent met volledige rechten aan, dan kan dat lid alles op de server lezen en veranderen. De AI-aanmelding van een agent kan een lid die ermee praat mogelijk lezen.','Each member works with an agent in a separate computer of its own. If you tick an agent with full rights, that member can read and change everything on the server. A member who talks with an agent may be able to read its AI sign-in.');
  const warning=v=>c.start.per_agent?apart:caution;
  const card=m=>{
    if(m.owner)return row(m.name,t('Eigenaar','Owner'),date(m.at));
    const title=m.name+' · '+(m.active?roleName(m.role):t('Inactief','Inactive'));
    const switchRow=(title,control,help)=>el('label',{class:'set-row member-toggle'},
      el('span',{class:'set-label'},el('b',{},title),help?el('span',{class:'hint'},help):null),control);
    const grants=allowed.map(a=>{
      const saved=m.limits?.[a.id]||{};
      const shielded=c.start.rights==='shielded'||(c.start.per_agent&&!a.full);
      const access=toggle(a.name,m.allowed_agents.includes(a.id));
      const make=(label,on,disabled=false)=>toggle(a.name+' · '+label,!disabled&&on,null,{disabled});
      const files=make(t("Bijlagen", "Attachments"),!saved.no_files,!!a.limits?.no_files);
      const net=make(t("Internet", "Internet"),!saved.offline,!!a.limits?.offline);
      const lan=make(t("Thuisnetwerk", "Local network"),!!saved.lan,!a.network);
      const full=make(t('Ook met volledige rechten','Also with full rights'),m.full_agents?.includes(a.id));
      const off=t("Uitgeschakeld bij de agent.", "Disabled for the agent.");
      const lanDefaultHelp=t("Geeft ook toegang tot apparaten op je netwerk. Laat dit normaal uit.", "Also allow access to devices on your network. Usually best left off.");
      const lanNetOffHelp=t("Schakel eerst Internet in.", "Turn on Internet first.");
      const lanRow=shielded&&c.start.workspace_limits?switchRow(t("Thuisnetwerk", "Local network"),lan,a.network?lanDefaultHelp:off):null;
      const lanHint=lanRow?.querySelector('.hint');
      const options=div('set-list',
        c.start.workspace_limits && switchRow(t("Bijlagen", "Attachments"),files,files.disabled?off:t("Foto’s, video’s, GIF’s en bestanden delen in de chat. Eerdere bestanden blijven bewaard.", "Share photos, videos, GIFs and files in chat. Existing files are kept.")),
        shielded?(c.start.workspace_limits?[switchRow(t("Internet", "Internet"),net,net.disabled?off:t("Geeft de werkruimte internet. Zonder internet werken sommige AI-diensten niet.", "Connect the workspace to the internet. Some AI services need this to work.")),lanRow]:null):
          c.start.per_agent?switchRow(t('Ook met volledige rechten','Also with full rights'),full):null);
      const refresh=()=>{
        options.hidden=!access.checked;
        options.style.display=options.hidden?'none':'';
        lan.disabled=!net.checked||!a.network;
        if(lan.disabled)lan.checked=false;
        if(lanHint)lanHint.textContent=!a.network?off:!net.checked?lanNetOffHelp:lanDefaultHelp;
        if(!access.checked){lan.checked=false;full.checked=false;}
      };
      access.onchange=net.onchange=refresh;refresh();
      return {id:a.id,access,full,node:el('fieldset',{},switchRow(a.name,access),options),
        limits:()=>({no_files:files.disabled?!!saved.no_files:!files.checked,
          offline:!shielded||net.disabled?!!saved.offline:!net.checked,
          lan:shielded&&lan.checked&&!lan.disabled})};
    });
    const f=fields(m,[['name',t('Naam','Name'),'text',null,{required:true,maxLength:80}],
      ['role',t('Rol','Role'),roles],['active',t('Actief','Active'),'bool'],
      section(t('Toegang tot agents','Agent access'),grants.length?grants.map(g=>g.node):[note(t('Geen agents beschikbaar voor leden. Controleer Agentrechten.','No agents available for members. Check Agent permissions.'))])]);
    const submit=()=>{
      const chosen=grants.filter(g=>g.access.checked);
      const values={...f.values(),id:m.id,allowed_agents:chosen.map(g=>g.id),
        ...(c.start.workspace_limits?{limits:Object.fromEntries(chosen.map(g=>[g.id,g.limits()]))}:{}),
        full_agents:chosen.filter(g=>g.full.checked&&c.start.per_agent&&allowed.some(a=>a.id===g.id&&a.full)).map(g=>g.id)};
      const summary=[values.name,values.active?roleName(values.role):t('Toegang intrekken','Revoke access'),
        ...allowed.filter(a=>values.allowed_agents.includes(a.id)).map(a=>a.name)].join(' · ');
      confirmChange(t('Toegang wijzigen','Change access'),values.active&&values.role==='member'&&values.allowed_agents.length?summary+'. '+warning(values):summary,()=>redraw({save_member:values}));
    };
    return group(title,form(saveLabel,submit,f.rows),button(remove,()=>confirmChange(t('Lid verwijderen','Delete member'),
      m.name+t(' verliest het account, de sessies en alle eigen chats.',' will lose the account, sessions and all personal chats.'),()=>redraw({delete_member:{id:m.id,confirm:true}})),'danger'));
  };
  return [actions(c.navlink('invites',t('Uitnodiging maken','Create invitation')),button(t('Vernieuwen','Refresh'),()=>c.write('settings',true))),
    note(c.start.per_agent?apart:caution),
    filtered(t('Leden zoeken','Find members'),list.map(m=>[m.name,m]),card),c.navlink('roles',t('Agentrechten beheren','Agent permissions'))];
}

export function review(c){
  const draw=a=>{
    const status=el('p',{role:'status'});
    return div('set-list',row(a.name,button(t('Controle plannen','Schedule review'),async()=>{
      const {memory_review:r}=await ask({review_memories:{agent:a.id}});
      status.textContent=[r.memories+t(' herinneringen',' memories'),r.turns+t(' beurten',' turns'),r.due?t('Controle bij de volgende beurt','Review on the next turn'):r.note].join(' · ');
    })),status);
  };
  return section(t('Controle per agent','Review by agent'),note(t('De agent krijgt bij de volgende beurt een controleopdracht. De server wist zelf geen herinneringen.','The agent gets a review instruction on the next turn. The server does not delete memories itself.')),
    filtered(t('Agents zoeken','Find agents'),c.start.agents.map(a=>[a.name,a]),draw));
}
export function proactive(c){
  const s=c.s.proactivity;
  const run=button(t('Nu controleren','Check now'),async()=>{
    const {proactive:r}=await ask('run_proactivity');
    if(!c.alive())return;
    if(!r.ran){report(r.reason||t('Niet gestart','Did not start'),true);return}
    c.go('/chat/'+encodeURIComponent(r.chat));
  });
  run.disabled=!s.enabled;
  return section(t('Lokale controle','Local check'),row(t('Laatste controle','Last check'),run,date(s.last_run)||t('Nog niet uitgevoerd','Not run yet')),
    note(t('Start een AI-beurt met lokale context. Je ingestelde AI kan die verwerken en kosten rekenen. De bronlijst wordt niet automatisch bezocht.','Starts an AI turn using local context. Your AI provider can process it and charge for usage. Listed sources are not visited automatically.')));
}
export function provider(x){
  const status=el('p',{role:'status',class:'hint'});
  const check=button(t('Lokaal controleren','Check locally'),async()=>{
    const {provider_check:r}=await ask({check_provider_updates:{id:x.id}});
    status.textContent=[r.version,r.status,r.detail,date(r.checked_at)].filter(Boolean).join(' · ');
  });
  const more=x.kind==='builtin'||x.kind==='acp'?link(t('Instellen','Set up'),'/settings/providers/'+encodeURIComponent(x.id)):null;
  const acctLabel=x.accounts===1?t(' account',' account'):t(' accounts',' accounts');
  return div('set-list',row(x.name,more?actions(more,check):check,[x.kind,x.options?.off?t('Uit','Off'):x.connected?t('Ingesteld','Configured'):t('Niet ingesteld','Not configured'),x.accounts+acctLabel].join(' · ')),
    x.models?.length?group(t('Modellen','Models')+' ('+x.models.length+')',x.models.map(v=>el('code',{},v))):null,status);
}
export function cleanup(c,bytes){
  const s=c.s.storage.settings;
  const f=fields(s,[
    ['cleanup_after_hours',t('Ouder dan (uur)','Older than (hours)'),'number',null,{min:1,max:8760}],
    ['max_total_bytes',t('Opslaggrens (bytes)','Storage threshold (bytes)'),'number',t('0 schakelt de waarschuwing uit. Gebruikte bestanden blijven staan.','0 disables the warning. Referenced files are kept.'),{max:Number.MAX_SAFE_INTEGER}],
    ['auto_cleanup',t('Automatisch opruimen','Automatic cleanup'),'bool',t('Wist alleen oude ongebruikte bestanden. De prullenbak blijft staan.','Deletes only old unreferenced files. Trash is kept.')]
  ]);
  const save=()=>{
    const values=f.values(),commit=()=>c.write({save_storage_settings:{...s,...values}},true);
    if(values.auto_cleanup)return confirmChange(t('Automatisch wissen toestaan','Allow automatic deletion'),
      t('Ongebruikte bestanden definitief wissen na ','Permanently delete unused files after ')+values.cleanup_after_hours+t(' uur.',' hours.'),commit);
    return commit();
  };
  const output=div('set-list');
  const preview=button(t('Voorstel bekijken','Preview cleanup'),async()=>{
    output.replaceChildren();
    const {storage_preview:r}=await ask('preview_storage_cleanup');
    const erase=button(t('Selectie wissen','Delete listed items'),()=>confirmChange(t('Definitief wissen','Delete permanently'),
      r.candidates.length+(r.candidates.length===1?t(' onderdeel · ',' item · '):t(' onderdelen · ',' items · '))+bytes(r.planned_bytes)+t('. Ook vermelde agentmappen in de prullenbak gaan verloren.','. Listed agent folders in trash will also be lost.'),async()=>{
        if(!output.isConnected)return;
        const {storage_cleanup:result}=await ask({apply_storage_cleanup:{preview_id:r.id,confirm:true}});
        output.replaceChildren();
        await c.write('settings',true);
        report(bytes(result.freed_bytes)+t(' vrijgemaakt',' freed')+' · '+result.removed+t(' gewist',' deleted')+' · '+result.skipped+t(' overgeslagen',' skipped'));
      }),'danger');
    output.replaceChildren(row(t('Mogelijk vrij','Potential savings'),bytes(r.planned_bytes),bytes(r.keep_bytes)+t(' blijft',' remaining')),
      note(r.note),...r.candidates.map(x=>row(x.name,bytes(x.bytes),[x.kind==='trash_dir'?t('Prullenbak','Trash'):t('Ongebruikt','Unused'),date(x.at),x.reason].join(' · '))),
      r.candidates.length?erase:note(t('Geen kandidaten','Nothing eligible')));
  });
  return section(t('Gegevens bewaren','Retention'),form(saveLabel,save,f.rows),
    note(t('Het voorstel gebruikt het opgeslagen beleid. Alleen bekijken wist niets.','Preview uses the saved policy. Viewing it deletes nothing.')),preview,output);
}
