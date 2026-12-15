// Select the build by engine capabilities: an old Android TV WebView gets the compatible one.
(function () {
  var status = document.getElementById("boot-status");
  var retry = document.getElementById("boot-retry");
  // The page of the applications is on the site: the packages do not carry it.
  var downloads = status.querySelector('a[href$="applications.html"]');
  status.querySelector("p").textContent = "Chargement…";
  downloads.hidden = true;
  retry.hidden = true;
  retry.onclick = function (event) {
    event.preventDefault();
    location.reload();
  };
  window.fluxBootFailed = function () {
    if (!status.parentNode) return;
    status.querySelector("p").textContent = "Dock IPTV n’a pas pu démarrer dans ce navigateur.";
    downloads.hidden = false;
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
