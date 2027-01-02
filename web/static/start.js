import './settings/index.js';
import start from './smidvi.js';

// A page restored from the back/forward cache may belong to a previous session.
addEventListener('pagehide',event=>{
  if(event.persisted && document.querySelector('.app')) document.documentElement.hidden=true;
});
addEventListener('pageshow',event=>{if(event.persisted)location.reload()});

const broken = document.getElementById('broken');
const t = (nl,en) => window.smidviText(document.documentElement.lang,nl,en);
const brand = (window.__SMIDVI_BRAND__ && window.__SMIDVI_BRAND__.name) || 'Smidvi';

if (broken) {
  const p = broken.querySelector('p');
  const b = broken.querySelector('button');
  if (p) {
    p.textContent = brand + t(' liep vast. Je berichten zijn bewaard.', ' got stuck. Your messages are safe.');
  }
  if (b) {
    b.textContent = t('Laad opnieuw','Reload');
    b.onclick = () => location.reload();
  }
}

const showBroken = () => {
  if (window.__smidviBoot && !window.__smidviBoot.isFinished()) {
    window.__smidviBoot.fail(
      brand + t(' kon niet starten. Probeer het opnieuw.', ' could not start. Please try again.')
    );
  } else if (broken) {
    broken.hidden = false;
  }
};

addEventListener('smidvi-broken', showBroken);
start({ module_or_path: new URL('./smidvi_bg.wasm', import.meta.url) }).catch((e) => {
  console.error(e);
  showBroken();
});
