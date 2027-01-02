// A smithy at night: the fire wakes and the hammer falls twice. Original scenery shared by the desktop and web entry points.
(function () {
  "use strict";

  function forge() {
    // All coordinates are local to the illustration. The face of the anvil is at y=196.
    const repeat = (n, draw) => Array.from({length: n}, (_, i) => draw(i)).join("");
    // The same scatter on every start.
    const any = i => Math.abs(Math.sin(i * 12.9898) * 43758.5453) % 1;
    const snow = (x, y, k) => `<path fill="#dfe9e6" opacity=".75" transform="translate(${x} ${y}) scale(${k})" d="M0 0L16 14L11 18L17 29L6 23L1 33L-6 21L-15 27L-9 14Z"/>`;
    const stars = (x, y, w, h, n) => repeat(n, i => `<circle cx="${(x + any(i + x) * w).toFixed(0)}" cy="${(y + any(i * 3 + x) * h).toFixed(0)}" r="${i % 4 ? 1.2 : 2}" opacity="${(.35 + any(i * 7) * .5).toFixed(2)}"/>`);
    // Stones of the chimney, laid in courses. Those near the fire catch more light.
    const course = (y, left, right, h, row) => {
      let x = left, out = "", i = row * 17;
      while (x < right - 8) {
        let w = 44 + any(++i) * 58;
        if (right - x - w < 30) w = right - x;
        const near = Math.max(0, 1 - Math.hypot(x + w / 2, y - 120) / 420);
        const warm = Math.round(20 + near * 74 + any(i * 5) * 9);
        out += `<rect x="${(x + 1.5).toFixed(1)}" y="${y + 1.5}" width="${(w - 3).toFixed(1)}" height="${h - 3}" rx="6" fill="rgb(${warm + 4} ${Math.round(28 + near * 22 + any(i) * 8)} ${Math.round(33 - near * 4 + any(i) * 8)})"/>`;
        x += w;
      }
      return out;
    };
    const stones = repeat(16, r => {
      const y = -450 + r * 44, half = y < -40 ? 214 + Math.max(0, (y + 200) * .28) : 286;
      if (y < -4) return course(y, -half, half, 44, r);
      // The mouth of the hearth stays open.
      const gap = y < 40 ? 128 : y < 84 ? 172 : 186;
      return course(y, -half, -gap, 44, r) + course(y, gap, half, 44, r + 40);
    });
    const flame = (x, w, h, lean) => `M${x - w} 214C${x - w * 1.1} ${214 - h * .4} ${x - w * .3 + lean} ${214 - h * .55} ${x + lean} ${214 - h}C${x + w * .25 + lean} ${214 - h * .6} ${x + w * 1.1} ${214 - h * .45} ${x + w} 214Z`;
    const coals = repeat(46, i => `<ellipse cx="${(-158 + any(i) * 316).toFixed(0)}" cy="${(206 + any(i * 3) * 20).toFixed(0)}" rx="${(8 + any(i * 5) * 10).toFixed(1)}" ry="${(5 + any(i * 9) * 5).toFixed(1)}" fill="${["#6b2413", "#b4481b", "#e9783a", "#ffb765", "#2a1a18"][i % 5]}"/>`);
    // Sparks leave the blow in a fan. Long ones fly far and bend down.
    const burst = repeat(34, i => {
      const a = (-172 + any(i + 3) * 164) * Math.PI / 180, r = 26 + any(i * 7) * 62, l = 14 + any(i * 11) * 62;
      const x = Math.cos(a), y = Math.sin(a), fall = l * l / 260;
      return `<path stroke-width="${(1.4 + any(i * 13) * 2.6).toFixed(1)}" stroke="${["#fff0c4", "#ffd083", "#ff9f4d"][i % 3]}" d="M${(x * r).toFixed(1)} ${(y * r).toFixed(1)}Q${(x * (r + l * .6)).toFixed(1)} ${(y * (r + l * .6)).toFixed(1)} ${(x * (r + l)).toFixed(1)} ${(y * (r + l) + fall).toFixed(1)}"/>`;
    });
    const embers = repeat(26, i => `<circle cx="${(-190 + any(i) * 380).toFixed(0)}" cy="${(-60 + any(i * 3) * 250).toFixed(0)}" r="${(1.2 + any(i * 7) * 2).toFixed(1)}" opacity="${(.3 + any(i * 5) * .6).toFixed(2)}"/>`);
    // Tools on their pegs: the long handle is wood, the working end is iron.
    const peg = (x, y) => `<circle cx="${x}" cy="${y}" r="5" fill="#0a1214"/>`;
    const tongs = (x, y, k) => `<g transform="translate(${x} ${y}) scale(${k})" fill="none" stroke="#31444a" stroke-width="7" stroke-linecap="round"><path d="M-10 0C-16 60 8 96 12 128C18 150 8 168-2 176M10 0C16 60-8 96-12 128C-18 150-8 168 2 176"/><circle cy="101" r="6" fill="#c98a50" stroke="none"/></g>`;
    const maul = (x, y, k, a) => `<g transform="translate(${x} ${y}) rotate(${a}) scale(${k})"><path fill="#5b3a22" d="M-5 0H5L7 142H-7Z"/><path fill="#31444a" d="M-34-16H26L36-8V16L26 22H-34Z"/><path fill="#c98a50" opacity=".55" d="M-34-16H26L36-8H-34Z"/></g>`;
    const frame = document.createElement("div");
    // Literal artwork only. No account data or network resources enter this template.
    frame.innerHTML = `<svg class="forge" aria-hidden="true" focusable="false" viewBox="-1200 -450 2400 900" preserveAspectRatio="xMidYMid slice" xmlns="http://www.w3.org/2000/svg">
      <defs>
        <linearGradient id="dusk" x2="0" y2="1"><stop stop-color="#081114"/><stop offset=".6" stop-color="#15393f"/><stop offset="1" stop-color="#3f7073"/></linearGradient>
        <linearGradient id="curtain" x2="0" y2="1"><stop stop-color="#6fd0b6" stop-opacity="0"/><stop offset=".7" stop-color="#6fd0b6" stop-opacity=".5"/><stop offset="1" stop-color="#9fe3c4" stop-opacity="0"/></linearGradient>
        <linearGradient id="strait" x2="0" y2="1"><stop stop-color="#4f8583"/><stop offset="1" stop-color="#0f272c"/></linearGradient>
        <linearGradient id="floor" x2="0" y2="1"><stop stop-color="#1b2022"/><stop offset="1" stop-color="#080e10"/></linearGradient>
        <linearGradient id="iron" x2="0" y2="1"><stop stop-color="#4b5d61"/><stop offset=".3" stop-color="#22343a"/><stop offset="1" stop-color="#0c171a"/></linearGradient>
        <linearGradient id="hot"><stop stop-color="#ffcf80"/><stop offset=".22" stop-color="#fff3cf"/><stop offset=".48" stop-color="#ffb04f"/><stop offset=".72" stop-color="#d4531f"/><stop offset="1" stop-color="#4c2a22"/></linearGradient>
        <radialGradient id="blaze"><stop stop-color="#ffb765" stop-opacity=".62"/><stop offset=".3" stop-color="#e9783a" stop-opacity=".3"/><stop offset=".68" stop-color="#b4481b" stop-opacity=".1"/><stop offset="1" stop-color="#b4481b" stop-opacity="0"/></radialGradient>
        <radialGradient id="flash"><stop stop-color="#fff3cf" stop-opacity=".95"/><stop offset=".3" stop-color="#ffc069" stop-opacity=".5"/><stop offset="1" stop-color="#ff9f4d" stop-opacity="0"/></radialGradient>
        <clipPath id="gate"><path d="M560 236V-96Q700-190 840-96V236Z"/></clipPath>
        <clipPath id="pane"><path d="M-850-130H-620V70H-850Z"/></clipPath>
      </defs>
      <path fill="#0f1c1f" d="M-1200-450H1200V236H-1200Z"/>
      <g fill="none" stroke="#070e10" stroke-width="3">${repeat(31, i => `<path d="M${-1200 + i * 80} -450V236"/>`)}</g>
      <g clip-path="url(#gate)"><path fill="url(#dusk)" d="M540-200H860V240H540Z"/><g fill="#f3ecdc">${stars(560, -160, 280, 150, 16)}</g>
        <path class="aurora" fill="url(#curtain)" d="M480-60C560-190 640-160 700-120S820-90 900-190V-60C820 0 760-10 690-20S560 0 480 50Z"/>
        <path fill="#2c555a" d="M540 120L600 20L640 70L706-36L760 50L800 10L870 120Z"/><path fill="#1b3e43" d="M540 130L580 84L640 116L700 70L770 118L820 82L870 126V150H540Z"/>${snow(706, -36, 1.3)}${snow(600, 20, .8)}${snow(800, 10, .8)}
        <path fill="url(#strait)" d="M540 138H860V240H540Z"/><path stroke="#9fe3c4" stroke-opacity=".4" stroke-width="2" d="M600 156H680M650 172H760M590 190H640M700 198H800"/>
        <path fill="#0d2024" d="M540 206Q620 182 700 206T860 200V240H540Z"/></g>
      <path fill="none" stroke="#241a14" stroke-width="22" d="M560 236V-96Q700-190 840-96V236"/><path fill="none" stroke="#c98a50" stroke-opacity=".35" stroke-width="2" d="M549 236V-98"/>
      <g clip-path="url(#pane)"><path fill="url(#dusk)" d="M-850-130H-620V70H-850Z"/><g fill="#f3ecdc">${stars(-850, -130, 230, 110, 14)}</g>
        <path class="aurora" fill="url(#curtain)" d="M-900-20C-820-110-760-60-720-50S-640-100-580-120V-20C-650 20-720 10-760 20S-850 30-900 60Z"/>
        <path fill="#2c555a" d="M-870 74L-800 0L-760 36L-700-30L-600 74Z"/>${snow(-700, -30, 1)}${snow(-800, 0, .7)}</g>
      <path fill="none" stroke="#241a14" stroke-width="16" d="M-850-130H-620V70H-850ZM-735-130V70M-850-30H-620"/>
      <path fill="#1a1410" d="M-1200-330H1200V-292H-1200Z"/><path fill="#c98a50" opacity=".16" d="M-1200-294H1200V-290H-1200Z"/>
      <path fill="#1a1410" d="M-1010-450H-972V236H-1010ZM972-450H1010V236H972ZM-470-450H-440V236H-470ZM440-450H470V236H440Z"/>
      <path fill="none" stroke="#241a14" stroke-width="12" d="M-440-70H-300M300-70H440"/><path fill="none" stroke="#1a1410" stroke-width="16" d="M-545-292L-470-210M545-292L470-210"/>
      ${peg(-412, -70)}${peg(-362, -70)}${peg(-322, -70)}${tongs(-412, -66, .86)}${maul(-357, 70, .78, 180)}${tongs(-322, -66, .62)}
      ${peg(330, -70)}${peg(374, -70)}${peg(416, -70)}${maul(332, 52, .7, 180)}${tongs(374, -66, .74)}${maul(416, 74, .8, 180)}
      <path fill="#0b1416" d="M-214-450H214V-200L286-30V236H-286V-30L-214-200Z"/>
      ${stones}
      <path fill="#1d0f0c" d="M-186 236V84C-180 20-96-4 0-4S180 20 186 84V236Z"/>
      <path fill="none" stroke="#2a3a3d" stroke-width="20" d="M-188 236V86C-182 18-98-8 0-8S182 18 188 86V236"/><path fill="none" stroke="#e39d5c" stroke-opacity=".7" stroke-width="3" d="M-178 236V86C-172 26-92 2 0 2S172 26 178 86V236"/>
      <path fill="url(#floor)" d="M-1200 234H1200V450H-1200Z"/>
      <g stroke="#060b0d" stroke-width="3">${repeat(15, i => `<path d="M${(i - 7) * 110} 234L${(i - 7) * 210} 450"/>`)}</g>
      <circle class="blaze" cy="150" r="760" fill="url(#blaze)"/>
      <g class="flames"><path fill="#b4481b" d="${flame(-112, 50, 104, -6)}${flame(-44, 62, 150, 10)}${flame(40, 66, 168, -8)}${flame(116, 48, 112, 8)}"/><path fill="#e9783a" d="${flame(-96, 34, 72, 4)}${flame(-30, 44, 116, -6)}${flame(44, 46, 128, 6)}${flame(108, 32, 78, -4)}"/><path fill="#ffc069" d="${flame(-62, 24, 54, 4)}${flame(4, 32, 88, -4)}${flame(66, 24, 64, 5)}"/></g>
      ${coals}
      <g fill="#ffc069" class="embers">${embers}</g>
      <g><path fill="#22170f" d="M-360 236V150H-292V236Z"/><path fill="#3a2718" d="M-420 150Q-360 128-286 168L-206 190-286 204Q-360 230-420 206Z"/><path fill="none" stroke="#0a1214" stroke-width="4" d="M-398 148V210M-372 142V214M-346 144V214M-320 152V210"/><path fill="none" stroke="#c98a50" stroke-opacity=".8" stroke-width="3" d="M-420 150Q-360 128-286 168L-206 190"/></g>
      <g><path fill="#2b1d13" d="M292 168H396L386 300H302Z"/><path stroke="#0a1214" stroke-width="3" d="M318 168L322 300M344 168V300M370 168L366 300"/><path stroke="#4b5d61" stroke-width="9" d="M294 192H394M300 274H388"/><ellipse cx="344" cy="168" rx="52" ry="11" fill="#173439"/><ellipse cx="336" cy="168" rx="30" ry="5" fill="#e9a15f" opacity=".5"/></g>
      <ellipse cy="424" rx="250" ry="22" fill="#05090a" opacity=".7"/>
      <path fill="#2a1b11" d="M-96 340H92L104 428Q0 446-108 428Z"/><path fill="#3f2a1a" d="M-96 340Q0 326 92 340Q0 356-96 340Z"/><path fill="none" stroke="#14100c" stroke-width="3" d="M-62 350L-68 432M-20 352V436M26 352L30 436M66 348L74 430"/><path fill="none" stroke="#4b5d61" stroke-width="10" d="M-101 384Q0 400 99 384"/>
      <g transform="translate(-181.600 62.600) scale(4.600)"><path fill="url(#iron)" d="M1 32H17V29H62V36.5C53 37 45.5 40 44.5 46.5C45 51 48 53 54 54V61H16V54C22 53 25.5 51 26 46.5C24 41 9 41.5 1 32Z"/><path fill="none" stroke="#ffb765" stroke-width=".7" d="M1 32H17V29H62"/><path fill="none" stroke="#e39d5c" stroke-opacity=".5" stroke-width=".5" d="M1 32C9 41.5 24 41 26 46.5M62 36.500C53 37 45.500 40 44.500 46.500"/></g>
      <path class="bar" fill="url(#hot)" d="M-64 183Q-70 190-62 196H168V185H20L-10 182Z"/><path fill="none" stroke="#31444a" stroke-width="6" stroke-linecap="round" d="M150 187L186 186C204 186 214 196 226 212L262 262M150 195L184 197C200 198 206 206 214 220L240 274"/>
      <g transform="translate(-14 184)"><circle class="flash" r="150" fill="url(#flash)"/><g class="burst" fill="none" stroke-linecap="round">${burst}</g></g>
      <g class="hammer"><path fill="#6d4528" d="M10 128L248 92Q262 92 262 102T250 114L10 146Z"/><path fill="#a06b3f" d="M10 128L248 92Q258 92 261 98L10 134Z"/><path fill="#36494f" d="M-40 102L8 96 14 176-34 182-40 176Z"/><path fill="#7f9294" d="M-40 102L8 96 9 105-40 111Z"/><path fill="#ffb765" d="M-34 182L14 176 13.500 169-36 175Z"/></g>
    </svg>`;
    return frame.firstElementChild;
  }

  window.__smidviScene = forge;

  // A quiet print behind the sign-in form, also when motion is disabled.
  function print(scene) {
    const door = document.querySelector(".door");
    if (door && !door.querySelector(".forge")) door.prepend(scene || forge());
  }
  // The form can arrive before or after the opening ends, and again after signing out.
  window.__smidviPrint = function () {
    if (document.getElementById("boot")?.hidden !== false) print();
  };

  function accelerated() {
    try {
      const gl = document.createElement("canvas").getContext("webgl2", {failIfMajorPerformanceCaveat: true});
      if (!gl) return false;
      const info = gl.getExtension("WEBGL_debug_renderer_info");
      const renderer = gl.getParameter(info ? info.UNMASKED_RENDERER_WEBGL : gl.RENDERER);
      gl.getExtension("WEBGL_lose_context")?.loseContext();
      return !/swiftshader|llvmpipe|softpipe|software|basic render/i.test(renderer);
    } catch { return false; }
  }

  window.__smidviAwaken = function ({boot, mode, hold, onReveal, onEnd}) {
    const full = mode === "full";
    if (!Element.prototype.animate || (full && !accelerated())) return null;
    const mark = boot.querySelector(".boot-mark");
    const motions = [];
    let scene, timer, started, ready = false, stopped = false, leaving = false;
    function move(node, frames, duration, delay = 0, easing = "cubic-bezier(.2,.72,.24,1)") {
      motions.push(node.animate(frames, {duration, delay, easing, fill:"both"}));
    }
    function play() {
      started = performance.now();
      if (!full) {
        move(mark, [{opacity:.65, transform:"translateY(4px)"}, {opacity:1, transform:"none"}], 210);
        return;
      }
      // Reserve the long opening at the start, even on a reload during the opening.
      try { localStorage.setItem("smidvi_boot_full", Date.now()); } catch {}
      scene = forge();
      boot.prepend(scene);
      boot.classList.add("show");
      move(scene, [{opacity:0},{opacity:1}], 600);
      const layer = name => scene.querySelectorAll("." + name);
      const all = (name, ...how) => layer(name).forEach(node => move(node, ...how));
      // The bellows wake the fire, then two blows: the first brings the mark, the second the name.
      const first = 620, second = 1280;
      all("flames", [{transform:"scaleY(.25)"},{transform:"scaleY(1.12)",offset:.22},{transform:"scaleY(.94)",offset:.45},{transform:"scaleY(1.08)",offset:.7},{transform:"none"}], 2900, 0, "ease-in-out");
      all("blaze", [{opacity:.25},{opacity:1,offset:.25},{opacity:.82,offset:.5},{opacity:1}], 2900, 0, "ease-in-out");
      all("aurora", [{transform:"translateX(-26px)"},{transform:"none"}], 3200, 0, "linear");
      all("embers", [{transform:"translateY(70px)",opacity:0},{transform:"translateY(20px)",opacity:1,offset:.5},{transform:"none",opacity:.9}], 3000, 0, "linear");
      all("hammer", [
        {transform:"rotate(34deg)",easing:"cubic-bezier(.6,0,.9,.5)"},
        {transform:"rotate(40deg)",offset:.18,easing:"cubic-bezier(.7,0,1,.6)"},
        {transform:"none",offset:first/1900,easing:"cubic-bezier(.1,.7,.4,1)"},
        {transform:"rotate(37deg)",offset:.53,easing:"cubic-bezier(.7,0,1,.6)"},
        {transform:"none",offset:second/1900,easing:"cubic-bezier(.1,.7,.4,1)"},
        {transform:"rotate(7deg)",offset:.8,easing:"ease-in"},
        {transform:"none"}], 1900, 0, "linear");
      all("burst", [
        {opacity:0,transform:"scale(.15)",offset:0},{opacity:0,transform:"scale(.15)",offset:first/2100},{opacity:1,transform:"scale(.3)",offset:first/2100+.005},
        {opacity:0,transform:"scale(1.35) translateY(16px)",offset:.55},{opacity:0,transform:"scale(.15)",offset:.56},{opacity:0,transform:"scale(.15)",offset:second/2100},
        {opacity:1,transform:"scale(.3)",offset:second/2100+.005},{opacity:1,transform:"none",offset:1}], 2100, 0, "linear");
      all("flash", [
        {opacity:0,offset:0},{opacity:0,offset:first/2100},{opacity:1,offset:first/2100+.01},{opacity:.1,offset:.5},{opacity:.1,offset:second/2100},{opacity:1,offset:second/2100+.01},{opacity:.45,offset:1}], 2100, 0, "linear");
      move(mark, [{opacity:0,transform:"translateY(14px) scale(.82)"},{opacity:1,transform:"translateY(-3px) scale(1.05)",offset:.45},{opacity:1,transform:"none"}], 460, first);
      // The name is hot from the blow and cools to its own colour.
      move(boot.querySelector(".boot-name"), [{opacity:0,color:"#ffb04f",transform:"translateY(8px)"},{opacity:1,color:"#ffdf9e",transform:"none",offset:.2},{opacity:1,color:"#f3ecde",transform:"none"}], 900, second, "ease-out");
    }
    function rest() {
      stopped = true;
      clearTimeout(timer);
      motions.splice(0).forEach(m => m.cancel());
      scene?.remove();
      if (leaving && scene) print(scene);
      scene = null;
      boot.classList.remove("show");
      removeEventListener("pointerdown", skip, true);
      removeEventListener("keydown", skip, true);
      document.removeEventListener("visibilitychange", hide);
    }
    function leave() {
      if (leaving) return;
      leaving = true;
      clearTimeout(timer);
      onReveal();
      boot.classList.add("out");
      if (stopped || document.hidden) { rest(); onEnd(); return; }
      setTimeout(() => { rest(); onEnd(); }, 210);
    }
    function skip(event) {
      if (leaving) return;
      if (event?.type === "keydown") event.preventDefault();
      if (ready) leave();
      else rest();
    }
    function hide() { if (document.hidden) skip(); }
    function begin() {
      try { play(); } catch { rest(); }
    }
    addEventListener("pointerdown", skip, true);
    addEventListener("keydown", skip, true);
    document.addEventListener("visibilitychange", hide);
    // A saved desktop connection will navigate to the web app, which owns its own opening.
    if (!hold) begin();
    return {rest, finish(immediate) {
      ready = true;
      if (immediate || stopped || document.hidden) { rest(); leave(); return; }
      if (hold) begin();
      const left = started + (full ? 2650 : 160) - performance.now();
      if (stopped || left <= 0) leave();
      else timer = setTimeout(leave, left);
    }};
  };
})();
