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
  // The Windows application follows the drawing of the Mac one, in a sheet of its own.
  if (window.dockWindows) {
    document.documentElement.classList.add("windows-desktop");
    var windowsStyle = document.createElement("link");
    windowsStyle.rel = "stylesheet";
    windowsStyle.href = "./windows.css";
    document.head.appendChild(windowsStyle);
  }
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
  if (window.dockWindows) {
    var look = document.createElement("script");
    look.type = "module";
    look.src = "./windows-look.mjs";
    // Without its own drawings the application keeps the common ones.
    look.onload = look.onerror = function () { document.head.appendChild(script); };
    document.head.appendChild(look);
  } else document.head.appendChild(script);
}());
