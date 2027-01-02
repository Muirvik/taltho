// Before the first paint: theme, language, and which startup show to play.
(function () {
  var root = document.documentElement;
  var saved = function (name) { try { return localStorage.getItem(name) || ""; } catch (e) { return ""; } };
  root.dataset.theme = saved("theme");
  // The local wizard can pass an explicit choice on this navigation only.
  var picked = window.__SMIDVI_DESKTOP__ && /(?:^#|&)desktop_lang=(nl|en|de|fr|es)(?:&|$)/.exec(location.hash);
  if (picked) {
    var rest = location.hash.slice(1).split("&").filter(function (x) { return !x.startsWith("desktop_lang="); });
    history.replaceState(null, "", location.pathname + location.search + (rest.length ? "#" + rest.join("&") : ""));
    window.__SMIDVI_DESKTOP_LANG__ = picked[1];
    try { localStorage.setItem("language", picked[1]); } catch (e) {}
  }
  var lang = saved("language") || window.__SMIDVI_DESKTOP_LANG__ || "en";
  if (lang === "system") lang = navigator.language || "en";
  lang = lang.toLowerCase().split(/[-_]/)[0];
  root.lang = ["nl","de","fr","es"].includes(lang) ? lang : "en";

  // Match browser chrome to the explicit theme, even if the OS uses the other one.
  function tint() {
    var choice = root.dataset.theme;
    document.querySelectorAll('meta[name="theme-color"]').forEach(function (meta) {
      var dark = choice === "dark" || (choice !== "light" && meta.media.includes("dark"));
      meta.content = dark ? "#091113" : "#dbe3e2";
    });
  }
  tint();
  new MutationObserver(tint).observe(root, { attributes: true, attributeFilter: ["data-theme"] });

  // The big show plays at most once every four hours, the short one in between, and none for who wants calm.
  var calm = saved("motion.boot") === "off" || window.matchMedia && matchMedia("(prefers-reduced-motion: reduce)").matches;
  var ago = Date.now() - Number(saved("smidvi_boot_full"));
  root.dataset.boot = calm ? "still" : ago >= 0 && ago < 4 * 3600 * 1000 ? "short" : "full";
})();
