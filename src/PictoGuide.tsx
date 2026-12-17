import type { ReactNode } from "react";

// shortcut: un pictogramme par catégorie (9), pas par guide ; à affiner par code de tâche si le catalogue le demande.
const TRAITS: Record<string, ReactNode> = {
  toiture_gouttieres: (
    <>
      <path d="M4 16 24 6l20 10" />
      <path d="M8 22h32v4a3 3 0 0 1-3 3H11a3 3 0 0 1-3-3z" />
      <path d="M24 33c-2.5 3-3.5 5-3.5 6.5a3.5 3.5 0 0 0 7 0c0-1.5-1-3.5-3.5-6.5z" />
    </>
  ),
  fondations_drainage: (
    <>
      <path d="M10 14v26h28V14" />
      <path d="M10 30c4-3 6 3 9 0s6 3 9 0 6 3 10 0" />
      <path d="M24 24V6m-6 6 6-6 6 6" />
    </>
  ),
  portes_fenetres: (
    <>
      <rect x="9" y="8" width="30" height="32" rx="2" />
      <path d="M24 8v32M9 24h30M9 44h30" />
    </>
  ),
  chauffage_climatisation: (
    <>
      <rect x="7" y="9" width="34" height="30" rx="4" />
      <circle cx="24" cy="24" r="9" />
      <path d="M24 24v-8M24 24l7 4M24 24l-7 4" />
    </>
  ),
  ventilation_qualite_air: (
    <>
      <circle cx="22" cy="24" r="14" />
      <circle cx="22" cy="24" r="7" />
      <path d="M36 24h8M40 20l4 4-4 4" />
    </>
  ),
  plomberie: (
    <>
      <rect x="12" y="6" width="24" height="36" rx="10" />
      <path d="M12 14h24" />
      <path d="M24 22c-3 4-4 6-4 8a4 4 0 0 0 8 0c0-2-1-4-4-8z" />
    </>
  ),
  electricite_securite: (
    <>
      <circle cx="24" cy="24" r="16" />
      <circle cx="24" cy="24" r="6" />
      <path d="M24 8v4M24 36v4M8 24h4M36 24h4" />
    </>
  ),
  exterieur_amenagement: (
    <>
      <path d="M24 42V24" />
      <path d="M24 24c-8 0-12-6-12-14 8 0 12 6 12 14zM24 30c6 0 10-5 10-12-6 0-10 5-10 12z" />
    </>
  ),
  interieur_prevention: (
    <>
      <path d="M6 22 24 8l18 14" />
      <path d="M10 20v22h28V20" />
      <path d="M19 42V30h10v12" />
    </>
  ),
};

/** Pictogramme au trait (décoratif : le titre de la carte porte le sens). */
export default function PictoGuide({ categorie }: { categorie: string }) {
  return (
    <svg className="picto" viewBox="0 0 48 48" aria-hidden="true">
      {TRAITS[categorie] ?? TRAITS.interieur_prevention}
    </svg>
  );
}
