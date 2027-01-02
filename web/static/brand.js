// Single place for the project name and brand mark.
(function () {
  var brand = {
    name: "Smidvi",
    color: "#e39d5c",
    taglineNl: "Je eigen AI-agents, op je eigen server.",
    taglineEn: "Your own AI agents, on your own server."
  };
  window.__SMIDVI_BRAND__ = brand;
  try {
    document.title = brand.name;
  } catch (e) {}
})();
