import { invoke } from "@tauri-apps/api/core";
import { useContext, useState } from "react";
import { useI18n } from "./i18n";
import { Rafraichir } from "./EditionEcheance";

type Cible = { id: string; titre: string; statut: string };

// « reportée » n'est pas choisissable : on y arrive par « Reporter » (DOM-033).
const CHOIX = ["a_faire", "planifiee", "terminee"] as const;

/**
 * Statut d'une occurrence : à faire, planifiée, terminée (choix), reportée (affichage). La validation
 * de fond (transitions permises) reste côté Rust ; une tâche terminée quitte la liste au rafraîchissement.
 */
export default function StatutOccurrence({ o }: { o: Cible }) {
  const { t } = useI18n();
  const rafraichir = useContext(Rafraichir);
  const [erreur, setErreur] = useState<string | null>(null);

  const changer = (statut: string) =>
    invoke("occurrence_changer_statut", { id: o.id, statut })
      .then(() => {
        setErreur(null);
        rafraichir();
      })
      .catch((e) => setErreur(String(e)));

  const options = o.statut === "reportee" ? ["reportee", ...CHOIX] : CHOIX;
  return (
    <>
      <select
        className="statut"
        data-statut={o.statut}
        aria-label={t("pl.st.changer", { titre: o.titre })}
        value={o.statut}
        onChange={(e) => void changer(e.target.value)}
      >
        {options.map((s) => (
          <option key={s} value={s} disabled={s === "reportee"}>
            {t(`pl.statut.${s}` as "pl.statut.a_faire")}
          </option>
        ))}
      </select>
      {erreur && <span role="alert">{erreur}</span>}
    </>
  );
}
