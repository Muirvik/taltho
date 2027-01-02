// Single place for the project name, brand mark, and pre-paint boot mode on the desktop start screen.
(function () {
  var root = document.documentElement;
  var brand = {
    name: "Smidvi",
    color: "#e39d5c"
  };
  window.__SMIDVI_BRAND__ = brand;
  try {
    document.title = brand.name;
  } catch (e) {}

  var lang = window.__SMIDVI_DESKTOP_LANG__ || "en";
  try { lang = localStorage.getItem("wizard.language") || lang; } catch (e) {}
  root.lang = ["en", "nl", "de", "fr", "es"].includes(lang) ? lang : "en";

  // While a saved Smidvi is being opened, the show waits here until the workspace is available.
  window.__SMIDVI_START_PAGE__ = true;
  var calm = window.matchMedia && matchMedia("(prefers-reduced-motion: reduce)").matches;
  var ago = 0;
  try { ago = Date.now() - Number(localStorage.getItem("smidvi_boot_full")); } catch (e) {}
  root.dataset.boot = calm ? "still" : ago >= 0 && ago < 4 * 3600 * 1000 ? "short" : "full";
})();
