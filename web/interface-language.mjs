export const interfaceLanguages = [
  ["fr", "Français"], ["en", "English"], ["es", "Español"], ["pt", "Português"],
  ["ru", "Русский"], ["zh-Hans", "简体中文"], ["ja", "日本語"], ["ar", "العربية"],
];

export function resolveLanguage(preference, preferred = globalThis.navigator?.languages || []) {
  const choices = preference && preference !== "system" ? [preference, ...preferred] : preferred;
  for (const choice of choices) {
    const primary = String(choice).toLowerCase().split(/[-_]/)[0];
    if (primary === "zh") return "zh-Hans";
    if (interfaceLanguages.some(([code]) => code === primary)) return primary;
  }
  return "en";
}

export let interfaceLocale = "fr";
let catalog, loading, revision = 0;

export function t(key, ...values) {
  const template = catalog?.[key]?.localizations?.[interfaceLocale]?.stringUnit?.value ?? key;
  if (!values.length) return template;
  let index = 0;
  return template.replace(/%(?:(\d+)\$)?@/g, (_, position) => String(values[position ? Number(position) - 1 : index++]));
}

export async function setInterfaceLanguage(preference, preferred, load = async () => {
  const response = await fetch(new URL("./Localizable.xcstrings", import.meta.url));
  if (!response.ok) throw new Error("catalog");
  return (await response.json()).strings;
}) {
  const request = ++revision;
  let locale = resolveLanguage(preference, preferred);
  if (locale !== "fr" && !catalog) {
    loading ??= load().then(strings => { catalog = strings; }).finally(() => { loading = undefined; });
    try { await loading; } catch { locale = "fr"; }
  }
  if (request !== revision) return false;
  interfaceLocale = locale;
  if (globalThis.document) {
    document.documentElement.lang = locale;
    document.documentElement.dir = locale === "ar" ? "rtl" : "ltr";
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
