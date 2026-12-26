/** Montant en cents affiché en dollars canadiens, symbole « $ » (DOM-110). */
export const dollars = (cents: number, langue: string) =>
  (cents / 100).toLocaleString(langue, {
    style: "currency",
    currency: "CAD",
    currencyDisplay: "narrowSymbol",
  });

/** Montant saisi (virgule ou point) vers des centimes ; vide = absent, invalide = NaN. */
export const centimes = (s: string) =>
  s.trim() === "" ? null : Math.round(Number(s.replace(",", ".")) * 100);
