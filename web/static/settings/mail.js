// Email: read, search, answer, and hand a message to an agent. The server keeps nothing of the mail.
import {t,el,ask,div,note,section,actions,row,date,input,text,select,button,form,confirmChange,report,names,go,remove} from './ui.js';

const hosts={
  icloud:['iCloud','imap.mail.me.com',993,'smtp.mail.me.com',587,t('Maak bij Apple een appspecifiek wachtwoord. Je gewone wachtwoord werkt niet.','Make an app-specific password at Apple. Your normal password does not work.')],
  gmail:['Gmail','imap.gmail.com',993,'smtp.gmail.com',465,t('Maak bij Google een app-wachtwoord. Daarvoor moet verificatie in twee stappen aan staan.','Make an app password at Google. Two-step verification has to be on for that.')],
  fastmail:['Fastmail','imap.fastmail.com',993,'smtp.fastmail.com',465,t('Maak bij Fastmail een app-wachtwoord.','Make an app password at Fastmail.')],
  other:[t('Andere','Other'),'',993,'',587,t('De gegevens staan bij de hulp van je mailaanbieder. Outlook en Microsoft 365 laten geen wachtwoord meer toe en werken hier niet.','The details are in the help of your mail provider. Outlook and Microsoft 365 no longer accept a password and do not work here.')]
};
let chosen='',query='';

function account(c,a,done){
  const kind=select(t('Aanbieder','Provider'),a.id?'other':'icloud',Object.entries(hosts).map(([k,v])=>[k,v[0]]));
  const address=input(t('E-mailadres','Email address'),a.address,{type:'email',required:true,autocomplete:'email'});
  const name=input(t('Jouw naam','Your name'),a.name,{maxLength:80,placeholder:t('Zoals ontvangers die zien','As others see it')});
  const password=input(t('App-wachtwoord','App password'),'',{type:'password',required:!a.id,autocomplete:'new-password',placeholder:a.id?t('Ongewijzigd','Unchanged'):''});
  const port=()=>({type:'number',min:1,max:65535,required:true});
  const user=input(t('Gebruikersnaam','User name'),a.user,{placeholder:t('Zelfde als het e-mailadres','Same as the email address')});
  const ih=input('IMAP',a.imap_host,{required:true}),ip=input(t('IMAP-poort','IMAP port'),a.imap_port,port()),sh=input('SMTP',a.smtp_host,{required:true}),sp=input(t('SMTP-poort','SMTP port'),a.smtp_port,port());
  const help=note('');
  const more=el('details',{class:'set-group'},el('summary',{},t('Servers','Servers')),row(t('Gebruikersnaam','User name'),user),row('IMAP',ih),row(t('IMAP-poort','IMAP port'),ip),row('SMTP',sh),row(t('SMTP-poort','SMTP port'),sp));
  const fill=()=>{const h=hosts[kind.value];help.textContent=h[5];if(kind.value!=='other'){[ih.value,ip.value,sh.value,sp.value]=[h[1],h[2],h[3],h[4]]}more.open=kind.value==='other'};
  kind.onchange=fill;fill();
  return form(t('Controleren en opslaan','Check and save'),async()=>{
    const {mail_accounts:list}=await ask({save_mail_account:{account:{...a,name:name.value.trim(),address:address.value.trim(),user:user.value.trim()||address.value.trim(),imap_host:ih.value.trim(),imap_port:+ip.value,smtp_host:sh.value.trim(),smtp_port:+sp.value},password:password.value}});
    password.value='';chosen=a.id||list.at(-1).id;report(t('Postvak gekoppeld.','Mailbox connected.'));await done();
  },row(t('Aanbieder','Provider'),kind),help,row(t('E-mailadres','Email address'),address),row(t('Jouw naam','Your name'),name),row(t('App-wachtwoord','App password'),password,t('Versleuteld bewaard in de Kluis.','Kept encrypted in the Vault.')),more);
}

function compose(c,a,d,done){
  const to=input(t('Aan','To'),d.to,{required:true}),cc=input('Cc',d.cc||''),subject=input(t('Onderwerp','Subject'),d.subject),body=text(t('Bericht','Message'),d.text,{rows:10,required:true});
  return section(d.answers?t('Antwoorden','Reply'):t('Nieuw bericht','New message'),form(t('Versturen','Send'),()=>confirmChange(t('Versturen','Send'),t('Naar ','To ')+[to.value,cc.value].filter(Boolean).join(', ')+t('. Dit kun je niet terughalen.','. You cannot take this back.'),async()=>{
    await ask({send_mail:{account:a.id,to:to.value.trim(),cc:cc.value.trim(),subject:subject.value.trim(),text:body.value,answers:d.answers||null}});
    report(t('Verstuurd.','Sent.'));await done();
  }),row(t('Van','From'),a.address),row(t('Aan','To'),to),row('Cc',cc),row(t('Onderwerp','Subject'),subject),body),actions(button(t('Terug','Back'),done)));
}

export async function email(c){
  const {mail_accounts:list}=await ask('mail_accounts');
  if(!list.length)return [note(t('Koppel een postvak om mail te lezen, te beantwoorden en aan een agent te geven. Agents lezen nooit vanzelf mee.','Connect a mailbox to read and answer mail and hand it to an agent. Agents never read along by themselves.')),
    section(t('Postvak koppelen','Connect mailbox'),account(c,{id:'',name:'',address:'',user:'',imap_host:'',imap_port:993,smtp_host:'',smtp_port:587},()=>c.render()))];
  const a=list.find(x=>x.id===chosen)||list[0];chosen=a.id;
  const view=div('set-list');
  const q=input(t('Mail zoeken','Search mail'),query,{type:'search',placeholder:t('Mail zoeken','Search mail')});
  const inbox=async()=>{
    view.replaceChildren(note(t('Postvak laden...','Loading mailbox...')));
    const body=div('mail-list'),count=note('');
    let before=null;
    const more=button(t('Oudere berichten','Older messages'),()=>load());
    const load=async()=>{
      const {mail:m}=await ask({mail:{account:a.id,query,before}});
      count.textContent=m.unread+t(' ongelezen · ',' unread · ')+m.total+t(' berichten',' messages');
      body.append(...m.heads.map(h=>{
        const line=button('',()=>read(h));line.className='mail-line'+(h.seen?'':' fresh');
        line.append(el('b',{},h.from),el('time',{},date(h.at)),el('span',{},(h.answered?'↩ ':'')+(h.subject||t('Geen onderwerp','No subject'))));
        return line;
      }));
      before=m.heads.at(-1)?.uid??before;more.hidden=!m.more;
      if(!body.childElementCount)body.append(note(query?t('Niets gevonden.','Nothing found.'):t('Het postvak is leeg.','The mailbox is empty.')));
    };
    await load();
    view.replaceChildren(count,body,more);
  };
  const again=()=>inbox().catch(fault);
  const fault=e=>{view.replaceChildren(note(typeof e==='string'?e:t('Het postvak reageert niet.','The mailbox does not answer.')),actions(button(t('Opnieuw proberen','Try again'),again)))};
  const read=async h=>{
    const {mail_message:m}=await ask({mail_message:{account:a.id,uid:h.uid}});
    if(!h.seen){h.seen=true;ask({mark_mail:{account:a.id,uid:h.uid,action:'read'}}).catch(()=>{})}
    const mark=(action,msg)=>async()=>{await ask({mark_mail:{account:a.id,uid:m.uid,action}});report(msg);await inbox()};
    const agent=c.start.agents.length?select(t('Agent','Agent'),c.start.agents[0].id,names(c.start.agents)):null;
    const task=input(t('Wat moet de agent doen?','What should the agent do?'),t('Vat dit samen en stel een antwoord voor.','Summarise this and propose an answer.'),{required:true});
    const attribution=t('Op {0} schreef {1}:','On {0} {1} wrote:').replace(/\{([01])\}/g,(_,n)=>n==='0'?date(m.at):m.from);
    const quoted='\n\n'+attribution+'\n'+m.text.split('\n').map(l=>'> '+l).join('\n');
    view.replaceChildren(actions(button(t('Terug','Back'),inbox)),el('article',{class:'mail-open'},el('h2',{},m.subject||t('Geen onderwerp','No subject')),note([t('Van ','From ')+m.from,t('Aan ','To ')+m.to,m.cc?'Cc '+m.cc:'',date(m.at)].filter(Boolean).join(' · ')),
      el('div',{class:'mail-text'},m.text||t('Dit bericht heeft geen leesbare tekst.','This message has no readable text.')),m.cut?note(t('Het bericht is ingekort.','The message was shortened.')):null,
      m.files.length?note(t('Bijlagen (alleen de namen): ','Attachments (names only): ')+m.files.map(f=>f.name).join(', ')):null),
      actions(button(t('Antwoorden','Reply'),()=>view.replaceChildren(compose(c,a,{to:m.reply_to||m.from,subject:/^re:/i.test(m.subject)?m.subject:'Re: '+m.subject,text:quoted,answers:m.uid},inbox)),'main'),
        button(t('Ongelezen maken','Mark unread'),mark('unread',t('Weer ongelezen.','Unread again.'))),button(t('Naar prullenbak','Move to trash'),()=>confirmChange(t('Naar prullenbak','Move to trash'),m.subject||m.from,mark('trash',t('Verplaatst.','Moved.'))),'danger')),
      agent?section(t('Aan een agent geven','Give to an agent'),form(t('Geven','Give'),async()=>{const {chat}=await ask({mail_to_agent:{account:a.id,uid:m.uid,agent:agent.value,task:task.value}});go('/chat/'+encodeURIComponent(chat.id))},
        row(t('Agent','Agent'),agent),el('label',{class:'field'},t('Opdracht','Task'),task),note(t('De agent krijgt de tekst van dit bericht. Hij kan zelf niets versturen vanuit je postvak.','The agent gets the text of this message. It cannot send anything from your mailbox.')))):null);
  };
  const box=list.length>1?select(t('Postvak','Mailbox'),a.id,list.map(x=>[x.id,x.address]),v=>{chosen=v;query='';return c.render()}):el('b',{},a.address);
  const find=form(t('Zoeken','Search'),async()=>{query=q.value.trim();await inbox()},q);find.classList.add('mail-find');
  inbox().catch(fault);
  return [div('mail-bar',box,actions(button(t('Nieuw bericht','New message'),()=>view.replaceChildren(compose(c,a,{to:'',subject:'',text:''},inbox)),'main'),button(t('Vernieuwen','Refresh'),inbox))),find,view,
    el('details',{class:'set-group'},el('summary',{},t('Postvakken beheren','Manage mailboxes')),
      el('details',{class:'set-group'},el('summary',{},t('Postvak toevoegen','Add mailbox')),account(c,{id:'',name:'',address:'',user:'',imap_host:'',imap_port:993,smtp_host:'',smtp_port:587},()=>c.render())),
      list.map(x=>el('details',{class:'set-group'},el('summary',{},x.address),account(c,x,()=>c.render()),actions(button(remove,()=>confirmChange(t('Postvak ontkoppelen','Disconnect mailbox'),x.address+t('. Je mail zelf blijft bij je aanbieder staan.','. Your mail itself stays at your provider.'),async()=>{await ask({delete_mail_account:{id:x.id,confirm:true}});chosen='';await c.render()}),'danger')))))];
}
