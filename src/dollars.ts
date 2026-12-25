/** Montant en cents affiché en dollars canadiens, symbole « $ » (DOM-110). */
export const dollars = (cents: number, langue: string) =>
  (cents / 100).toLocaleString(langue, {
    style: "currency",
    currency: "CAD",
    currencyDisplay: "narrowSymbol",
  });
