// Browser helpers for phone notifications. The Rust app only sees small JSON answers.
(function () {
  const b64 = (text) => {
    const pad = '='.repeat((4 - (text.length % 4)) % 4);
    const raw = atob((text + pad).replace(/-/g, '+').replace(/_/g, '/'));
    const out = new Uint8Array(raw.length);
    for (let i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i);
    return out;
  };
  const ua = navigator.userAgent || '';
  const ios = /iPad|iPhone|iPod/.test(ua) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
  const standalone = (window.matchMedia && window.matchMedia('(display-mode: standalone)').matches) || window.navigator.standalone === true;
  const supported = !!(navigator.serviceWorker && window.PushManager && 'Notification' in window);
  const supportedPlatform = window.isSecureContext && supported;
  const info = () => JSON.stringify({
    ios,
    standalone,
    supported: supportedPlatform,
    browserSupported: supported,
    secure: !!window.isSecureContext,
    permission: ('Notification' in window) ? Notification.permission : 'unsupported',
  });
  const register = async () => {
    if (!supportedPlatform) throw new Error('unsupported');
    await navigator.serviceWorker.register('/sw.js', { scope: '/' });
    return await navigator.serviceWorker.ready;
  };
  const subscribe = async (publicKey) => {
    let permissionRequest = null;
    try {
      if (!supportedPlatform) return JSON.stringify({ ok: false, problem: 'unsupported' });
      if (!('Notification' in window)) return JSON.stringify({ ok: false, problem: 'unsupported' });
      // Ask while the tap is still fresh: Safari requires a user gesture.
      permissionRequest = Notification.permission === 'default' ? Notification.requestPermission() : null;
      const registration = await register();
      const permission = permissionRequest ? await permissionRequest : Notification.permission;
      if (permission !== 'granted') return JSON.stringify({ ok: false, problem: 'denied' });
      // Smidvi does not know this device (any more), so an old subscription can be expired
      // or belong to another key. A new one always works.
      const old = await registration.pushManager.getSubscription();
      if (old) await old.unsubscribe();
      const subscription = await registration.pushManager.subscribe({
        userVisibleOnly: true,
        applicationServerKey: b64(publicKey),
      });
      const json = subscription.toJSON();
      const keys = json.keys || {};
      if (!json.endpoint || !keys.p256dh || !keys.auth) return JSON.stringify({ ok: false, problem: 'bad_subscription' });
      return JSON.stringify({ ok: true, endpoint: json.endpoint, p256dh: keys.p256dh, auth: keys.auth });
    } catch (e) {
      const message = String(e && e.message || e || '');
      return JSON.stringify({ ok: false, problem: message || 'failed' });
    }
  };
  const unsubscribe = async () => {
    try {
      if (!('serviceWorker' in navigator)) return true;
      const registration = await navigator.serviceWorker.getRegistration('/');
      if (!registration) return true;
      const subscription = await registration.pushManager.getSubscription();
      if (subscription) await subscription.unsubscribe();
      return true;
    } catch (e) {
      return false;
    }
  };
  const warm = () => { if (supportedPlatform) register().catch(() => {}); return true; };
  window.__smidviPush = { info, warm, subscribe, unsubscribe };
})();
