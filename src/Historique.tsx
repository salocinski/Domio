import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { useI18n } from "./i18n";
import SuiviIntervention from "./SuiviIntervention";

type Realisation = {
  id: string;
  occurrenceId: string | null;
  propriete: string;
  titre: string | null;
  realiseeLe: string;
  dureeMin: number | null;
  coutCents: number | null;
  commentaire: string | null;
};

/** Historique des réalisations avec leurs photos et commentaires, consultables hors connexion (DOM-040). */
export default function Historique() {
  const { t, langue } = useI18n();
  const [liste, setListe] = useState<Realisation[]>([]);
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    invoke<Realisation[]>("historique_lister", { langue })
      .then((l) => setListe(Array.isArray(l) ? l : []))
      .catch((e) => setErreur(String(e)));
  }, [langue]);

  if (liste.length === 0 && !erreur) return null;
  return (
    <section aria-labelledby="titre-historique">
      <h2 id="titre-historique">{t("hi.titre")}</h2>
      <ul>
        {liste.map((r) => (
          <li key={r.id}>
            <strong>{r.titre ?? t("hi.sansTitre")}</strong> ({r.propriete}) {"· "}
            {r.realiseeLe}
            {r.dureeMin !== null && ` · ${t("hi.duree", { min: String(r.dureeMin) })}`}
            {r.coutCents !== null &&
              ` · ${(r.coutCents / 100).toLocaleString(langue, { style: "currency", currency: "EUR" })}`}
            {r.commentaire && <p style={{ whiteSpace: "pre-wrap" }}>{r.commentaire}</p>}
            {r.occurrenceId && <SuiviIntervention occurrenceId={r.occurrenceId} lectureSeule />}
          </li>
        ))}
      </ul>
      {erreur && <p role="alert">{erreur}</p>}
    </section>
  );
}
