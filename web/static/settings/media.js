import {canDictate,localSpeech} from './dictation.js';
import {t,el,div,actions,button,note,ask,privateDisplay} from './ui.js';

import {conversation,share} from './sessions.js';

let settings, panel, speech, capture;
export function mediaSettings(s){
  settings=s;
  if(s.external_desktop.access==='nobody'&&panel?.querySelector('video'))halt();
}
const composer=()=>document.querySelector('.composer');
const localVoices=()=>window.speechSynthesis?.getVoices().filter(v=>v.localService)||[];
function halt(){
  if(speech){speechSynthesis.cancel();speech=null}
  const dispose=capture;capture=null;dispose?.();
  panel?.close();
}
addEventListener('pagehide',halt);
addEventListener('offline',halt);
addEventListener('smidvi-member',()=>{settings=null;halt()});
addEventListener('smidvi-disconnected',halt);
addEventListener('popstate',halt);
document.addEventListener('visibilitychange',()=>{
  if(document.hidden)halt();
});
function modal(owner,title){
  halt();
  const box=el('dialog',{class:'set-confirm media-panel','aria-label':title});
  const status=el('p',{role:'status'}),close=button(t('Sluiten','Close'),halt);
  box.append(el('h2',{},title),status,close);
  const show=(...nodes)=>status.before(...nodes);
  const say=text=>status.textContent=text;
  document.body.append(box);panel=box;
  box.oncancel=()=>{if(panel===box)halt()};
  box.onclose=()=>{
    if(panel===box){panel=null;halt()}
    box.remove();
    if(!panel&&owner.isConnected&&document.activeElement===document.body)owner.focus();
  };
  box.showModal();
  return {box,say,show};
}
function dictate(owner){
  const area=composer()?.querySelector('textarea');
  if(!area)return;
  const {box,show,say}=modal(owner,t('Dicteren','Dictate'));
  if(!canDictate()){
    show(note(!isSecureContext
      ?t('Spraakherkenning heeft HTTPS of localhost nodig.','Speech recognition requires HTTPS or localhost.')
      :t('Je browser ondersteunt geen spraakherkenning. Gebruik de microfoon van je toetsenbord.','Speech recognition is unavailable. Use the microphone on your keyboard.')));
    return;
  }
  const transcript=el('textarea',{rows:4,'aria-label':t('Gesproken tekst','Transcript'),autocomplete:'off'});
  const add=button(t('In concept zetten','Insert into draft'),()=>{
    if(!area.isConnected||session||!transcript.value.trim())return;
    area.setRangeText(transcript.value.trim(),area.selectionStart,area.selectionEnd,'end');
    area.dispatchEvent(new Event('input',{bubbles:true}));
    box.close();queueMicrotask(()=>area.focus());
  },'main');
  const stop=button(t('Stop opname','Stop recording'),()=>session?.stop());
  const engine=localSpeech();
  let session;
  const reset=()=>{
    session=null;start.disabled=false;stop.disabled=true;transcript.readOnly=false;
    add.disabled=!transcript.value.trim();
  };
  const cancel=()=>{
    reset();engine.dispose();
    document.removeEventListener('visibilitychange',visibility);
    if(capture===cancel)capture=null;
  };
  const visibility=()=>{if(document.hidden){cancel();box.close()}};
  document.addEventListener('visibilitychange',visibility);
  capture=cancel;
  const start=el('button',{type:'button',class:'main'},t('Microfoon starten','Start microphone'));
  start.onclick=()=>{
    if(session)return;
    const prefix=transcript.value.trim();
    try{
      start.disabled=true;stop.disabled=false;transcript.readOnly=true;add.disabled=true;
      say(t('Microfoon starten','Start microphone'));
      session=engine.record({
        mode:'dictate',
        started:()=>say(t('Ik luister.','Listening.')),
        processing:()=>{stop.disabled=true;say(t('Verwerken','Processing'))},
        done:text=>{
          if(!box.open)return;
          transcript.value=[prefix,text].filter(Boolean).join(' ');
          reset();
          say(text?t('Controleer de tekst.','Check the transcript.'):t('Geen tekst herkend.','No speech detected.'));
        },
        failed:model=>{
          reset();
          say(model?t('TinyASR kon de opname niet verwerken.','TinyASR could not process the recording.'):
            t('Spraakherkenning mislukt. Controleer je microfoon en toestemming.','Recognition failed. Check your microphone and permissions.'));
        }
      });
    }catch{reset();say(t('Opnemen mislukt.','Recording failed.'))}
  };
  transcript.oninput=()=>add.disabled=!transcript.value.trim();
  reset();
  show(note(t('TinyASR herkent spraak op dit apparaat in de taal van de app. Spreek maximaal één minuut en controleer de tekst.','TinyASR recognises speech on this device in the app language. Speak for up to one minute and check the text.')),actions(start,stop),transcript,add);
}
function listen(owner){
  const article=[...document.querySelectorAll('.theirs[data-agent]')].reverse().find(a=>a.querySelector('.body > .md'));
  const {box,show,say}=modal(owner,t('Laatste antwoord voorlezen','Read latest reply'));
  if(!article){say(t('Geen antwoord in beeld.','No reply available.'));return}
  const text=[...article.querySelectorAll('.body > .md')].map(e=>e.innerText).join('\n').trim();
  const agent=settings?.defaults.voices.find(x=>x.agent===article.dataset.agent);
  const pick=el('select',{'aria-label':t('Stem','Voice')});
  const play=button(t('Voorlezen','Read aloud'),()=>{
    const voice=localVoices().find(v=>v.voiceURI===pick.value);
    if(!voice){say(t('Geen lokale stem gevonden.','No local voice found.'));return}
    if(speech)speechSynthesis.cancel();
    const u=speech=new SpeechSynthesisUtterance(text);
    u.voice=voice;u.lang=voice.lang;
    u.onend=u.onerror=e=>{
      if(speech!==u)return;
      speech=null;say(e.type==='error'?t('Voorlezen mislukt.','Speech failed.'):t('Klaar','Done'));
    };
    speechSynthesis.speak(u);say(t('Aan het voorlezen','Reading aloud'));
  },'main');
  const load=()=>{
    const voices=localVoices();
    pick.replaceChildren(...voices.map(v=>el('option',{value:v.voiceURI},v.name+' · '+v.lang)));
    const best=voices.find(v=>v.name===agent?.answer)||voices.find(v=>v.lang.startsWith(document.documentElement.lang));
    if(best)pick.value=best.voiceURI;
    play.disabled=!voices.length||!text;
    say(voices.length?'':t('Geen lokale stem beschikbaar.','No local voice available.'));
  };
  show(note(t('Alleen lokale stemmen.','Local voices only.')),pick,play);
  load();
  window.speechSynthesis?.addEventListener('voiceschanged',load);
  box.addEventListener('close',()=>{window.speechSynthesis?.removeEventListener('voiceschanged',load);if(speech){speechSynthesis.cancel();speech=null}});
}
// The only thing inserted into a draft is a validated environment variable
// name. An empty grant never becomes access as a side effect of this menu.
async function reference(owner){
  const form=composer(),area=form?.querySelector('textarea');
  if(!area)return;
  const {box,show,say}=modal(owner,t('Kluisverwijzing','Vault reference'));
  say(t('Toegang controleren...','Checking access...'));
  try{
    const {vault_items:items}=await ask('vault_items');
    if(!box.open||!area.isConnected)return;
    const matches=items.filter(x=>x.kind==='api_key'&&x.agents.includes(form.dataset.agent)&&
      /^[A-Za-z_][A-Za-z0-9_]*$/.test(x.env_name));
    say(matches.length?'':t('Geen API-sleutel met variabelenaam toegewezen aan deze agent.','No named API key granted to this agent.'));
    show(note(t('Alleen de variabelenaam komt in je concept. De sleutel blijft buiten de chat. Controleer het concept voor je verstuurt.','Only the variable name is inserted into your draft. The key stays out of chat. Check the draft before sending.')));
    for(const x of matches)show(button(x.name+' · '+x.env_name,()=>{
      if(!area.isConnected||!box.open)return;
      const hint=t('Gebruik de omgevingsvariabele ','Use the environment variable ')+x.env_name+t(' zonder de waarde te tonen.',' without displaying its value.');
      area.setRangeText(hint,area.selectionStart,area.selectionEnd,'end');
      area.dispatchEvent(new Event('input',{bubbles:true}));box.close();area.focus();
    }));
  }catch{say(t('Toegang niet gecontroleerd. Probeer opnieuw.','Could not check access. Try again.'))}
}
function screen(owner){
  const form=composer(),picker=form?.querySelector('input[type=file]');
  if(picker?.disabled){const {say}=modal(owner,t('Scherm delen','Share screen'));say(t('Bijlagen staan uit voor deze chat.','Attachments are disabled for this chat.'));return}
  if(!picker||settings?.external_desktop.access==='nobody'||!settings)return;
  const {box,show,say}=modal(owner,t('Scherm delen','Share screen'));
  const video=el('video',{autoplay:true,muted:true,playsInline:true,hidden:true});
  const image=el('canvas',{hidden:true});
  let stream,unlock,expiry;
  const stop=()=>{
    clearTimeout(expiry);unlock?.();unlock=null;
    stream?.getTracks().forEach(x=>{x.onended=null;x.stop()});stream=null;
    video.srcObject=null;video.hidden=true;take.disabled=true;choose.disabled=false;
  };
  const end=()=>{stop();if(capture===end)capture=null};
  capture=end;
  const choose=el('button',{type:'button'},t('Kies een venster','Choose a window'));
  choose.onclick=async()=>{
    choose.disabled=true;image.hidden=true;attach.disabled=true;
    try{
      const media=await navigator.mediaDevices.getDisplayMedia({video:true,audio:false});
      if(!box.open||!picker.isConnected||capture!==end){media.getTracks().forEach(x=>x.stop());return}
      stream=media;
      const release=await privateDisplay();
      if(!box.open||!picker.isConnected||capture!==end){release?.();stop();return}
      if(!release||media.getVideoTracks()[0].readyState!=='live'){stop();say(t('Sluit de code of schermdeling in het andere tabblad.','Close the code or share in the other tab.'));return}
      unlock=release;
      expiry=setTimeout(()=>{stop();say(t('Voorbeeld verlopen.','Preview expired.'))},60000);
      video.hidden=false;video.srcObject=media;
      media.getVideoTracks()[0].onended=()=>{stop();say(t('Delen gestopt.','Sharing stopped.'))};
      video.onloadeddata=()=>{take.disabled=!stream};
      say(t('Alleen lokaal voorbeeld. Sluiten stopt delen.','Local preview only. Close to stop sharing.'));
    }catch{stop();say(t('Geen venster gedeeld.','No window shared.'))}
  };
  const take=button(t('Beeld vastleggen en stoppen','Freeze and stop'),()=>{
    if(!video.videoWidth||!stream)return;
    const scale=Math.min(1,1920/video.videoWidth,1080/video.videoHeight);
    image.width=Math.round(video.videoWidth*scale);image.height=Math.round(video.videoHeight*scale);
    image.getContext('2d').drawImage(video,0,0,image.width,image.height);
    image.hidden=false;stop();attach.disabled=false;
    say(t('Controleer het beeld op privégegevens. Bij toevoegen wordt het bestand op de server opgeslagen.','Check for private data. Attaching saves the image on the server.'));
  });
  const attach=button(t('Uploaden en bijvoegen','Upload and attach'),async()=>{
    let allowed=false;
    try{allowed=['admins','all'].includes((await ask('connection_status')).connections.external_desktop)}catch{}
    if(!allowed){say(t('Geen toestemming. Beeld niet verstuurd.','Permission missing. Image not sent.'));return}
    const blob=await new Promise(r=>image.toBlob(r,'image/png'));
    if(!blob||image.hidden||!box.open||!picker.isConnected||capture!==end)return;
    const files=new DataTransfer();
    files.items.add(new File([blob],'screen.png',{type:'image/png'}));
    picker.files=files.files;picker.dispatchEvent(new Event('change',{bubbles:true}));box.close();
  },'main');
  take.disabled=attach.disabled=true;
  show(note(t('Je kiest één stilstaand beeld voor deze chat. Geen audio of bediening. Verstuur het bericht zelf.','Choose one still image for this chat. No audio or control. Send the message yourself.')),choose,video,image,actions(take,attach));
}
class ChatMedia extends HTMLElement {
  connectedCallback(){
    const open=button(t('Spraak en beeld','Voice and screen'),()=>{
      const {show}=modal(open,t('Spraak en beeld','Voice and screen'));
      show(button(t('Dicteren','Dictate'),()=>dictate(open)),button(t('Laatste antwoord voorlezen','Read latest reply'),()=>listen(open)));
      if(settings&&composer()?.dataset.agent&&composer().dataset.direct==='true'){
        const form=composer();
        const title=t('Spraakgesprek','Voice conversation');
        show(button(title,()=>{capture=conversation(form,modal(open,title),settings)}));
        if(['admins','all'].includes(settings.external_desktop.access)&&navigator.mediaDevices?.getDisplayMedia){
          const label=t('Doorlopend delen','Share continuously');
          show(button(label,async()=>{
            if(form.querySelector('input[type=file]')?.disabled){
              const {say}=modal(open,label);
              say(t('Bijlagen staan uit voor deze chat.','Attachments are disabled for this chat.'));
              return;
            }
            const menu=panel;
            try{
              const {connections}=await ask('connection_status');
              if(panel!==menu||!menu.open||!form.isConnected)return;
              if(['admins','all'].includes(connections.external_desktop)){
                capture=share(form,modal(open,label));return;
              }
            }catch{}
            if(menu.open)menu.querySelector('[role=status]').textContent=t('Geen toestemming. Controleer de instellingen.','Not allowed. Check settings.');
          }));
        }
        show(button(t('Kluisverwijzing','Vault reference'),()=>reference(open)));
      }
      if(settings&&['admins','all'].includes(settings.external_desktop.access)&&navigator.mediaDevices?.getDisplayMedia){
        show(button(t('Scherm delen','Share screen'),async()=>{
          const menu=panel;
          try{
            const r=await ask('settings');
            if(menu!==panel||!menu.open||!open.isConnected)return;
            mediaSettings(r.settings);
            if(['admins','all'].includes(settings.external_desktop.access)){screen(open);return}
          }catch{}
          if(menu.open)menu.querySelector('[role=status]').textContent=t('Geen toestemming. Controleer de instellingen.','Not allowed. Check settings.');
        }));
      }else show(note(t('Schermdelen staat uit of is hier niet beschikbaar.','Screen sharing is disabled or unsupported.')));
    },'tool');
    open.setAttribute('aria-label',open.textContent);open.title=open.textContent;
    open.textContent='';const icon=document.createElementNS('http://www.w3.org/2000/svg','svg');
    icon.setAttribute('viewBox','0 0 24 24');icon.setAttribute('class','icon');icon.setAttribute('aria-hidden','true');
    const path=document.createElementNS(icon.namespaceURI,'path');path.setAttribute('d','M9 5a3 3 0 0 1 6 0v7a3 3 0 0 1-6 0ZM5 11v1a7 7 0 0 0 14 0v-1M12 19v3M9 22h6');icon.append(path);open.append(icon);
    this.replaceChildren(open);
  }
  disconnectedCallback(){halt()}
}
customElements.define('smidvi-media',ChatMedia);
export function talkKey(keys){
  const b=composer()?.querySelector('smidvi-media button');
  if(!b||!settings?.preferences.push_to_talk.length||settings.preferences.push_to_talk.join('+').toLowerCase()!==keys.toLowerCase())return false;
  dictate(b);return true;
}
