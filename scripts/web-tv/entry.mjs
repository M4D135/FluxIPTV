import "core-js/actual/global-this.js";
import "core-js/actual/object/from-entries.js";
import "core-js/actual/object/has-own.js";
import "core-js/actual/array/at.js";
import "core-js/actual/array/flat.js";
import "core-js/actual/array/flat-map.js";
import "core-js/actual/promise/all-settled.js";
import "core-js/actual/string/match-all.js";
import "core-js/actual/string/trim-start.js";
import "@formatjs/intl-locale/polyfill.js";
import "@formatjs/intl-displaynames/polyfill.js";
import "@formatjs/intl-displaynames/locale-data/fr.js";
import "@formatjs/intl-displaynames/locale-data/en.js";
import "@formatjs/intl-displaynames/locale-data/es.js";
import "@formatjs/intl-displaynames/locale-data/pt.js";
import "@formatjs/intl-displaynames/locale-data/ru.js";
import "@formatjs/intl-displaynames/locale-data/zh-Hans.js";
import "@formatjs/intl-displaynames/locale-data/ja.js";
import "@formatjs/intl-displaynames/locale-data/ar.js";

if (!Element.prototype.replaceChildren) {
  Element.prototype.replaceChildren = function (...children) {
    this.textContent = "";
    this.append(...children);
  };
}
if (!Blob.prototype.text) {
  Blob.prototype.text = function () { return new Response(this).text(); };
}
import("../../web/start.mjs").catch(window.fluxBootFailed);
