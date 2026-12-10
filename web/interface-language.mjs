// David, 10/12 : « les langues c ptet trop, on va rester sur français anglais, le reste
// garde de coté dans le github mais vire tout ». The other 31 languages are archived in
// archives/langues-33 (tag langues-33-20261210), out of every package.
export const interfaceLanguages = [
  ["en", "English"], ["fr", "Français"],
];
// No interface language is written right to left any more; the mechanism stays for an
// archive language brought back.
export const rightToLeft = new Set();

export function resolveLanguage(preference, preferred = globalThis.navigator?.languages || []) {
  // A preference kept for a language now retired falls through to the system languages:
  // French when the system is French, English otherwise (David, 10/12).
  const choices = preference && preference !== "system" ? [preference, ...preferred] : preferred;
  for (const choice of choices) {
    const parts = String(choice).toLowerCase().split(/[-_]/);
    if (interfaceLanguages.some(([code]) => code === parts[0])) return parts[0];
  }
  return "en";
}

export let interfaceLocale = "fr";
// One small file per language (web/langues, written from web/Localizable.xcstrings by
// scripts/web-langues.py): a television only reads the language it shows.
let catalog, revision = 0;
const bundles = new Map();

export function t(key, ...values) {
  const template = catalog?.[key] ?? key;
  if (!values.length) return template;
  let index = 0;
  return template.replace(/%(?:(\d+)\$)?@/g, (_, position) => String(values[position ? Number(position) - 1 : index++]));
}

export async function setInterfaceLanguage(preference, preferred, load = async locale => {
  const response = await fetch(new URL(`./langues/${locale}.json`, import.meta.url));
  if (!response.ok) throw new Error("catalog");
  return response.json();
}) {
  const request = ++revision;
  let locale = resolveLanguage(preference, preferred), strings;
  if (locale !== "fr") {
    if (!bundles.has(locale)) bundles.set(locale, Promise.resolve().then(() => load(locale)));
    try { strings = await bundles.get(locale); } catch { bundles.delete(locale); locale = "fr"; strings = undefined; }
  }
  if (request !== revision) return false;
  interfaceLocale = locale;
  catalog = strings;
  if (globalThis.document) {
    document.documentElement.lang = locale;
    document.documentElement.dir = rightToLeft.has(locale) ? "rtl" : "ltr";
  }
  return true;
}

// Capture only the bundled HTML before any source, title or user input is rendered.
export function staticTranslations(root) {
  const bindings = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = node.textContent;
    if (!text.trim() || node.parentElement?.closest("script,style")) continue;
    const key = text.trim().replace(/\s+/g, " ");
    const start = text.match(/^\s*/)[0], end = text.match(/\s*$/)[0];
    const target = node;
    bindings.push(() => { target.textContent = start + t(key) + end; });
  }
  for (const node of root.querySelectorAll("[aria-label],[placeholder],[title]")) {
    for (const attr of ["aria-label", "placeholder", "title"]) {
      const key = node.getAttribute(attr);
      if (key) bindings.push(() => node.setAttribute(attr, t(key)));
    }
  }
  return () => { for (const apply of bindings) apply(); };
}
