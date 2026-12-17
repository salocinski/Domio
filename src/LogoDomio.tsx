/**
 * Symbole provisoire Domio (maison dans un cercle saisonnier), repris de la maquette UX/UI.
 * Les couleurs viennent des jetons officiels ; le dessin vectoriel définitif reste à valider (charte §10).
 */
export default function LogoDomio({ className }: { className?: string }) {
  return (
    <svg className={className} viewBox="0 0 32 32" aria-hidden="true" focusable="false" fill="none">
      <defs>
        <linearGradient id="domio-cycle" x1="0" y1="0" x2="1" y2="1">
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
        stroke="url(#domio-cycle)"
        strokeWidth="3.5"
        strokeLinecap="round"
        strokeDasharray="72 10"
        transform="rotate(-60 16 16)"
      />
      <path
        d="M10 17.5 16 12l6 5.5V23H10z"
        stroke="currentColor"
        strokeWidth="2"
        strokeLinejoin="round"
      />
    </svg>
  );
}
