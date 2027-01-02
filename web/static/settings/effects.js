import {ask,t,el,read,save,fileUrl,chord} from './ui.js';

import {mediaSettings,talkKey} from './media.js';

export const bindings=[
  ['search',t('Zoeken','Search'),'Ctrl+K','/search'],
  ['settings',t('Instellingen','Settings'),'Ctrl+,','/settings'],
  ['home',t('Gesprekken','Conversations'),'Ctrl+Shift+H','/'],
  ['files',t('Bestanden','Files'),'Ctrl+Shift+F','/files'],
  ['stop',t('Antwoord stoppen','Stop response'),'Escape',null]
];
let active={},server={},prefs={},audio,member=false,lastActive=Date.now();
export function capture(e){
  if(e.key==='Tab')return;
  e.preventDefault();e.stopPropagation();
  if(['Control','Alt','Meta','Shift'].includes(e.key))return;
  if(e.ctrlKey||e.metaKey||e.altKey||e.key==='Escape')e.target.value=chord(e);
}
export function sound(kind){
  if(!kind||kind==='none'||!window.AudioContext)return;
  audio??=new AudioContext();
  if(audio.state==='suspended')audio.resume().catch(()=>{});
  const tone=audio.createOscillator(),gain=audio.createGain(),now=audio.currentTime;
  tone.frequency.value=kind==='classic'?640:425;
  gain.gain.setValueAtTime(.055,now);gain.gain.exponentialRampToValueAtTime(.0001,now+.22);
  tone.connect(gain);gain.connect(audio.destination);tone.start();tone.stop(now+.23);
}
export function apply(s){
  const p=s.preferences,root=document.documentElement;
  prefs=p;server=s.server;
  mediaSettings(s);
  active=Object.fromEntries(s.shortcuts.map(x=>[x.action,x.keys]));
  const d=root.dataset;
  d.faces=p.moving_faces;d.glass=p.glass;d.pixels=p.pixel_animations;
  d.bubbles=p.bubble_style;d.compact=p.compact_messages;d.back=p.chat_background;
  d.acp=p.show_acp_notices;
  const set=(name,values,key)=>root.style.setProperty('--talk-'+name,values[key]||'');
  set('width',{wide:'200rem',narrow:'46rem'},p.chat_width);
  set('weight',{small:'350',large:'525'},p.text_weight);
  set('size',{small:'.8125rem',large:'1.0625rem'},p.chat_text_size);
  set('spacing',{tight:'-.02em',wide:'.04em'},p.letter_spacing);
  set('lines',{tight:'1.3',wide:'1.85'},p.chat_line_height);
  const old=document.querySelector('.set-wall');
  if(old?.dataset.file!==p.wallpaper_file){
    old?.remove();
    if(p.wallpaper_file){
      const movie=read('wall.media.'+p.wallpaper_file)==='video';
      const wall=el(movie?'video':'img',{class:'set-wall','aria-hidden':'true','data-file':p.wallpaper_file,
        alt:'',muted:true,loop:true,playsInline:true,autoplay:!matchMedia('(prefers-reduced-motion: reduce)').matches,
        src:movie?fileUrl(p.wallpaper_file).replace('/image.png','/movie.mp4'):fileUrl(p.wallpaper_file)});
      document.body.prepend(wall);
    }
  }
  try{
    save('chat.steps',p.show_steps?'on':'off');
    save('chat.send',p.send_key==='ctrl_enter'?'ctrl':'enter');
    save('chat.sort',p.chat_sort==='unread_first'?'unread':p.chat_sort);
    save('motion.boot',p.start_animation?null:'off');
    if(p.theme!=='system'||read('settings.theme')){save('theme',p.theme==='system'?null:p.theme);d.theme=read('theme')}
    if(!read('language') && ['nl','en','de','fr','es','system'].includes(p.language)){
      save('language',p.language);
      const tag=(p.language==='system'?navigator.language:p.language).toLowerCase().split(/[-_]/)[0];
      const active=['nl','de','fr','es'].includes(tag)?tag:'en';
      if(read('language')===p.language && active!==root.lang) location.reload();
    }
    dispatchEvent(new Event('smidvi-order'));
  }catch{}
}
// The first click reveals the destination. Never load remote pixels in chat.
function outgoing(a){
  const mail=a.dataset.out==='mail';
  const enabled=mail?server.email_enabled:server.external_content;
  const title=mail?t('E-mail opstellen','Compose email'):t('Externe afbeelding','External image');
  const box=el('dialog',{class:'set-confirm media-panel','aria-label':title});
  const close=el('button',{type:'button',onclick:()=>box.close()},t('Sluiten','Close'));
  box.append(el('h2',{},title),close);
  let u;
  try{u=new URL(a.dataset.address)}catch{}
  const valid=mail?u?.protocol==='mailto:'&&/^[a-z0-9._+-]+@[a-z0-9.-]+$/i.test(u.pathname)&&!u.search&&!u.hash:
    u?.protocol==='https:'&&!u.username&&!u.password;
  if(!enabled||!valid){
    close.before(el('p',{},!enabled?t('Uitgeschakeld door de serverinstelling.','Disabled in server settings.'):
      t('Gebruik een HTTPS-adres zonder inloggegevens of een enkel e-mailadres zonder parameters.','Use HTTPS without credentials or one email address without parameters.')));
  }else{
    close.before(el('p',{},mail?t('Opent een leeg concept in je e-mailapp.','Opens a blank draft in your email app.'):
      t('Je browser bezoekt deze site in een nieuw tabblad.','Your browser will visit this site in a new tab.')),
      el('code',{},u.href),el('a',{href:u.href,target:'_blank',class:'button',rel:'noreferrer noopener',referrerPolicy:'no-referrer',onclick:()=>box.close()},title));
  }
  box.onclose=()=>box.remove();document.body.append(box);box.showModal();
}
export function install(go){
  addEventListener('keydown',e=>{
    if(['Enter',' '].includes(e.key)&&e.target.matches?.('.talk a[data-out]')){
      e.preventDefault();if(!e.repeat)e.target.click();
    }
  },true);
  addEventListener('click',e=>{
    const a=e.target.closest?.('.talk a[data-out]');
    if(a){e.preventDefault();outgoing(a)}
  },true);
  addEventListener('smidvi-member',()=>{member=true;active={};prefs={};server={}});
  addEventListener('smidvi-ready',async()=>{
    if((location.pathname.startsWith('/settings')&&location.pathname!=='/settings/device')||location.pathname==='/vault')return;
    try{const r=await ask('settings');if(!document.querySelector('smidvi-settings'))apply(r.settings)}catch{}
  });
  addEventListener('keydown',e=>{
    if(e.defaultPrevented||e.isComposing||e.repeat||document.querySelector('dialog[open]')||!document.querySelector('.app'))return;
    if(talkKey(chord(e))){e.preventDefault();return}
    for(const [key,,def,url] of bindings){
      if(member&&key!=='home'&&key!=='stop')continue;
      if((active[key]??def).toLowerCase()!==chord(e).toLowerCase())continue;
      if(url===null){
        if(document.querySelector('.names,.pop'))return;
        document.querySelector('.composer button[data-stop]')?.click();
      }else go(url);
      e.preventDefault();return;
    }
  });
  addEventListener('click',e=>{
    const a=e.target.closest?.('.talk a[href]');
    if(!a||!prefs.share_referrer||!/^https?:$/.test(a.protocol)||a.origin===location.origin)return;
    const url=new URL(a.href);
    if(url.searchParams.has('utm_source'))return;
    const original=a.href;url.searchParams.set('utm_source','smidvi');a.href=url.href;
    setTimeout(()=>a.href=original,0);
  },true);
  // Viewing reports visibility to the server. Keep local sounds in sync with
  // the same category, mute and away choices without sending keystrokes.
  const touch=()=>{lastActive=Date.now()};
  for(const event of ['pointerdown','keydown','focus','visibilitychange'])addEventListener(event,touch,true);
  const muted=(n,chat,agent)=>n.exceptions.some(x=>x.mute&&['server','chat:'+chat,'agent:'+agent].includes(x.target));
  addEventListener('submit',e=>{
    const f=e.target,n=prefs.notifications;
    if(n&&f.matches('.composer')&&!muted(n,f.dataset.chat,f.dataset.agent))sound(n.action_sound);
  },true);
  addEventListener('smidvi-disconnected',()=>{prefs={};member=false});
  addEventListener('smidvi-alert',e=>{
    // Members receive only generic alerts from their own socket.
    if(member){e.allowDesktop=true;return}
    const n=prefs.notifications;
    if(!n?.[e.category]||muted(n,e.chat,e.agent))return;
    if(n.away_only&&((!document.hidden&&document.querySelector('.chat'))||Date.now()-lastActive<n.away_after_seconds*1000))return;
    e.allowDesktop=true;
    sound(['approvals','questions'].includes(e.category)?n.action_sound:n.task_sound);
  });
}
