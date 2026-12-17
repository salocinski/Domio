import { useId } from "react";

/**
 * Symbole provisoire Domio (maison dans un cercle saisonnier), repris de la maquette UX/UI.
 * Les couleurs viennent des jetons officiels ; le dessin vectoriel définitif reste à valider (charte §10).
 * Géométrie (viewBox 32, centre 16,16) : anneau r=13, ouverture centrée en haut ; maison de 12×11
 * centrée sur l'anneau (rehaussée de 0,5 : son poids visuel est dans la partie basse).
 * Même dessin que src-tauri/icons/logo-domio.svg, source des icônes de l'application.
 */
export default function LogoDomio({ className }: { className?: string }) {
  const cycle = `domio-cycle-${useId()}`; // un id par instance : plusieurs logos sur la page restent valides
  return (
    <svg className={className} viewBox="0 0 32 32" aria-hidden="true" focusable="false" fill="none">
      <defs>
        <linearGradient id={cycle} gradientUnits="userSpaceOnUse" x1="3" y1="3" x2="29" y2="29">
          <stop offset="0" stopColor="var(--domio-sage)" />
          <stop offset="0.29" stopColor="var(--domio-amber)" />
          <stop offset="0.57" stopColor="var(--domio-terracotta)" />
          <stop offset="0.8" stopColor="var(--domio-winter-blue)" />
          <stop offset="1" stopColor="var(--domio-sage)" />
        </linearGradient>
      </defs>
      <circle
        cx="16"
        cy="16"
        r="13"
        stroke={`url(#${cycle})`}
        strokeWidth="3.5"
        strokeLinecap="round"
        strokeDasharray="71.68 10"
        strokeDashoffset="15.42"
      />
      <path
        d="M10 15.5 16 10l6 5.5V21H10z"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinejoin="round"
      />
    </svg>
  );
}
