import { createPortal } from "react-dom";
import { dollars } from "./dollars";
import { useI18n } from "./i18n";

export type LigneCarnet = {
  id: string;
  titre: string | null;
  realiseeLe: string;
  dureeMin: number | null;
  coutCents: number | null;
  commentaire: string | null;
};

/** Carnet d'entretien d'une propriété, visible seulement à l'impression (DOM-108). */
export default function CarnetImprime({
  propriete,
  lignes,
  filtres,
}: {
  propriete: string;
  lignes: LigneCarnet[];
  filtres: string[];
}) {
  const { t, langue } = useI18n();
  return createPortal(
    <div className="impression">
      <h1>{t("hi.carnet")}</h1>
      <h2>{propriete}</h2>
      {filtres.length > 0 && <p>{[t("hi.extrait"), ...filtres].join(" · ")}</p>}
      <table>
        <thead>
          <tr>
            <th scope="col">{t("hi.date")}</th>
            <th scope="col">{t("hi.tache")}</th>
            <th scope="col" className="nombre">
              {t("hi.dureeColonne")}
            </th>
            <th scope="col" className="nombre">
              {t("hi.cout")}
            </th>
            <th scope="col">{t("hi.commentaires")}</th>
          </tr>
        </thead>
        <tbody>
          {lignes.map((r) => (
            <tr key={r.id}>
              <td>{r.realiseeLe}</td>
              <td>{r.titre ?? t("hi.sansTitre")}</td>
              <td className="nombre">
                {r.dureeMin === null ? "—" : t("hi.duree", { min: String(r.dureeMin) })}
              </td>
              <td className="nombre">
                {r.coutCents === null ? "—" : dollars(r.coutCents, langue)}
              </td>
              <td className="pre-ligne">{r.commentaire}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>,
    document.body,
  );
}
