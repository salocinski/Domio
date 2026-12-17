// Préférences locales de notification (PRD v0.3, ADR 0004) : pas de compte, un seul utilisateur.
// shortcut: localStorage faute de commande Tauri sur la table `preference` (comme la langue) ; migrer quand elle sera exposée.

export const CADENCES = ["quotidienne", "hebdomadaire", "bihebdomadaire", "mensuelle"] as const;
export type Cadence = (typeof CADENCES)[number];

export type PreferencesNotif = {
  cadence: Cadence;
  /** Jour d'envoi, 1 = lundi … 7 = dimanche ; sans effet en quotidienne. */
  jour: number;
  /** Heure d'envoi locale, « HH:MM ». */
  heure: string;
  /** Consentement explicite à l'envoi Telegram ; désactivé par défaut. */
  consentement: boolean;
  /** Types de notification : désactivés, ils sont absents du récapitulatif. */
  retards: boolean;
  aVenir: boolean;
};

export const PAR_DEFAUT: PreferencesNotif = {
  cadence: "hebdomadaire",
  jour: 1,
  heure: "08:00",
  consentement: false,
  retards: true,
  aVenir: true,
};

const CLE = "domio.notifications";
const HEURE = /^([01]\d|2[0-3]):[0-5]\d$/;

export const heureValide = (h: unknown): h is string => typeof h === "string" && HEURE.test(h);

/** Valeur lue du stockage : tout champ invalide retombe sur sa valeur par défaut. */
export function normaliser(brut: unknown): PreferencesNotif {
  const o = (typeof brut === "object" && brut !== null ? brut : {}) as Record<string, unknown>;
  return {
    cadence: CADENCES.includes(o.cadence as Cadence) ? (o.cadence as Cadence) : PAR_DEFAUT.cadence,
    jour:
      Number.isInteger(o.jour) && (o.jour as number) >= 1 && (o.jour as number) <= 7
        ? (o.jour as number)
        : PAR_DEFAUT.jour,
    heure: heureValide(o.heure) ? o.heure : PAR_DEFAUT.heure,
    consentement: o.consentement === true,
    retards: o.retards !== false,
    aVenir: o.aVenir !== false,
  };
}

/** Argument `types` de la tâche planifiée ; null si aucun type n'est actif (rien à envoyer). */
export function typesActifs(p: PreferencesNotif): string | null {
  const t = [p.retards && "retards", p.aVenir && "avenir"].filter(Boolean);
  return t.length ? t.join(",") : null;
}

export function lirePreferences(): PreferencesNotif {
  try {
    return normaliser(JSON.parse(localStorage.getItem(CLE) ?? "null"));
  } catch {
    return PAR_DEFAUT;
  }
}

/** Renvoie false si l'enregistrement a échoué (stockage indisponible). */
export function enregistrerPreferences(p: PreferencesNotif): boolean {
  try {
    localStorage.setItem(CLE, JSON.stringify(normaliser(p)));
    return true;
  } catch {
    return false;
  }
}
