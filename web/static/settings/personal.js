import {t,el,ask,div,note,section,actions,row,link,date,input,button,form,group,editor,fields,selector,names,byId,read,save,saveLabel,off,auto,edit,remove,media,fileUrl,configOnly,confirmChange,empty,report} from './ui.js';
import {proactive,invitations} from './actions.js';
import {guide} from './guide.js';
import {bindings,capture,sound,apply} from './effects.js';
const number=x=>x.toLocaleString(document.documentElement.lang);
const yes=(k,n,e,h)=>[k,t(n,e),'bool',h];
const system=t('Systeem','System');
const sizes=[['small',t('Klein','Small')],['normal',t('Normaal','Normal')],['large',t('Groot','Large')]];
const spacing=[['tight',t('Krap','Tight')],sizes[1],['wide',t('Ruim','Wide')]];
const sounds=[['none',off],['classic',t('Klassiek','Classic')],['soft',t('Zacht','Soft')]];
const days=n=>number(n)+(Number(n)===1?t(' dag',' day'):t(' dagen',' days'));
const chatName=(c,x)=>x.title||x.members.map(id=>byId(c.start.agents,id)).join(', ')||x.kind;

function profile(c){
  const {profile:p,stats:s,server}=c.s;
  const pic=media(t('Profielfoto','Profile picture'),p.avatar_file);
  const copy=button(t('Profiel kopiëren','Copy profile'),async()=>{
    await navigator.clipboard.writeText([p.display_name,p.bio].filter(Boolean).join('\n'));
    report(t('Naam en bio gekopieerd.','Name and bio copied.'));
  });
  const share=p.share_enabled&&navigator.share?button(t('Profiel delen','Share profile'),async()=>{
    try{await navigator.share({text:[p.display_name,p.bio].filter(Boolean).join('\n')})}
    catch(e){if(e.name!=='AbortError')throw e}
  }):null;
  const peak=Math.max(1,...s.heatmap.map(x=>x.count));
  const heat=div('set-heat',s.heatmap.map(({day,count})=>{
    const title=day+' · '+number(count);
    const cell=el('span',{title,'aria-label':title,role:'img'});
    if(count)cell.style.background='color-mix(in srgb,var(--accent) '+(25+75*Math.sqrt(count/peak))+'%, var(--line))';
    return cell;
  }));
  const breakdown=(title,list)=>section(title,list.length?list.map(x=>row(x.name,number(x.value??x.tokens)+' tokens')):empty());
  return [
    row(p.display_name||p.name,actions(p.avatar_file?el('img',{src:fileUrl(p.avatar_file),alt:'',class:'set-portrait'}):null,p.share_enabled?copy:null,share),p.bio),
    group(t('Profiel bewerken','Edit profile'),editor(t('Persoonlijke gegevens','Personal details'),p,[
      ['display_name',t('Weergavenaam','Display name'),'text',null,{required:true,maxLength:80}],
      ['bio',t('Bio','Bio'),'area',null,{maxLength:1000}],pic,
      yes('share_enabled','Naam en bio delen','Share name and bio',t('Kopieer naam en bio of deel via je apparaat als dit kan. Geen openbare pagina.','Copy your name and bio or share using supported devices. No public page.'))
    ],async v=>c.write({save_profile:{...v,avatar_file:await pic.valueAsync()}},true))),
    section(t('Afgelopen jaar','Past year'),s.tokens_estimated?note(t('Tokenaantallen zijn schattingen op basis van berichten.','Token counts are estimates based on messages.')):null,
      row(t('Tokens','Tokens'),number(s.tokens_year)),row(t('Drukste dag','Busiest day'),s.messages_year&&s.busiest_day?number(s.busiest_day_tokens)+' tokens':t('Geen activiteit','No activity'),s.messages_year?s.busiest_day:''),
      row(t('Berichten','Messages'),number(s.messages_year)),row(t('Huidige reeks','Current streak'),days(s.current_streak)),
      row(t('Langste reeks','Longest streak'),days(s.longest_streak),[s.longest_from,s.longest_to].filter(Boolean).join(' / '))),
    section(t('Activiteit op ','Activity on ')+server.server_name,note(number(s.active_days_year)+(Number(s.active_days_year)===1?t(' actieve dag',' active day'):t(' actieve dagen',' active days'))),heat,
      group(t('Berichten per actieve dag','Messages per active day'),s.heatmap.filter(x=>x.count).map(x=>row(x.day,number(x.count))))),
    breakdown(t('Aanbieders','Providers'),s.providers),breakdown(t('Modellen','Models'),s.models),
    breakdown(t('Actieve teamgenoten','Active teammates'),s.teammates)
  ];
}
function manualOrder(c){
  let order=[];try{order=JSON.parse(read('chat.order','[]'))}catch{}
  const lists=[];
  for(const kind of ['direct','room','thread']){
    const rank=id=>order.includes(id)?order.indexOf(id):Infinity;
    const items=c.start.chats.filter(x=>x.kind===kind&&!x.archived).sort((a,b)=>rank(a.id)-rank(b.id)||b.at-a.at);
    if(!items.length)continue;
    const list=div('set-list');lists.push({items,list});
    const paint=()=>list.replaceChildren(...items.map((chat,i)=>{
      const move=delta=>{
        const j=i+delta;
        [items[i],items[j]]=[items[j],items[i]];
        save('chat.order',JSON.stringify(lists.flatMap(l=>l.items.map(x=>x.id))));
        dispatchEvent(new Event('smidvi-order'));paint();
        list.children[j].querySelector('button:enabled')?.focus();
      };
      const a=button(t('Omhoog','Up'),()=>move(-1)),b=button(t('Omlaag','Down'),()=>move(1));
      a.disabled=i===0;b.disabled=i===items.length-1;
      return row(chatName(c,chat),actions(a,b));
    }));
    paint();
  }
  return group(t('Handmatige volgorde per groep in deze browser','Manual order per group in this browser'),lists.length?lists.map(x=>x.list):empty());
}
async function preferences(c){
  const p={...c.s.preferences};
  if(!read('settings.theme')&&p.theme==='system')p.theme=read('theme','system')||'system';
  p.language=read('language')||p.language||'en';
  const savePrefs=async v=>{
    if('theme' in v)try{save('settings.theme','1')}catch{}
    await c.write({save_preferences:{...c.s.preferences,...v}});
    if('language' in v){
      try{save('language',v.language)}
      catch{throw t('Je voorkeur is opgeslagen op de server. Sta opslag in deze browser toe om de taal hier te onthouden.','Your preference was saved on the server. Allow storage in this browser to remember the language here.')}
      apply(c.s);
      if(v.language!==p.language || (v.language!=='system'&&document.documentElement.lang!==v.language))location.reload();
    }
  };
  const n=p.notifications;
  const saveNotify=v=>c.write({save_notification_prefs:{...c.s.preferences.notifications,...v}});
  const mediaField=media(t('Vensterachtergrond','Window background'),p.wallpaper_file,true);
  const accounts=(await ask('accounts')).accounts.filter(a=>a.service==='codex');
  const muted=selector(t('Dempen op dit apparaat','Mute on this device'),[
    ['server',c.s.server.server_name],...c.start.agents.map(a=>['agent:'+a.id,a.name]),
    ...c.start.chats.map(x=>['chat:'+x.id,chatName(c,x)])],n.exceptions.filter(x=>x.mute).map(x=>x.target));
  const push=input(t('Praattoets','Push to talk'),p.push_to_talk.join('+'),{placeholder:'Ctrl+Alt+V',readOnly:true,onkeydown:capture});
  push.addEventListener('keydown',e=>{if(['Backspace','Delete'].includes(e.key))push.value=''});
  const audio=editor(t('Geluid in deze browser','Sound in this browser'),n,[
    ['task_sound',t('Taak voltooid','Task completed'),sounds],['action_sound',t('Actiegeluiden','Action sounds'),sounds]
  ],saveNotify);
  audio.querySelectorAll('select').forEach(x=>x.onchange=()=>sound(x.value));
  return [
    editor(t('Taal','Language'),p,[
      ['language',t('Taal','Language'),[['system',system],['nl','Nederlands'],['en','English'],['de','Deutsch'],['fr','Français'],['es','Español']],t('Taal van de hele interface. Geldt voor deze browser en wordt bewaard op je account.','Language of the interface. Applies in this browser and is saved to your account.')],
    ],savePrefs),
    editor(t('Gedrag op dit apparaat','On this device'),p,[
      ['send_key',t('Verzenden met','Send with'),[['enter','Enter'],['ctrl_enter','Ctrl / ⌘ + Enter']],t('Bepaalt welke toets je bericht verstuurt. Shift + Enter begint altijd een nieuwe regel.','Controls which key sends your message. Shift + Enter always starts a new line.')],
      ['chat_sort',t('Chats sorteren','Sort chats'),[['unread_first',t('Ongelezen eerst','Unread first')],['recent',t('Recente activiteit','Recent activity')],['manual',t('Handmatig','Manual')]],t('Volgorde van agents, kanalen en threads in de zijbalk links.','Order of agents, channels and threads in the left sidebar.')],
      yes('show_steps','Stappen uitgeklapt tonen','Expand agent steps',t('Laat de tussenstappen en gebruikte tools van een agent direct open staan in het gesprek.','Keep an agent’s intermediate steps and tool output expanded in the chat.')),
      yes('show_acp_notices','Informatieve ACP-notities tonen','Show informational ACP notices',t('Toont technische statusmeldingen van het gekoppelde AI-programma tijdens een taak.','Shows technical status notices from the connected AI program during a task.')),
      yes('compact_messages','Compacte berichtacties','Compact message actions',t('Zet kopieer- en berichtknoppen compacter naast het bericht voor meer leesruimte.','Places message buttons more compactly to leave more room for text.')),
      yes('share_referrer','Smidvi als bron vermelden','Identify Smidvi as source',t('Voegt utm_source=smidvi toe aan externe chatlinks.','Adds utm_source=smidvi to external chat links.')),
      ['theme',t('Thema','Theme'),[['system',system],['dark',t('Donker','Dark')],['light',t('Licht','Light')]],t('Kies licht, donker of volg de instelling van je besturingssysteem.','Choose light, dark or follow your operating system setting.')]
    ],savePrefs),section(t('Menu','Menu'),row(t('Knoppen naast je gesprekken: volgorde en wat je ziet. Geldt op al je apparaten.','Buttons beside your conversations: order and what you see. Applies to all your devices.'),button(t('Menu aanpassen','Arrange the menu'),()=>dispatchEvent(new Event('smidvi-menu'))))),manualOrder(c),
    editor(t('Tekst en kleur','Text and colour'),p,[
      ['bubble_style',t('Jouw ballonnen','Your bubbles'),[['full',t('Vol','Full')],['tint',t('Tint','Tint')],['off',off]],t('Hoe je eigen berichten in de chat worden omlijnd of ingekleurd.','How your own messages are shaded or outlined in the chat.')],
      ['chat_background',t('Chatachtergrond','Chat background'),[['default',t('Standaard','Default')],['sea',t('Zee','Sea')],['amber',t('Koper','Copper')]],t('Subtiele achtergrondtint achter het gesprek.','Subtle background tint behind the conversation.')],
      ['text_weight',t('Tekstdikte','Font weight'),[['small',t('Licht','Light')],sizes[1],['large',t('Stevig','Medium')]]],
      ['letter_spacing',t('Letterafstand','Letter spacing'),spacing],['chat_text_size',t('Tekstgrootte','Text size'),sizes],
      ['chat_line_height',t('Regelafstand','Line spacing'),spacing],
      ['chat_width',t('Chatbreedte','Chat width'),[['standard',t('Standaard','Standard')],['narrow',t('Smal','Narrow')],['wide',t('Breed','Wide')]],t('Maximale breedte van de berichtenkolom op brede schermen.','Maximum width of the message column on wide screens.')]
    ],savePrefs),
    editor(t('Achtergrond en beweging','Background and motion'),p,[mediaField,
      yes('glass','Achtergrondvervaging','Background blur',t('Maakt vensters en pop-ups licht transparant boven de achtergrond.','Gives dialogs and pop-ups a subtle blurred backdrop.')),
      yes('moving_faces','Bewegende agentgezichten','Animated agent faces',t('Laat agentgezichten knipperen en meebewegen tijdens het werk.','Lets agent faces blink and move while working.')),
      yes('pixel_animations','Pictogramanimaties','Icon animations',t('Kleine beweegreacties op knoppen en pictogrammen.','Small motion cues on buttons and icons.')),
      yes('start_animation','Startanimatie','Startup animation',t('Toont de korte openingsanimatie bij het starten van Smidvi.','Shows the short opening animation when starting Smidvi.'))
    ],async v=>c.write({save_preferences:{...c.s.preferences,...v,wallpaper_file:await mediaField.valueAsync()}},true)),
    editor(t('Live spraak','Live voice'),p,[
      note(t('Open de microfoon in je chat om te dicteren of het laatste antwoord te horen. De praattoets opent dicteren. In een spraakgesprek kun je de toets ingedrukt houden en loslaten om te verzenden. Start in een directe chat een spraakgesprek met TinyASR en een lokale stem. Codex en Gemini blijven voorkeuren zonder live verbinding.','Use the chat microphone to dictate or hear the latest reply. The shortcut opens dictation. In a voice conversation, hold it to talk and release to send. Start a conversation in a direct chat with TinyASR and a local voice. Codex and Gemini remain preferences without a live connection.')),
      row(t('Praattoets','Push to talk'),push),yes('live_codex','Codex live spraak','Codex live voice'),
      ['live_codex_model',t('Model','Model'),'text',null,{placeholder:auto}],['live_codex_account',t('Account','Account'),[['',auto],...names(accounts)]],
      yes('live_gemini','Gemini live spraak','Gemini live voice')
    ],v=>{
      if(push.value&&bindings.some(([action,,def])=>(c.s.shortcuts.find(x=>x.action===action)?.keys??def)===push.value))
        throw t('Deze sneltoets is al in gebruik.','That shortcut is already in use.');
      return savePrefs({...v,push_to_talk:push.value.split('+').filter(Boolean)});
    }),
    editor(t('Meldingen op dit apparaat','Notifications on this device'),n,[
      note(t('Kies voor welke gebeurtenissen dit apparaat een melding geeft. Pushmeldingen zelf schakel je in bij Apparaten en beveiliging.','Choose which events trigger a notification on this device. Enable push delivery itself under Devices and security.')),
      c.navlink('device',t('Pushmeldingen instellen of testen','Set up or test push notifications')),
      yes('proactivity','Proactieve controles','Proactive checks',t('Melding wanneer een proactieve controle iets belangrijks vindt.','Notify when a proactive check finds something noteworthy.')),
      yes('questions','Vragen','Questions',t('Wanneer een agent op jouw antwoord wacht.','When an agent is waiting for your answer.')),
      yes('approvals','Goedkeuringen','Approvals',t('Wanneer een agent toestemming vraagt voor een opdracht of actie.','When an agent asks permission for a command or action.')),
      yes('signin_requests','Aanmeldverzoeken','Sign-in requests',t('Wanneer een koppeling of dienst opnieuw moet inloggen.','When a connection or service needs you to sign in again.')),
      yes('browser_handoffs','Browseroverdrachten','Browser handoffs',t('Wanneer een agent jouw hulp in de browser nodig heeft, bijvoorbeeld bij een controle.','When an agent needs you to take over in the browser, such as for a security check.')),
      yes('answers','Antwoorden op taken','Task replies',t('Wanneer een agent klaar is met een opdracht of antwoord.','When an agent finishes a task or sends a reply.')),
      yes('failures','Fouten','Failures',t('Wanneer een taak, koppeling of routine mislukt.','When a task, connection or routine fails.')),
      yes('routine_results','Routineresultaten','Routine results',t('Wanneer een geplande routine klaar is en verslag doet.','When a scheduled routine finishes and reports back.')),
      yes('thread_replies','Threadantwoorden','Thread replies',t('Wanneer er een nieuw antwoord in een losse thread binnenkomt.','When a new reply arrives in a separate thread.')),
      yes('only_my_agents','Alleen mijn agents','Only my agents',t('Op deze server horen alle agents bij de eigenaar.','All agents on this server belong to its owner.')),
      yes('share_usage_metadata','Gebruiksmetadata delen','Share usage metadata',t('Voorkeur bewaren. Er wordt geen analyse verstuurd.','Preference only. No analytics are sent.'))
    ],saveNotify),
    editor(t('Uitzonderingen','Exceptions'),n,[muted],()=>saveNotify({exceptions:muted.values().map(target=>({target,mute:true}))})),
    editor(t('Aanwezigheid op dit apparaat','Presence on this device'),n,[
      yes('away_only','Alleen bij afwezigheid','Only when away',t('Onderdrukt push op dit apparaat bij een zichtbare chat en tijdens de wachttijd erna.','Suppresses push on this device while a chat is visible and during the delay afterwards.')),
      ['away_after_seconds',t('Weg na (seconden)','Away after (seconds)'),'number',null,{min:0,max:3600}]
    ],saveNotify),audio
  ];
}
function keyboard(c){
  const fields=bindings.map(([action,title,def])=>{
    const box=input(title,c.s.shortcuts.find(x=>x.action===action)?.keys??def,{readOnly:true,onkeydown:capture});
    return {action,box,def,node:row(title,box)};
  });
  return section(t('Sneltoetsen','Shortcuts'),note(t('Selecteer een veld en druk een combinatie met Ctrl, ⌘ of Alt in.','Focus a field and press a combination with Ctrl, ⌘ or Alt.')),
    form(saveLabel,async()=>{
      const shortcuts=fields.map(f=>({action:f.action,keys:f.box.value}));
      if(new Set([...shortcuts.map(x=>x.keys),c.s.preferences.push_to_talk.join('+')]).size!==fields.length+1)throw t('Kies voor elke actie een andere toets.','Use a different shortcut for each action.');
      await c.write({save_shortcuts:{shortcuts}});
    },fields.map(x=>x.node),button(t('Standaardtoetsen herstellen','Restore defaults'),()=>fields.forEach(x=>x.box.value=x.def))),
    c.navlink('preferences',t('Verzendtoets en praattoets','Send key and push to talk')));
}
export function personal(c){
  const s=c.s;
  switch(c.key){
    case 'start':return guide(c);
    case 'profile':return profile(c);
    case 'preferences':return preferences(c);
    case 'keyboard':return keyboard(c);
    case 'proactivity':return [proactive(c),editor(t('Controle instellen','Configure checks'),s.proactivity,[
      note(t('Proactiviteit laat een agent periodiek of handmatig nagaan of er openstaande zaken, deadlines of vervolgstappen liggen.','Proactivity lets an agent check periodically or on demand for open items, deadlines or next steps.')),
      yes('enabled','Proactiviteit inschakelen','Enable proactive suggestions',t('Zet automatische en handmatige controles aan of uit.','Turns automatic and manual proactive checks on or off.')),
      ['primary_agent',t('Hoofdagent','Primary agent'),[['',auto],...names(c.start.agents)],t('Welke agent deze controles uitvoert. Automatisch kiest de eerste beschikbare agent.','Which agent runs these checks. Automatic picks the first available agent.')],
      yes('deadlines','Deadlines','Deadlines',t('Let op naderende datums en afspraken uit je gesprekken.','Watches for upcoming dates and commitments from your chats.')),
      yes('answers','Antwoorden','Answers',t('Signaleert vragen waarop nog een reactie ontbreekt.','Flags questions that still need a reply.')),
      yes('next_steps','Volgende stappen','Next steps',t('Stelt concrete vervolgacties voor op lopend werk.','Suggests concrete follow-ups for ongoing work.')),
      yes('ideas','Ideeën','Ideas',t('Mag ook verbeterideeën of suggesties aandragen.','May also suggest improvements or ideas.')),
      ['interval_minutes',t('Interval (minuten)','Interval (minutes)'),'number',t('Hoe vaak de controle draait. 0 betekent alleen wanneer jij op Nu controleren klikt.','How often the check runs. 0 means only when you click Check now.'),{min:0,max:10080}],
      yes('ongoing','Lopende zaken','Ongoing matters',t('Neemt openstaande projecten en afspraken mee in het overzicht.','Includes ongoing projects and open threads in the review.')),
      yes('notifications','Meldingen','Notifications',t('Stuurt een melding als de controle iets meldenswaardigs vindt.','Sends a notification when the check finds something noteworthy.')),
      ['sources',t('Bronnen','Sources'),'lines',t('Optionele contextregels of bronnamen om rekening mee te houden, één per regel.','Optional context notes or source names to keep in mind, one per line.')],
      ['servers',t('Servers','Servers'),'lines',t('Servernamen die de agent in zijn controle mag meenemen, één per regel.','Server names the agent may include in its check, one per line.')],
      link(t('Routines beheren','Manage routines'),'/routines')
    ],v=>c.write({save_proactivity:{...s.proactivity,...v}},true))];
    case 'billing':return [
      section(t('Lokaal verbruik','Local usage'),note(t('Geen betaalverbinding of facturen.','No payment connection or invoices.')),
        row(t('Berichten','Messages'),number(s.stats.messages_total)),row(t('Tokens (schatting)','Tokens (estimate)'),number(s.stats.tokens_total))),
      editor(t('Lokale credits','Local credits'),s.billing.settings,[yes('credits_enabled','Credits gebruiken','Use credits'),
        ['balance',t('Tegoed','Credit balance'),'number'],['ask_above',t('Eerst vragen boven','Ask first above'),'number']
      ],v=>c.write({save_billing:{...s.billing.settings,...v}}))
    ];
    case 'invites':return invitations(c);
  }
}
