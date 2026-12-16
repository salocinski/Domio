// État de l'assistant de premier lancement : étape courante et drapeau « terminé ».
// shortcut: localStorage faute de commande Tauri sur la table `preference` (comme la langue) ; migrer quand elle sera exposée.

export type EtatOnboarding = { etape: number; termine: boolean };

const CLE = "domio.onboarding";
const INITIAL: EtatOnboarding = { etape: 0, termine: false };

/** Valeur lue du stockage : tout champ invalide retombe sur le défaut, l'étape est bornée à [0, total-1]. */
export function normaliser(brut: unknown, total: number): EtatOnboarding {
  const o = (typeof brut === "object" && brut !== null ? brut : {}) as Record<string, unknown>;
  const etape = Number.isInteger(o.etape) ? (o.etape as number) : 0;
  return {
    etape: Math.min(Math.max(etape, 0), Math.max(total - 1, 0)),
    termine: o.termine === true,
  };
}

export function lireOnboarding(total: number): EtatOnboarding {
  try {
    return normaliser(JSON.parse(localStorage.getItem(CLE) ?? "null"), total);
  } catch {
    return INITIAL;
  }
}

/** Stockage indisponible : l'assistant reste utilisable pour la session, sans reprise. */
export function enregistrerOnboarding(e: EtatOnboarding): void {
  try {
    localStorage.setItem(CLE, JSON.stringify(e));
  } catch {
    // non persisté
  }
}
