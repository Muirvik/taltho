import {settingsRequest} from '../smidvi.js';

export const t=(nl,en)=>window.smidviText(document.documentElement.lang,nl,en);
export const read=(key, fallback='')=>{try{return localStorage.getItem(key)??fallback}catch{return fallback}};
export const save=(key,v)=>{if(v===null)localStorage.removeItem(key);else localStorage.setItem(key,v)};
export async function ask(message){
  const result=await settingsRequest(JSON.stringify(message));
  return JSON.parse(result);
}
export function el(tag,props={},...items){
  const node=document.createElement(tag);
  for(const [k,v] of Object.entries(props)){
    if(v==null) continue;
    if(k.startsWith('on')) node.addEventListener(k.slice(2),v);
    else if(k==='class')node.className=v;
    else if(k.startsWith('aria-')||k.startsWith('data-')||k==='role')node.setAttribute(k,v);
    else node[k]=v;
  }
  node.append(...items.flat(Infinity).filter(x=>x!=null&&x!==false));
  return node;
}
export const div=(cls,...items)=>el('div',{class:cls},...items);
export const note=text=>el('p',{class:'hint'},text);
export const section=(title,...items)=>el('section',{},el('h2',{},title),div('set-group',...items));
export const actions=(...items)=>div('set-actions',...items);
export const row=(title,control,help)=>div('set-row',div('set-label',el('b',{},title),help?note(help):null),control);
// Another page of this app opens without loading the app again.
export function go(url){
  if(location.pathname!==url)history.pushState(null,'',url);
  dispatchEvent(new PopStateEvent('popstate'));
}
export const inside=(href,props,...items)=>el('a',{href,...props,onclick:e=>{
  if(e.ctrlKey||e.metaKey||e.shiftKey||e.altKey)return;
  e.preventDefault();go(href);
}},...items);
export const link=(title,href)=>inside(href,{class:'button'},title);
export const host=()=>document.querySelector('smidvi-settings,smidvi-page');
export const date=v=>v?new Date(v).toLocaleString(document.documentElement.lang,{dateStyle:'medium',timeStyle:'short'}):'';
export const input=(title,value='',opts={})=>el('input',{'aria-label':title,value,autocomplete:'off',...opts});
export const field=(title,value='',opts={})=>el('label',{class:'field'},title,input(title,value,opts));
export const text=(title,value,opts={})=>el('textarea',{'aria-label':title,rows:4,value,...opts});
export function select(title,value,items,onchange,opts={}){
  const node=el('select',{'aria-label':title,...opts},items.map(([v,name])=>el('option',{value:v},name)));
  node.value=String(value??'');
  if(onchange) node.onchange=()=>run(node,()=>onchange(node.value),()=>node.value=String(value));
  return node;
}
export function toggle(title,on,change,opts={}){
  const c=input(title,'1',{type:'checkbox',role:'switch',checked:on,...opts});
  if(change)c.onchange=()=>run(c,()=>change(c.checked),()=>c.checked=!c.checked);
  return c;
}
export function report(message,error=false){
  const status=host()?.querySelector('.set-status');
  if(!status)return;
  status.textContent=message;
  status.classList.toggle('bad',error);
  clearTimeout(status.timer);
  if(!error)status.timer=setTimeout(()=>status.replaceChildren(),3200);
}
export const saved=()=>report(t('Opgeslagen','Saved'));
export function failure(e){
  report(typeof e==='string'?e:t('Niet gelukt. Controleer je verbinding en probeer opnieuw.','Could not complete the action. Check your connection and try again.'),true);
}
export async function run(control,fn,undo){
  if(control.disabled)return;
  const restoreFocus=document.activeElement===control;
  control.disabled=true;
  control.setAttribute('aria-busy','true');
  try{report('');await fn()}catch(e){undo?.();failure(e)}
  finally{
    control.disabled=false;control.removeAttribute('aria-busy');
    if(restoreFocus&&control.isConnected&&document.activeElement===document.body)control.focus({preventScroll:true});
  }
}
export function button(label,fn,cls=''){
  const b=el('button',{type:'button',class:cls},label);
  b.onclick=()=>run(b,fn);
  return b;
}
export function form(saveLabel,submit,...items){
  const b=el('button',{type:'submit',class:'main'},saveLabel);
  const f=el('form',{class:'set-form',autocomplete:'off'},...items,actions(b));
  f.onsubmit=e=>{e.preventDefault();run(b,()=>submit(f,new FormData(f)))};
  return f;
}
export function filtered(label,items,render){
  const q=input(label,'',{type:'search',placeholder:label});
  const body=div('set-list');
  const paint=()=>{
    const shown=items.filter(([str])=>str.toLowerCase().includes(q.value.toLowerCase().trim()));
    body.replaceChildren(...(shown.length?shown.map(([,v])=>render(v)):[note(t('Geen resultaten','No results'))]));
  };
  q.oninput=paint;paint();
  return div('set-list',q,body);
}
export function confirmChange(title,description,fn){
  const dialog=el('dialog',{class:'set-confirm','aria-labelledby':'set-confirm-title'});
  const close=()=>dialog.close();
  const cancel=button(t('Annuleren','Cancel'),close);
  dialog.append(el('h2',{id:'set-confirm-title'},title),el('p',{},description),actions(cancel,
    button(title,async()=>{close();await fn()},'danger')));
  host().append(dialog);
  dialog.onclose=()=>dialog.remove();dialog.showModal();cancel.focus();
}
export const empty=()=>note(t('Nog geen items.','No items yet.'));
export function download(name,data){
  const a=el('a',{download:name,href:URL.createObjectURL(new Blob([JSON.stringify(data,null,2)],{type:'application/json'}))});
  a.click();setTimeout(()=>URL.revokeObjectURL(a.href),1000);
}
export const choices=(nl,en)=>nl.map((v,i)=>[v[0],t(v[1],en[i])]);

// Keep edits local to this form. Merge changed keys into the latest successful response.
export const saveLabel=t('Opslaan','Save');
export const off=t('Uit','Off'),auto=t('Automatisch','Automatic');
export const edit=t('Wijzigen','Edit'),remove=t('Verwijderen','Delete');
export const names=(list)=>list.map(x=>[x.id,x.name]);
export const byId=(list,id)=>list.find(x=>x.id===id)?.name||id;
export const lines=s=>s.split('\n').map(v=>v.trim()).filter(Boolean);
export const group=(title,...items)=>el('details',{class:'set-group'},el('summary',{},title),...items);
export function selector(label,items,ids=[]){
  const checks=items.map(([id,name])=>el('label',{class:'set-check'},input(name,id,{type:'checkbox',checked:ids.includes(id)}),name));
  const switches=()=>checks.map(c=>c.firstChild);
  const all=()=>switches().forEach(c=>c.checked=true);
  const none=()=>switches().forEach(c=>c.checked=false);
  const node=el('fieldset',{},el('legend',{},label),checks.length?
    [actions(button(t('Alle huidige','All current'),all),button(t('Geen','None'),none)),checks]:empty());
  node.values=()=>switches().filter(c=>c.checked).map(c=>c.value);
  return node;
}
export function fields(obj,defs){
  const controls=[];
  const rows=defs.map(def=>{
    if(!Array.isArray(def))return def;
    const [key,title,type,help,extra={}]=def;
    let c,get;
    const v=obj[key]??'';
    if(Array.isArray(type)) {
      c=select(title,v,type,null,extra);
      if(c.selectedIndex<0)c.add(el('option',{value:v,selected:true},v||auto));
    }else if(type==='bool'){
      c=toggle(title,!!v,null,extra);get=()=>c.checked;
    }else if(type==='lines'||type==='area'){
      c=text(title,type==='lines'?(v||[]).join('\n'):v,extra);
      if(type==='lines')get=()=>lines(c.value);
    }else if(type==='number'){
      c=input(title,v,{type,min:0,max:4294967295,required:true,...extra});get=()=>c.valueAsNumber;
    }else c=input(title,v,{type:type||'text',...extra});
    c.name=key;
    controls.push([key,get||(()=>c.value.trim())]);
    return type==='area'||type==='lines'
      ?el('label',{class:'field'},title,c,help?note(help):null)
      :type==='bool'
        ?el('label',{class:'set-row member-toggle'},el('span',{class:'set-label'},el('b',{},title),help?el('span',{class:'hint'},help):null),c)
        :row(title,c,help);
  });
  return {rows,values:()=>Object.fromEntries(controls.map(([k,get])=>[k,get()]))};
}
export function editor(title,obj,defs,submit,label=saveLabel){
  const f=fields(obj,defs);
  return section(title,form(label,async(node)=>{await submit(f.values(),node);saved()},f.rows));
}
export function media(title,id,video=false){
  const picker=input(title,'',{type:'file',accept:'image/png,image/jpeg,image/gif,image/webp'+(video?',video/mp4':'')});
  const clear=toggle(t('Huidige verwijderen','Remove current'),false);
  const node=div('set-list',el('label',{class:'field'},title,picker),
    id?row(t('Huidige niet meer gebruiken','Stop using current file'),clear):null,
    note(t('Bij opslaan komt de upload ook in Bestanden.','Saving also adds the upload to Files.')));
  node.valueAsync=async()=>{
    const file=picker.files[0];
    if(!file)return clear.checked?'':id;
    if(!picker.accept.split(',').includes(file.type))throw t('Kies een ondersteund bestand.','Choose a supported file.');
    const r=await fetch('/files?name='+encodeURIComponent(file.name),{method:'POST',body:file});
    if(!r.ok)throw t('Upload mislukt. Controleer het bestand en de grootte.','Upload failed. Check file and size.');
    const result=await r.json();
    if(video)save('wall.media.'+result.id,file.type.startsWith('video/')?'video':'image');
    return result.id;
  };
  return node;
}
export const fileUrl=id=>'/files/'+encodeURIComponent(id)+'/image.png';
export const configOnly=noteText=>note(t('Alleen configuratie. ','Configuration only. ')+noteText);

export function chord(e){
  return [e.ctrlKey||e.metaKey?'Ctrl':'',e.shiftKey?'Shift':'',e.altKey?'Alt':'',
    e.key===' '?'Space':e.key.length===1?e.key.toUpperCase():e.key].filter(Boolean).join('+');
}

// Prevent code display and screen capture from overlapping in other tabs
// of this origin when the browser supports Web Locks. Never store a code.
export function privateDisplay(){
  if(!navigator.locks?.request)return Promise.resolve(()=>{});
  return new Promise((resolve,reject)=>{
    navigator.locks.request('smidvi-private-display',{ifAvailable:true},lock=>{
      if(!lock){resolve(null);return}
      return new Promise(release=>resolve(release));
    }).catch(reject);
  });
}
