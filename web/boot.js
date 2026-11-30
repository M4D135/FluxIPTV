// The package and the LG browser load the same URL. Select the build by engine capabilities.
(function () {
  var status = document.getElementById("boot-status");
  var retry = status.querySelector("button");
  retry.onclick = function () { location.reload(); };
  window.fluxBootFailed = function () {
    if (!status.parentNode) return;
    status.querySelector("p").textContent = "FLUX n’a pas pu démarrer dans ce navigateur.";
    status.querySelector("a").hidden = false;
    retry.hidden = false;
    retry.focus();
  };
  window.addEventListener("error", window.fluxBootFailed);
  var timer = setTimeout(window.fluxBootFailed, 20000);
  window.fluxBootReady = function () {
    clearTimeout(timer);
    window.removeEventListener("error", window.fluxBootFailed);
  };
  var script = document.createElement("script");
  if (!window.CSS || !CSS.supports("height", "100dvh")) {
    var style = document.createElement("link");
    style.rel = "stylesheet";
    style.href = "./tv-compat.css";
    document.head.appendChild(style);
  }
  if (typeof Object.hasOwn === "function" && typeof Intl.DisplayNames === "function" &&
      typeof Array.prototype.at === "function" && typeof Element.prototype.replaceChildren === "function") {
    script.type = "module";
    script.src = "./start.mjs";
  } else {
    script.src = "./tv-compat.js";
  }
  script.onerror = window.fluxBootFailed;
  document.head.appendChild(script);
}());
