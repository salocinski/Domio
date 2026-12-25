import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { dollars } from "./dollars";
import { useI18n, type Cle } from "./i18n";

export type Depense = {
  annee: string;
  proprieteId: string;
  propriete: string;
  categorie: string | null;
  totalCents: number | null;
  sansCout: number;
};

type Total = { libelle: string; cents: number | null; sansCout: number };

/** Regroupe par clé en gardant l'ordre d'arrivée ; un groupe sans aucun coût saisi reste sans total. */
export function totaliser(lignes: Depense[], cle: (d: Depense) => string, libelle = cle): Total[] {
  const groupes = new Map<string, Total>();
  lignes.forEach((d) => {
    const g = groupes.get(cle(d)) ?? { libelle: libelle(d), cents: null, sansCout: 0 };
    if (d.totalCents !== null) g.cents = (g.cents ?? 0) + d.totalCents;
    g.sansCout += d.sansCout;
    groupes.set(cle(d), g);
  });
  return [...groupes.values()];
}

/** Bilan des dépenses par année, propriété et catégorie (DOM-106). */
export default function Depenses() {
  const { t, langue } = useI18n();
  const [lignes, setLignes] = useState<Depense[]>([]);
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    invoke<Depense[]>("depenses_bilan", { langue })
      .then((l) => setLignes(Array.isArray(l) ? l : []))
      .catch((e) => setErreur(String(e)));
  }, [langue]);

  if (erreur) return <p role="alert">{erreur}</p>;
  if (lignes.length === 0) return null;

  const sansCategorie = t("dp.sansCategorie");
  const tableaux: [Cle, Total[]][] = [
    ["dp.annee", totaliser(lignes, (d) => d.annee)],
    [
      "dp.propriete",
      totaliser(
        lignes,
        (d) => d.proprieteId,
        (d) => d.propriete,
      ),
    ],
    ["dp.categorie", totaliser(lignes, (d) => d.categorie ?? sansCategorie)],
  ];
  const sansCout = lignes.reduce((n, d) => n + d.sansCout, 0);

  return (
    <div role="group" aria-label={t("dp.titre")}>
      <h3>{t("dp.titre")}</h3>
      <div className="tableaux">
        {tableaux.map(([titre, totaux]) => (
          <table key={titre}>
            <thead>
              <tr>
                <th scope="col">{t(titre)}</th>
                <th scope="col" className="nombre">
                  {t("dp.total")}
                </th>
              </tr>
            </thead>
            <tbody>
              {totaux.map((g, i) => (
                <tr key={i}>
                  <th scope="row">{g.libelle}</th>
                  <td className="nombre">{g.cents === null ? "—" : dollars(g.cents, langue)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        ))}
      </div>
      {sansCout > 0 && <p>{t("dp.sansCout", { n: String(sansCout) })}</p>}
    </div>
  );
}
