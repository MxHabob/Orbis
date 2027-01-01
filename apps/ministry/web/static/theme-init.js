(function () {
  try {
    var root = document.documentElement;
    var readPref = function (key) {
      var raw = localStorage.getItem(key);
      if (!raw) return null;
      if (raw.charAt(0) === "{") {
        var parsed = JSON.parse(raw);
        return parsed && typeof parsed.value === "string" ? parsed.value : null;
      }
      return raw;
    };

    var mode = readPref("orbis:v2:device:appearance:theme") || "system";
    var isDark =
      mode === "dark" ||
      (mode === "system" &&
        window.matchMedia &&
        window.matchMedia("(prefers-color-scheme: dark)").matches);
    root.classList.toggle("dark", isDark);

    var pack = readPref("orbis:v2:device:appearance:theme_pack");
    if (pack && pack !== "orbis-modern" && /^[a-z0-9-]+$/.test(pack)) {
      root.dataset.theme = pack;
      var currentScript = document.currentScript;
      var base = "";
      if (currentScript && currentScript.src) {
        base = currentScript.src.replace(/\/theme-init\.js(?:\?.*)?$/, "");
      }
      var link = document.createElement("link");
      link.id = "orbis-theme-pack";
      link.rel = "stylesheet";
      link.href = base + "/themes/" + pack + ".css";
      document.head.appendChild(link);
    }
  } catch (_) {}
})();
