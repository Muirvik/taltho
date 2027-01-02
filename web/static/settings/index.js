import {t,el,ask,div,input,note,button,report,failure,saved,go,inside} from './ui.js';
import {personal} from './personal.js';
import {admin} from './admin.js';
import {vault} from './vault.js';
import {apply,install} from './effects.js';
import './pages.js';

const yours=t('Jouw instellingen','Your settings'),server=t('Serverinstellingen','Server settings');
const menus=[
  [yours,[
    ['start','Aan de slag','Getting started','help uitleg guide wizard threads kanalen channels skills routines memory geheugen vault kluis ssh bestanden files ai accounts agents settings'],
    ['profile','Profiel','Profile','naam bio avatar foto'],
    ['preferences','Voorkeuren','Preferences','taal language theme thema appearance weergave spraak voice meldingen notifications achtergrond wallpaper acp stappen steps compact'],
    ['proactivity','Proactiviteit','Proactivity','deadlines controle check routines suggesties'],
    ['keyboard','Toetsenbord','Keyboard','shortcuts sneltoetsen'],
    ['invites','Vrienden uitnodigen','Invite friends','uitnodiging code'],
    ['billing','Facturering','Billing','credits verbruik tokens'],
    ['device','Apparaten en beveiliging','Devices and security','push password wachtwoord koppelen pair']
  ]],
  [server,[['general','Algemeen','General','logo privacy e-mail signal'],['providers','Aanbieders','Providers','model AI ACP accounts lokaal ollama'],['personality','Persoonlijkheid','Personality','stijl regels rules gedrag']]],
  [t('Agents','Agents'),[['defaults','Standaarden voor agents','Agent defaults','threads parallel spraak stem tijdzone voice timezone Gemini credits commits'],['memory','Geheugen','Memory','skills herinneringen leren review'],
    ['vault','Kluis','Vault','logins api csv crypto wachtwoord totp'],['browsers','Browserprofielen','Browser profiles','proxy user-agent'],['sites','Sites','Sites','websites urls']]],
  [t('Personen','People'),[['members','Leden','Members','toegang'],['roles','Machtigingen','Permissions','rollen roles'],['mcp','MCP-toegang','MCP access','tools servers'],['audit','Auditlog','Audit log','geschiedenis log']]],
  [t('Server','Server'),[['storage','Opslag','Storage','opruimen cleanup ruimte prullenbak'],['google','Google-apps','Google apps','gmail calendar drive'],['updates','Updates','Updates','versie release'],['desktop','Extern bureaublad','Remote desktop','scherm delen screen'],
    ['import','Importeren','Import','csv json'],['transfer','Overdracht','Transfer','exporteren backup'],['experimental','Experimenteel','Experimental','flags beta']]]
];
const routes=menus.flatMap(([,items])=>items);
// Own drawings on a grid of 24.
const marks={
  start:'M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17ZM15.5 8.5l-2 5-5 2 2-5Z',
  profile:'M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8ZM4.5 20a7.5 7.5 0 0 1 15 0',
  preferences:'M4 8h8M18 8h2M4 16h2M12 16h8M15 5.500a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5ZM9 13.500a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5Z',
  proactivity:'M12 4l1.8 5.200L19 11l-5.2 1.800L12 18l-1.8-5.200L5 11l5.2-1.800ZM19 4v3M17.5 5.500h3',
  keyboard:'M3 7h18v10H3ZM7 10.500h.01M11 10.500h.01M15 10.500h.01M8 14h8',
  invites:'M4 10h16v10H4ZM12 10v10M4 14h16M12 10c-5 0-5-5-2.5-5S12 10 12 10s0-5 2.5-5 2.5 5-2.5 5',
  billing:'M3.5 6h17v12h-17ZM3.5 10h17M7 14.500h3',
  device:'M8 3h8v18H8ZM11 18h2',
  general:'M12 8.500a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7ZM12 3v2.500M12 18.500V21M3 12h2.500M18.5 12H21M5.6 5.600l1.8 1.800M16.6 16.600l1.8 1.800M18.4 5.600l-1.8 1.800M7.4 16.600l-1.8 1.8',
  providers:'M8 4v5M16 4v5M5.5 9h13v3a6.5 6.5 0 0 1-13 0ZM12 18.500V21',
  personality:'M12 3.500a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17ZM9 10v.01M15 10v.01M8.5 14.500c2 2 5 2 7 0',
  defaults:'M6 8h12v10H6ZM12 8V4M9.5 12v1.500M14.5 12v1.500M3.5 12v3M20.5 12v3',
  memory:'M6 4h12v16l-6-4-6 4Z',vault:'M5 4h14v16H5ZM12 8.500a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7ZM12 12v2',
  browsers:'M3.5 5h17v14h-17ZM3.5 9h17M6.5 7h.01M9 7h.01',
  sites:'M12 3.500a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17ZM3.5 12h17M12 3.500c3 3 3 14 0 17M12 3.500c-3 3-3 14 0 17',
  members:'M9 5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7ZM2.5 19a6.5 6.5 0 0 1 13 0M16 5.500a3.5 3.5 0 0 1 0 6M18 14.500a6.5 6.5 0 0 1 3.5 4.5',
  roles:'M12 3.500l7 3v5c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9v-5ZM9 12l2.2 2.200L15 10.5',
  mcp:'M9 9L6 12a4.2 4.2 0 0 0 6 6l3-3M15 15l3-3a4.2 4.2 0 0 0-6-6L9 9M10 14l4-4',
  audit:'M6 3.500h12v17H6ZM9 8h6M9 12h6M9 16h3',
  storage:'M12 4c4 0 7 1.2 7 2.800S16 9.5 12 9.5 5 8.3 5 6.8 8 4 12 4ZM5 7v10c0 1.6 3 3 7 3s7-1.4 7-3V7M5 12c0 1.6 3 3 7 3s7-1.4 7-3',
  google:'M4 4.500h6.500V11H4ZM13.5 4.500H20V11h-6.500ZM4 14h6.500v6H4ZM17 14v6M14 17h6',
  updates:'M12 3.500a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17ZM12 8v7.500M8.5 12.500l3.5 3.5 3.5-3.5',
  desktop:'M3.5 5h17v11h-17ZM9 20h6M12 16v4',
  import:'M12 4v10M8 10.500l4 4 4-4M4.5 15v5h15v-5',transfer:'M4 9h15M15 5l4 4-4 4M20 16H5M9 12.500L5 16l4 4',
  experimental:'M9.5 4h5M10.5 4v6L5 19.500h14L13.5 10V4M8 15h8'
};
function icon(d){
  const ns='http://www.w3.org/2000/svg',s=document.createElementNS(ns,'svg'),p=document.createElementNS(ns,'path');
  s.setAttribute('viewBox','0 0 24 24');s.setAttribute('class','icon');s.setAttribute('aria-hidden','true');p.setAttribute('d',d);s.append(p);
  return s;
}
export const path=k=>k==='vault'?'/vault':'/settings/'+k;
function navlink(key,title,cls=''){
  return inside(path(key),{class:cls||null},marks[key]&&!cls?icon(marks[key]):null,title);
}
class Settings extends HTMLElement {
  connectedCallback(){
    if(!this.isConnected)return;
    const slug=location.pathname.split('/')[2],sub=decodeURIComponent(location.pathname.split('/')[3]||''),id=location.pathname==='/vault'?'vault':slug;
    const [key,nl,en]=routes.find(([k])=>id===k)||routes[0];
    const mine=menus[0][1].some(([k])=>k===key);
    const search=t('Instellingen zoeken','Search settings');
    const q=input(search,'',{type:'search',placeholder:search});
    const list=div('set-links');
    const title=el('h1',{tabIndex:-1},t(nl,en));
    const status=div('set-status');status.setAttribute('role','status');
    const content=div('set-content');
    const menu=button(t('Menu','Menu'),()=>{this.classList.toggle('show-nav');menu.setAttribute('aria-expanded',this.classList.contains('show-nav'));if(this.classList.contains('show-nav'))q.focus();else title.focus()});
    menu.className='set-menu';menu.setAttribute('aria-expanded','false');
    const heading=el('strong',{},mine?yours:server);
    const nav=el('nav',{'aria-label':t('Instellingen','Settings')},heading,q,list,navlink(mine?'general':'profile',mine?server:yours));
    const paint=()=>{
      list.replaceChildren();
      const f=q.value.trim().toLowerCase();
      for(const [i,[name,items]] of menus.entries()){
        if(!f&&mine!==(i===0))continue;
        const hits=items.filter(r=>!f||[...r,t(r[1],r[2])].join(' ').toLowerCase().includes(f));
        if(!hits.length)continue;
        if(f||i>1)list.append(el('h2',{},name));
        for(const [k,n,e] of hits){
          const a=navlink(k,t(n,e));
          if(k===key)a.setAttribute('aria-current','page');
          list.append(a);
        }
      }
      if(!list.childElementCount)list.append(note(t('Geen resultaten','No results')));
    };
    q.oninput=paint;q.onkeydown=e=>{if(e.key==='Enter')list.querySelector('a')?.click()};paint();
    this.onkeydown=e=>{if(e.key==='Escape'&&this.classList.contains('show-nav'))menu.click()};
    const close=el('a',{href:'/',class:'tool','aria-label':t('Sluiten','Close'),title:t('Sluiten','Close'),onclick:e=>{e.preventDefault();go('/')}},icon('M6 6l12 12M18 6L6 18'));
    const scroll=div('set-scroll',title,content);
    this.replaceChildren(el('header',{},menu,close),nav,div('set-main',status,scroll));
    list.querySelector('[aria-current]')?.scrollIntoView({block:'nearest'});
    title.focus({preventScroll:true});
    const ctx={go,navlink:(k,label)=>navlink(k,label,'button'),key,sub,title,alive:()=>this.isConnected};
    let epoch=0;
    ctx.render=async(reset=false)=>{
      if(!this.isConnected)return;
      const n=++epoch;
      const body=await (key==='vault'?vault:mine?personal:admin)(ctx);
      if(n!==epoch||!this.isConnected)return;
      content.replaceChildren(...[body].flat(Infinity).filter(Boolean));
      if(reset){scroll.scrollTop=0;title.focus({preventScroll:true})}
      if(!mine)heading.textContent=ctx.s.server.server_name||server;
    };
    ctx.write=async(message,redraw=false)=>{
      if(ctx.busy)throw t('Even wachten tot het opslaan klaar is.','Wait for the previous save to finish.');
      ctx.busy=true;
      try{
        const result=await ask(message);
        if(message==='settings'||message.save_acp_agent||message.delete_acp_agent||message.save_agent_defaults||message.save_member||message.delete_member){
          ctx.start=(await ask('start')).start;
        }
        if(!this.isConnected)return result;
        if(result.settings){ctx.s=result.settings;apply(ctx.s);heading.textContent=mine?yours:ctx.s.server.server_name||server}
        if(redraw)await ctx.render();
        if(message==='check_updates'){
          if(ctx.s.updates.check_error)report(t('Versiecontrole mislukt.','Version check failed.'),true);
          else report(t('Versie gecontroleerd.','Version checked.'));
        }else if(typeof message==='string')report(t('Bijgewerkt.','Refreshed.'));
        else saved();
        return result;
      }finally{ctx.busy=false}
    };
    const load=async()=>{
      content.replaceChildren(note(t('Laden...','Loading...')));
      try{
        const [{settings},{start}]=await Promise.all([ask('settings'),ask('start')]);
        if(!this.isConnected)return;
        ctx.s=settings;ctx.start=start;
        if(key==='providers'&&settings.providers.auto_discover_local&&settings.providers.scan_hosts.length){
          ctx.s=(await ask('refresh_providers')).settings;
          if(!this.isConnected)return;
        }
        apply(ctx.s);await ctx.render();
      }catch(e){
        if(!this.isConnected)return;
        failure(e);content.replaceChildren(button(t('Opnieuw proberen','Retry'),load));
      }
    };
    load();
  }
}
customElements.define('smidvi-settings',Settings);
install(go);
