// Lingua dell'interfaccia: italiano sui computer configurati in italiano, inglese altrove.
// La scelta si può cambiare in Impostazioni (salvata in localStorage); al cambio l'app si ricarica.

export type Lang = "it" | "en";

const KEY = "lingua";

export function systemLang(): Lang {
  const langs = typeof navigator !== "undefined" ? [...(navigator.languages ?? []), navigator.language] : [];
  const first = (langs.find(Boolean) ?? "").toLowerCase();
  return first.startsWith("it") ? "it" : "en";
}

function initial(): Lang {
  // Nei test si forza la lingua con globalThis.__LINGUA__.
  const forced = (globalThis as { __LINGUA__?: string }).__LINGUA__;
  if (forced === "it" || forced === "en") return forced;
  try {
    const saved = localStorage.getItem(KEY);
    if (saved === "it" || saved === "en") return saved;
  } catch {
    /* localStorage non disponibile */
  }
  return systemLang();
}

let current: Lang = initial();
if (typeof document !== "undefined") document.documentElement.lang = current;

export const lang = () => current;

/** Testo nella lingua attiva: t("Salva", "Save"). */
export const t = (it: string, en: string) => (current === "it" ? it : en);

/** Nome del programma: "Gestionale Base" in italiano, "Basic Business Manager" in inglese. */
export const appName = () => "Universal Backup";

if (typeof document !== "undefined") document.title = `${appName()} BETA · by wolmuti`;

/** Imposta la lingua (null = segui il sistema) e ricarica l'interfaccia. */
export function setLang(l: Lang | null) {
  if (l) localStorage.setItem(KEY, l);
  else localStorage.removeItem(KEY);
  current = l ?? systemLang();
  location.reload();
}

export const savedLang = (): Lang | null => {
  const s = localStorage.getItem(KEY);
  return s === "it" || s === "en" ? s : null;
};

/** Locale per numeri e date. */
export const locale = () => (current === "it" ? "it-IT" : "en-GB");
