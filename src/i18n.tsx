import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";

export const LANGUES = ["fr", "en"] as const;
export type Langue = (typeof LANGUES)[number];

// Textes de l'interface uniquement. Le contenu métier (catalogue) vit en base dans les tables
// *_traduction ; les notes et documents de l'utilisateur ne sont jamais traduits (voir `choisir`).
const fr = {
  "app.sousTitre": "Entretien résidentiel",
  "langue.libelle": "Langue",
  "tg.titre": "Notifications Telegram",
  "tg.jeton": "Jeton du bot",
  "tg.jetonEnregistre": "Jeton enregistré (laisser vide pour le garder)",
  "tg.code": "Code de liaison :",
  "tg.codeAide": "(à envoyer au bot dans Telegram)",
  "tg.verifier": "Vérifier le bot",
  "tg.tester": "Tester l'envoi",
  "tg.liee": "Bot {bot} vérifié, conversation liée.",
  "tg.aLier":
    "Bot {bot} vérifié. Envoyez le code {code} au bot dans Telegram, puis relancez la vérification.",
  "tg.testEnvoye": "Message de test envoyé. Vérifiez Telegram.",
  "pref.titre": "Préférences de notification",
  "pref.consentement": "Autoriser l'envoi de messages Telegram",
  "pref.cadence": "Cadence",
  "pref.quotidienne": "Quotidienne",
  "pref.hebdomadaire": "Hebdomadaire",
  "pref.heure": "Heure d'envoi",
  "pref.echec": "Préférences non enregistrées : stockage indisponible.",
} as const;

export type Cle = keyof typeof fr;

const en: Record<Cle, string> = {
  "app.sousTitre": "Home maintenance",
  "langue.libelle": "Language",
  "tg.titre": "Telegram notifications",
  "tg.jeton": "Bot token",
  "tg.jetonEnregistre": "Token saved (leave empty to keep it)",
  "tg.code": "Link code:",
  "tg.codeAide": "(send it to the bot in Telegram)",
  "tg.verifier": "Check the bot",
  "tg.tester": "Send a test",
  "tg.liee": "Bot {bot} verified, conversation linked.",
  "tg.aLier": "Bot {bot} verified. Send the code {code} to the bot in Telegram, then check again.",
  "tg.testEnvoye": "Test message sent. Check Telegram.",
  "pref.titre": "Notification preferences",
  "pref.consentement": "Allow sending Telegram messages",
  "pref.cadence": "Frequency",
  "pref.quotidienne": "Daily",
  "pref.hebdomadaire": "Weekly",
  "pref.heure": "Send time",
  "pref.echec": "Preferences not saved: storage unavailable.",
};

const dictionnaires: Record<Langue, Record<Cle, string>> = { fr, en };

export const traduire = (langue: Langue, cle: Cle, vars: Record<string, string> = {}) =>
  dictionnaires[langue][cle].replace(/\{(\w+)\}/g, (m, k: string) => vars[k] ?? m);

/** Contenu métier : la traduction demandée, sinon l'autre langue plutôt que rien. */
export function choisir<T>(traductions: Partial<Record<Langue, T>>, langue: Langue): T | undefined {
  return traductions[langue] ?? traductions[langue === "fr" ? "en" : "fr"];
}

const CLE_STOCKAGE = "domio.langue";
const estLangue = (v: unknown): v is Langue => LANGUES.includes(v as Langue);

function langueInitiale(): Langue {
  try {
    const memorisee = localStorage.getItem(CLE_STOCKAGE);
    if (estLangue(memorisee)) return memorisee;
  } catch {
    // stockage indisponible : on retombe sur la langue du système
  }
  return navigator.language.toLowerCase().startsWith("en") ? "en" : "fr";
}

type Contexte = {
  langue: Langue;
  setLangue: (l: Langue) => void;
  t: (cle: Cle, vars?: Record<string, string>) => string;
};
const I18n = createContext<Contexte | null>(null);

export function I18nProvider({ children }: { children: ReactNode }) {
  const [langue, setLangueEtat] = useState<Langue>(langueInitiale);
  const setLangue = useCallback((l: Langue) => {
    setLangueEtat(l);
    // shortcut: localStorage faute de commande Tauri sur la table `preference` ; la migrer quand elle sera exposée.
    try {
      localStorage.setItem(CLE_STOCKAGE, l);
    } catch {
      // non persistée : la langue reste valable pour la session
    }
    document.documentElement.lang = l;
  }, []);
  const valeur = useMemo<Contexte>(
    () => ({ langue, setLangue, t: (cle, vars) => traduire(langue, cle, vars) }),
    [langue, setLangue],
  );
  return <I18n.Provider value={valeur}>{children}</I18n.Provider>;
}

export function useI18n(): Contexte {
  const c = useContext(I18n);
  if (!c) throw new Error("useI18n hors de I18nProvider");
  return c;
}
