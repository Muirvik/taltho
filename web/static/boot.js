// The startup screen: runs the show from awaken.js, shows trouble, and opens the app when it is ready.
// The desktop start page uses an exact copy of this file.
(function () {
  var root = document.documentElement;
  var boot = document.getElementById("boot");
  if (!boot) return;
  var brand = window.__SMIDVI_BRAND__;
  var t = function (nl, en) { return window.smidviText(root.lang,nl,en || nl); };
  var get = function (id) { return document.getElementById(id); };
  var status = get("boot-status"), errorBox = get("boot-error"), retry = get("boot-retry");
  var finished = false, failed = false, again = null, slow = null;

  get("boot-name").firstElementChild.textContent = brand.name;
  boot.style.setProperty("--brand", brand.color);
  retry.textContent = t("Opnieuw proberen", "Try again");
  setStatus("Opstarten...", "Starting...");

  var mode = root.dataset.boot;
  var show = mode === "still" || document.hidden || !window.__smidviAwaken ? null : window.__smidviAwaken({
    boot: boot, mode: mode, hold: !!window.__SMIDVI_START_PAGE__, onReveal: open, onEnd: close
  });

  if (!show) root.dataset.boot = mode = "still";
  // A silent connection must not keep the loading screen up indefinitely.
  var timeout;
  function watch(ms) {
    clearTimeout(timeout);
    timeout = setTimeout(function () {
      fail("Geen antwoord van de server. Controleer je verbinding.",
           "The server did not respond. Check your connection.");
    }, 15000);
    clearTimeout(slow);
    slow = setTimeout(function () {
      if (finished || failed) return;
      boot.dataset.slow = "1";
      setStatus("Het laden duurt iets langer dan normaal...", "Loading is taking a bit longer than usual...");
    }, ms);
  }

  function setStatus(nl, en) {
    if (!finished && !failed) status.textContent = t(nl, en);
  }

  function trouble(on) {
    failed = on;
    if (on) boot.dataset.state = "error"; else delete boot.dataset.state;
    errorBox.hidden = !on;
    status.hidden = on;
  }

  function fail(nl, en, onRetry) {
    if (finished) return;
    if (typeof en === "function") { onRetry = en; en = nl; }
    clearTimeout(timeout);
    trouble(true);
    get("boot-error-text").textContent = t(nl, en);
    again = onRetry;
    if (show) show.rest();
  }

  function open() {
    root.dataset.appReady = mode === "full" ? "entering" : "1";
    if (mode === "full") setTimeout(function () { root.dataset.appReady = "1"; }, 700);
  }

  function close() {
    boot.hidden = true;
    boot.setAttribute("aria-hidden", "true");
    if (window.__smidviPrint) window.__smidviPrint();
  }

  function done(immediate) {
    if (finished) return;
    trouble(false);
    finished = true;
    clearTimeout(slow);
    clearTimeout(timeout);
    if (show) return show.finish(immediate === true);
    open();
    close();
  }

  retry.addEventListener("click", function () {
    if (!again) return location.reload();
    trouble(false);
    setStatus("Opnieuw verbinden...", "Reconnecting...");
    boot.dataset.slow = "1";
    watch(5000);
    try { again(); } catch (e) { location.reload(); }
  });

  watch(mode === "full" ? 3400 : 2400);
  window.__smidviBoot = { status: setStatus, fail: fail, done: done, isFinished: function () { return finished; } };
})();
