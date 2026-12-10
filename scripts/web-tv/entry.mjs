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
// David, 10/12 : « on va rester sur français anglais » — the displayed-names data
// follows the two interface languages; the others are archived in archives/langues-33.
import "@formatjs/intl-displaynames/polyfill.js";
import "@formatjs/intl-displaynames/locale-data/fr.js";
import "@formatjs/intl-displaynames/locale-data/en.js";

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
