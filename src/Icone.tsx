/**
 * Icônes minimalistes du kit graphique : traits arrondis, épaisseur homogène, couleur héritée.
 * Décoratives (aria-hidden) : le libellé du bouton ou du message porte toujours le sens.
 */
export type NomIcone =
  | "plus"
  | "check"
  | "crayon"
  | "corbeille"
  | "telecharger"
  | "restaurer"
  | "jouer"
  | "calendrier"
  | "feuille";

const TRACES: Record<NomIcone, string[]> = {
  plus: ["M12 5v14", "M5 12h14"],
  check: ["M5 12.5l4.5 4.5L19 7"],
  crayon: ["M4 20l4.5-1 10-10-3.5-3.5-10 10L4 20z", "M13.5 6.5L17 10"],
  corbeille: ["M4 7h16", "M9 7V4h6v3", "M6 7l1 13h10l1-13", "M10 11v6", "M14 11v6"],
  telecharger: ["M12 4v11", "M7.5 10.5L12 15l4.5-4.5", "M5 19h14"],
  restaurer: ["M12 15V4", "M7.5 8.5L12 4l4.5 4.5", "M5 19h14"],
  jouer: ["M8 5l11 7-11 7z"],
  calendrier: ["M4 7h16v13H4z", "M4 11h16", "M8 4v4", "M16 4v4"],
  feuille: ["M5 19c0-8 5-13 14-14 0 9-5 14-13 14", "M5 19c3-5 6-8 10-10"],
};

export default function Icone({ nom, className }: { nom: NomIcone; className?: string }) {
  return (
    <svg
      className={className ? `icone ${className}` : "icone"}
      viewBox="0 0 24 24"
      width="1.1em"
      height="1.1em"
      aria-hidden="true"
      focusable="false"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      {TRACES[nom].map((d) => (
        <path key={d} d={d} />
      ))}
    </svg>
  );
}
