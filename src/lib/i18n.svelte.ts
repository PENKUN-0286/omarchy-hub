// Interface language. Japanese is the source language: the Japanese text itself is the key,
// and `locales/en.ts` maps it to English. A key with no English entry shows the Japanese text.
import { en } from './locales/en';

export type Lang = 'ja' | 'en';
const STORE = 'omarchy-hub.lang';

function initial(): Lang {
  try {
    // `?lang=en` overrides the saved choice (used for screenshots and the browser-only dev mock).
    const q = new URLSearchParams(location.search).get('lang');
    if (q === 'ja' || q === 'en') return q;
  } catch { /* no location (tests) */ }
  try {
    const saved = localStorage.getItem(STORE);
    if (saved === 'ja' || saved === 'en') return saved;
  } catch { /* no storage (tests) */ }
  const nav = typeof navigator !== 'undefined' ? navigator.language : 'ja';
  return nav.toLowerCase().startsWith('ja') ? 'ja' : 'en';
}

class I18n {
  lang = $state<Lang>(initial());
  set(l: Lang) {
    this.lang = l;
    try { localStorage.setItem(STORE, l); } catch { /* ignore */ }
  }
}
export const i18n = new I18n();

/** Translate `key` (Japanese source text). `{name}` placeholders are filled from `params`. */
export function t(key: string, params?: Record<string, string | number>): string {
  let s = i18n.lang === 'en' ? (en[key] ?? key) : key;
  if (params) for (const [k, v] of Object.entries(params)) s = s.replaceAll(`{${k}}`, String(v));
  return s;
}
