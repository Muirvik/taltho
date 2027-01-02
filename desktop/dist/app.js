// The local start screen of the desktop app. Remote pages never get these commands.
(function () {
  const brand = (window.__SMIDVI_BRAND__ && window.__SMIDVI_BRAND__.name) || "Smidvi";
  const T = {
    nl: {
      back: "Terug naar de keuze",
      configure: "Stap 2 van 2 · Verbinding instellen",
      configureLocal: "Stap 2 van 2 · Toegang kiezen",
      addressHelp: "Controleer het adres voordat je verbinding maakt. Gebruik alleen een link die je vertrouwt.",
      localHelp: "Kies wat AI-programma’s mogen doen. Na het starten maak je je eigen account.",
      pickRights: "Kies eerst de toegang. Voor afgeschermd gebruik start je Docker en kies je Opnieuw zoeken.",
      temporary: "Je browser blokkeert opslag. Deze taal geldt tot je de pagina herlaadt.",
      removed: "Het adres is gewijzigd. Vul de koppelcode opnieuw in als die bij dit adres hoort.",
      badCode: "Controleer het adres en de acht tekens van je koppelcode.",
      localRetry: "Controleer de gekozen toegang en probeer opnieuw. Start Docker als je Afgeschermd kiest.",
      retry: "Controleer het adres en probeer opnieuw.",
      programSummary: "AI-programma’s zoeken of installeren (optioneel)",
      tagline: "Kies waar je je AI-assistenten wilt gebruiken.",
      chooseTitle: "Stap 1 van 2 · Waar staat Smidvi?",
      existingTitle: "Ik heb al een adres",
      existingLead: "Gebruik deze optie als Smidvi al draait op een server of een andere computer.",
      addressLabel: "Adres of koppellink",
      codeLabel: "Koppelcode (mag leeg blijven)",
      codeNote: "Zonder code kun je gewoon inloggen. Een koppelcode maak je op je andere apparaat bij Instellingen, Apparaat koppelen. Houd die code privé.",
      test: "Adres controleren",
      connect: "Verbinden",
      confirmLogin: "Bevestigen en openen",
      localTitle: "Op deze computer beginnen",
      localLead: "Smidvi bewaart je gegevens hier. Een AI-dienst kan je berichten verwerken.",
      networkName: "Ook voor andere apparaten in mijn thuisnetwerk",
      networkNote: "Laat dit uit als je alleen deze computer gebruikt. Zet het alleen aan op een vertrouwd thuisnetwerk.",
      rightsLegend: "Rechten voor AI-programma's",
      fullName: "Volledige rechten",
      fullNote: "AI-programma's draaien rechtstreeks op deze computer als jouw gebruiker en kunnen je lokale bestanden en programma's bedienen. Kies dit alleen voor programma's die je vertrouwt.",
      shieldedName: "Afgeschermd",
      shieldedNote: "Aanbevolen. Elke agent werkt in een aparte omgeving. Hiervoor heb je Docker nodig.",
      prepareShielded: "Afgeschermd klaarzetten",
      programsTitle: "AI-programma's op deze computer",
      rescan: "Opnieuw zoeken",
      installHelp: "Installatie-uitleg",
      copy: "Kopieer",
      copied: "Gekopieerd",
      startLocal: "{brand} hier starten",
      optionsTitle: "Opstarten en afsluiten (optioneel)",
      keepName: "In het systeemvak blijven als ik het venster sluit",
      keepNote: "Uit: sluiten stopt {brand} netjes. Aan: {brand} blijft op de achtergrond draaien.",
      autostartName: "Starten bij aanmelden",
      autostartNote: "Standaard uit. Je kunt dit later wijzigen.",
      later: "Verbinding wijzigen kan later in Instellingen in de web-app of via het systeemvakmenu.",
      testing: "Controleren...",
      connecting: "Verbinden...",
      starting: "{brand} start...",
      startingTitle: "{brand} start",
      preparingTitle: "Afgeschermd klaarzetten",
      okAddress: "Gevonden: {brand} {version}.",
      needSetup: "Maak na het verbinden je beheerdersaccount met de startlink van de installatie.",
      signedIn: "Deze {brand} is ingesteld.",
      loginRedirect: "Deze {brand} stuurt door naar het logindomein {host}. Na bevestiging mag alleen dat ene domein in dit venster openen om in te loggen.",
      fillAddress: "Plak het adres van je Smidvi, bijvoorbeeld https://smidvi.example.com.",
      lang: "English",
      saved: "Huidige keuze: {what}.",
      savedLocal: "lokaal op deze computer",
      savedExisting: "bestaande {brand}",
      retrying: "{brand} blijft het vanzelf proberen.",
    },
    en: {
      back: "Back to choices",
      configure: "Step 2 of 2 · Set up your connection",
      configureLocal: "Step 2 of 2 · Choose access",
      addressHelp: "Check the address before connecting. Only use a link you trust.",
      localHelp: "Choose what AI programs can do. Once Smidvi starts, create your account.",
      pickRights: "Choose access first. For shielded access, start Docker and select Search again.",
      temporary: "Storage is blocked. This language lasts until you reload.",
      removed: "The address changed. Enter a code again only if it belongs to this address.",
      badCode: "Check the address and the eight characters in your pairing code.",
      localRetry: "Check your access choice and try again. Start Docker if you chose Shielded.",
      retry: "Check the address and try again.",
      programSummary: "Find or install AI programs (optional)",
      tagline: "Choose where to use your AI assistants.",
      chooseTitle: "Step 1 of 2 · Where is Smidvi?",
      existingTitle: "I have an address",
      existingLead: "Choose this if Smidvi is already running on a server or another computer.",
      addressLabel: "Address or pairing link",
      codeLabel: "Pairing code (optional)",
      codeNote: "Leave this blank to sign in normally. To get a code, open Settings and choose Pair a device on your other device. Keep your code private.",
      test: "Check address",
      connect: "Connect",
      confirmLogin: "Confirm and open",
      localTitle: "Start on this computer",
      localLead: "Smidvi stores your data here. Your AI provider may process your messages.",
      networkName: "Also for other devices in my home network",
      networkNote: "Leave this off for this computer only. Turn it on only on a trusted home network.",
      rightsLegend: "Rights for AI programs",
      fullName: "Full rights",
      fullNote: "AI programs run directly on this computer as your user and can use your local files and programs. Choose this only for programs you trust.",
      shieldedName: "Shielded",
      shieldedNote: "Recommended. Each agent works in a separate environment. Requires Docker.",
      prepareShielded: "Prepare shielded mode",
      programsTitle: "AI programs on this computer",
      rescan: "Search again",
      installHelp: "Install instructions",
      copy: "Copy",
      copied: "Copied",
      startLocal: "Start {brand} here",
      optionsTitle: "Startup and closing options",
      keepName: "Stay in the system tray when I close the window",
      keepNote: "Off: closing stops {brand} cleanly. On: {brand} keeps running in the background.",
      autostartName: "Start when I sign in",
      autostartNote: "Off by default. You can change this later.",
      later: "You can change the connection later in Settings in the web app or from the tray menu.",
      testing: "Checking...",
      connecting: "Connecting...",
      starting: "Starting {brand}...",
      startingTitle: "Starting {brand}",
      preparingTitle: "Preparing shielded mode",
      okAddress: "Found: {brand} {version}.",
      needSetup: "After connecting, create your owner account using the setup link from installation.",
      signedIn: "This {brand} is already set up.",
      loginRedirect: "This {brand} redirects to the login domain {host}. After you confirm, only that single domain may open in this window to sign in.",
      fillAddress: "Paste your Smidvi address, for example https://smidvi.example.com.",
      lang: "Nederlands",
      saved: "Current choice: {what}.",
      savedLocal: "local on this computer",
      savedExisting: "existing {brand}",
      retrying: "{brand} keeps trying by itself.",
    },
  };
  let state = null;
  let choice = null;
  try { choice = localStorage.getItem("wizard.language"); } catch (e) {}
  if (!["en","nl","de","fr","es"].includes(choice)) choice = null;
  let lang = choice || "en";
  let route = "";
  let codeAddress = "";
  let pending = false;
  let info = null;
  let checked = "";
  let poll = null;
  const $ = (id) => document.getElementById(id);
  const tr = (key) => (window.smidviText(lang,T.nl[key],T.en[key]) || key).replaceAll("{brand}", brand);
  const invoke = (name, args) => window.__TAURI__.core.invoke(name, args || {});
  const showError = (id, text) => { $(id).textContent = text || ""; };

  function renderSaved() {
    const box = $("saved");
    if (!state) { box.hidden = true; return; }
    if (state.mode === "local") {
      box.textContent = tr("saved").replace("{what}", tr("savedLocal"));
      box.hidden = false;
    } else if (state.mode === "existing") {
      box.textContent = tr("saved").replace("{what}", tr("savedExisting"));
      box.hidden = false;
    } else {
      box.hidden = true;
    }
  }

  function copyText(text) {
    if (navigator.clipboard && navigator.clipboard.writeText) {
      return navigator.clipboard.writeText(text).catch(() => fallbackCopy(text));
    }
    return Promise.resolve(fallbackCopy(text));
  }
  function fallbackCopy(text) {
    const area = document.createElement("textarea");
    area.value = text;
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.appendChild(area);
    area.select();
    try { document.execCommand("copy"); } catch (e) {}
    area.remove();
  }

  function renderPrograms() {
    const ul = $("program-list");
    ul.innerHTML = "";
    for (const p of state.programs || []) {
      const li = document.createElement("li");
      li.className = p.found ? "found" : "missing";
      const line = document.createElement("div");
      line.className = "program-line";
      const name = document.createElement("span");
      name.className = "name";
      name.textContent = p.name;
      line.appendChild(name);
      if (!p.found) {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "quiet small";
        button.textContent = tr("installHelp");
        const help = document.createElement("div");
        help.className = "program-help";
        help.hidden = true;
        const hint = document.createElement("p");
        hint.textContent = window.smidviText(lang,p.hintNl,p.hintEn);
        help.appendChild(hint);
        const label = document.createElement("p");
        label.textContent = window.smidviText(lang,p.commandNl,p.commandEn);
        help.appendChild(label);
        const cmdline = document.createElement("div");
        cmdline.className = "command";
        const code = document.createElement("code");
        code.textContent = p.copyCommand;
        const copy = document.createElement("button");
        copy.type = "button";
        copy.textContent = tr("copy");
        copy.addEventListener("click", async () => {
          await copyText(p.copyCommand);
          copy.textContent = tr("copied");
          setTimeout(() => { copy.textContent = tr("copy"); }, 1500);
        });
        cmdline.appendChild(code);
        cmdline.appendChild(copy);
        help.appendChild(cmdline);
        button.addEventListener("click", () => { help.hidden = !help.hidden; });
        line.appendChild(button);
        li.appendChild(line);
        li.appendChild(help);
      } else {
        li.appendChild(line);
      }
      ul.appendChild(li);
    }
  }

  function renderConnResult() {
    if (!info) { $("test-result").textContent = ""; $("connect").textContent = tr("connect"); return; }
    if (info.needsLogin) {
      $("test-result").textContent = tr("loginRedirect").replace("{host}", info.loginHost);
      $("test-result").className = "result warn";
      $("connect").textContent = tr("confirmLogin");
    } else {
      const extra = info.setup ? tr("needSetup") : tr("signedIn");
      $("test-result").textContent = tr("okAddress").replace("{version}", info.version) + " " + extra;
      $("test-result").className = "result ok";
      $("connect").textContent = tr("connect");
    }
  }

  function render() {
    document.documentElement.lang = lang;
    document.title = brand;
    if ($("brand-title")) $("brand-title").textContent = brand;
    $("tagline").textContent = tr("tagline");
    $("lang").value = lang;
    $("lang").setAttribute("aria-label",window.smidviText(lang,"Taal","Language"));
    $("choose-title").textContent = tr(!route ? "chooseTitle" : route === "local" ? "configureLocal" : "configure");
    $("back").textContent = tr("back");
    $("back").hidden = !route;
    $("routes").hidden = !!route;
    document.querySelector(".options").hidden = !route;
    for (const id of ["existing","local"]) {
      $(id+"-panel").hidden = id !== route;
      $("route-"+id).textContent = tr(id+"Title");
      $("hint-"+id).textContent = tr(id+"Lead");
    }
    $("program-summary").textContent = tr("programSummary");
    $("existing-title").textContent = tr("existingTitle");
    $("existing-lead").textContent = tr("addressHelp");
    $("address-label").textContent = tr("addressLabel");
    $("code-label").textContent = tr("codeLabel");
    $("code-note").textContent = tr("codeNote");
    $("test").textContent = tr("test");
    $("connect").textContent = info && info.needsLogin ? tr("confirmLogin") : tr("connect");
    $("local-title").textContent = tr("localTitle");
    $("local-lead").textContent = tr("localHelp");
    $("rights-legend").textContent = tr("rightsLegend");
    $("full-name").textContent = tr("fullName");
    $("full-note").textContent = tr("fullNote");
    $("shielded-name").textContent = tr("shieldedName");
    $("shielded-note").textContent = tr("shieldedNote");
    $("network-name").textContent = tr("networkName");
    $("network-note").textContent = tr("networkNote");
    $("programs-title").textContent = tr("programsTitle");
    $("rescan").textContent = tr("rescan");
    $("prepare-shielded").textContent = tr("prepareShielded");
    $("start-local").textContent = tr("startLocal");
    $("options-title").textContent = tr("optionsTitle");
    $("keep-name").textContent = tr("keepName");
    $("keep-note").textContent = tr("keepNote");
    $("autostart-name").textContent = tr("autostartName");
    $("autostart-note").textContent = tr("autostartNote");
    $("later").textContent = tr("later");
    if (state) {
      const docker = state.docker || {};
      const missing = docker.available && !docker.image && /^Docker works, but the shielded computer image (\S+) is missing\./.exec(docker.explanationEn);
      const note = missing && lang !== "nl"
        ? window.smidviText(lang, "", "Docker works, but the shielded computer image {} is missing. Choose Prepare shielded mode to build it.").replace("{}",()=>missing[1])
        : window.smidviText(lang,docker.explanationNl,docker.explanationEn);
      $("docker-note").textContent = docker.available && docker.image ? "" : (note || "");
      const shielded = document.querySelector('input[name="rights"][value="shielded"]');
      const unavailable = !docker.available || !docker.image;
      shielded.disabled = unavailable;
      $("shielded-pick").classList.toggle("disabled", unavailable);
      // Never recommend what cannot be chosen here.
      $("shielded-note").textContent = unavailable && !(docker.available && !docker.image)
        ? tr("shieldedNote").replace(/^[^.]+\. /, "") : tr("shieldedNote");
      if (unavailable && shielded.checked) {
        shielded.checked = false;
      }
      $("shield-box").hidden = !(docker.available && !docker.image);
      if (state.startupError) {
        $("startup").textContent = state.startupError;
        $("startup").hidden = false;
      }
      renderSaved();
      renderPrograms();
      if (info) renderConnResult();
    }
  }

  async function reloadState() {
    state = await invoke("desktop_state");
    render();
  }

  function startProgress(title, text) {
    $("progress-title").textContent = title;
    $("progress-text").textContent = text || "";
    $("progress").hidden = false;
    if (poll) clearInterval(poll);
    poll = setInterval(async () => {
      try {
        const fresh = await invoke("desktop_state");
        if (fresh.progress) $("progress-text").textContent = fresh.progress;
      } catch (e) {}
    }, 350);
  }
  function stopProgress() {
    if (poll) { clearInterval(poll); poll = null; }
    $("progress").hidden = true;
  }

  async function load() {
    state = await invoke("desktop_state");
    lang = choice || state.lang || "en";
    if (choice) await invoke("wizard_language", {language:lang});
    if (state.retry || state.startupError) route = state.mode === "local" ? "local" : state.mode === "existing" ? "existing" : "";
    // Populate once. Changing language and scanning must never restore stale inputs.
    $("network").checked = !!state.network;
    $("keep").checked = !!state.keepTray;
    $("autostart").checked = !!state.autostart;
    $("address").value = state.mode === "existing" ? (state.url || "") : "";
    const docker = state.docker || {};
    if (docker.available && docker.image && state.rights !== "full") {
      document.querySelector('input[value="shielded"]').checked = true;
    }
    render();
    if (state.opening) {
      // The app goes on by itself in a moment, or comes back here with the reason.
      document.querySelectorAll(".choice, .options").forEach((e) => { e.hidden = true; });
      $("saved").hidden = true;
      if (window.__smidviBoot) {
        window.__smidviBoot.status(state.progress || tr("connecting"));
        if (poll) clearInterval(poll);
        poll = setInterval(async () => {
          try {
            const fresh = await invoke("desktop_state");
            if (fresh.progress && window.__smidviBoot) window.__smidviBoot.status(fresh.progress);
          } catch (e) {}
        }, 350);
      } else {
        startProgress(tr("connecting"), state.url || "");
      }
      setTimeout(() => location.reload(), 20000);
      return;
    }
    if (window.__smidviBoot) {
      window.__smidviBoot.done(!!(state.startupError || state.retry));
    }
    if (state.retry && state.mode === "existing") retrySaved();
  }

  // The saved Smidvi did not answer: try again until it does, or until the user
  // starts to do something here.
  function retrySaved() {
    let busy = true;
    const note = document.createElement("span");
    note.textContent = " " + tr("retrying");
    $("startup").append(note);
    const stop = () => {
      if (!busy) return;
      busy = false;
      note.remove();
      invoke("stop_retry").catch(() => {});
    };
    document.addEventListener("pointerdown", stop, { once: true });
    document.addEventListener("keydown", stop, { once: true });
    const again = async () => {
      if (!busy) return;
      try { await invoke("open_saved"); } catch (e) { if (busy) setTimeout(again, 4000); }
    };
    setTimeout(again, 4000);
  }

  function go(next) {
    if (pending) return;
    if (route === "existing") {
      $("code").value = "";
      codeAddress = "";
      info = null;
      renderConnResult();
    }
    showError("existing-error", "");
    showError("local-error", "");
    route = next;
    render();
    $(next ? next+"-title" : "choose-title").focus();
  }
  $("use-existing").onclick = () => go("existing");
  $("use-local").onclick = () => go("local");
  $("back").onclick = () => go("");
  $("lang").addEventListener("change", () => {
    choice = lang = $("lang").value;
    invoke("wizard_language", {language:lang}).catch(() => {});
    showError("local-error", "");
    showError("existing-error", "");
    try {
      localStorage.setItem("wizard.language",lang);
      $("language-warning").hidden = true;
    }
    catch (e) {
      $("language-warning").hidden = false;
      $("language-warning").textContent = tr("temporary");
    }
    render();
  });

  // Keep the selected route and permissions stable during native operations.
  function lockLocal(lock) {
    pending = lock;
    for (const id of ["back","lang","prepare-shielded","rescan","network","keep","autostart","start-local"]) {
      $(id).disabled = lock;
    }
    document.querySelector(".rights").disabled = lock;
  }

  $("rescan").addEventListener("click", async () => {
    lockLocal(true);
    showError("local-error", "");
    try { await reloadState(); } catch (e) { showError("local-error", String(e)+" "+tr("localRetry")); }
    lockLocal(false);
  });

  // A code is valid only for the exact address beside it.
  $("address").addEventListener("input", () => {
    const changed = !!$("code").value;
    info = null;
    renderConnResult();
    $("code").value = "";
    codeAddress = "";
    const [address, code] = $("address").value.trim().split("#pair=");
    if (code && /^[a-z0-9]{4}[- ]?[a-z0-9]{4}$/i.test(code)) {
      codeAddress = address.replace(/\/+$/, "");
      $("address").value = codeAddress;
      $("code").value = code;
    }
    showError("existing-error", changed && !codeAddress ? tr("removed") : "");
  });
  $("code").addEventListener("input", () => {
    codeAddress = $("address").value.trim();
    showError("existing-error", "");
  });
  async function connect(open) {
    if (pending) return;
    const address = $("address").value.trim(), code = $("code").value.trim();
    if (!address) { showError("existing-error",tr("fillAddress")); $("address").focus(); return; }
    if (address.includes("#") || (code && (codeAddress !== address || !/^[a-z0-9]{4}[- ]?[a-z0-9]{4}$/i.test(code)))) {
      showError("existing-error",tr("badCode"));
      $(address.includes("#") ? "address" : "code").focus();
      return;
    }
    showError("existing-error","");
    pending = true;
    const lock = ["address","code","test","connect","back","lang","keep","autostart"];
    lock.forEach(id => $(id).disabled = true);
    try {
      if (!open || !info || checked !== address) {
        info = null;
        $("test-result").textContent = tr("testing");
        const result = await invoke("test_connection",{address});
        if ($("address").value.trim() !== address) return;
        checked = address;
        info = result;
        renderConnResult();
        if (!open || info.needsLogin) return;
      }
      if (code !== $("code").value.trim() || (code && address !== codeAddress)) return;
      $("connect").textContent = tr("connecting");
      await invoke("choose_existing", {
        address, code, language:choice,
        keepTray:$("keep").checked, autostart:$("autostart").checked,
        allowLogin:info.needsLogin ? info.loginDomain : null,
      });
      $("code").value = "";
      codeAddress = "";
    } catch (e) {
      info = null;
      renderConnResult();
      showError("existing-error",String(e)+" "+tr("retry"));
    } finally {
      pending = false;
      lock.forEach(id => $(id).disabled = false);
    }
  }
  for (const id of ["address", "code"]) {
    $(id).addEventListener("keydown", (e) => {
      if (!e.isComposing && !e.repeat && e.key === "Enter") {
        e.preventDefault();
        if (info?.needsLogin) $("connect").focus();
        else connect(true);
      }
    });
  }
  $("test").onclick = () => connect(false);
  $("connect").onclick = () => connect(true);

  $("prepare-shielded").addEventListener("click", async () => {
    showError("local-error", "");
    lockLocal(true);
    startProgress(tr("preparingTitle"), tr("prepareShielded"));
    try {
      await invoke("prepare_shielded");
      await reloadState();
    } catch (e) {
      showError("local-error", String(e)+" "+tr("localRetry"));
    }
    stopProgress();
    lockLocal(false);
  });

  $("start-local").addEventListener("click", async () => {
    showError("local-error", "");
    const picked = document.querySelector('input[name="rights"]:checked:not(:disabled)');
    if (!picked) {
      showError("local-error",tr("pickRights"));
      const shielded = document.querySelector('input[value="shielded"]');
      (shielded.disabled ? $("rescan") : shielded).focus();
      return;
    }
    const rights = picked.value;
    lockLocal(true);
    startProgress(tr("startingTitle"), tr("starting"));
    try {
      await invoke("choose_local", { rights, language:choice, network: $("network").checked, keepTray: $("keep").checked, autostart: $("autostart").checked });
    } catch (e) {
      stopProgress();
      showError("local-error", String(e)+" "+tr("localRetry"));
      lockLocal(false);
      $("start-local").textContent = tr("startLocal");
    }
  });

  load().catch((e) => {
    if (window.__smidviBoot && !window.__smidviBoot.isFinished()) {
      window.__smidviBoot.fail(String(e), () => location.reload());
    } else {
      $("startup").textContent = String(e);
      $("startup").hidden = false;
    }
  });
  const scene = window.__smidviScene?.();
  // Zoomed in on the ship: the strip is low and wide.
  if (scene) { scene.setAttribute("viewBox", "-760 -30 1520 392"); scene.setAttribute("preserveAspectRatio", "xMidYMax slice"); $("hearth").append(scene); }
})();
