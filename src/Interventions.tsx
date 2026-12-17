import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { useI18n } from "./i18n";
import SuiviIntervention from "./SuiviIntervention";
import TerminerIntervention from "./TerminerIntervention";

type Intervention = {
  id: string;
  occurrenceId: string;
  propriete: string;
  titre: string;
  statut: "en_cours" | "interrompue";
  instructions: string | null;
  materiel: string | null;
  securite: string | null;
};

/** Événement émis par le planificateur quand une intervention vient d'être démarrée. */
export const INTERVENTION_DEMARREE = "domio:intervention";

/** Interventions ouvertes : instructions de la fiche consultables, interruption et reprise (DOM-038). */
export default function Interventions() {
  const { t, langue } = useI18n();
  const [liste, setListe] = useState<Intervention[]>([]);
  const [erreur, setErreur] = useState<string | null>(null);

  const charger = useCallback(() => {
    invoke<Intervention[]>("intervention_lister", { langue })
      .then((l) => setListe(Array.isArray(l) ? l : []))
      .catch((e) => setErreur(String(e)));
  }, [langue]);

  useEffect(() => {
    charger();
    window.addEventListener(INTERVENTION_DEMARREE, charger);
    return () => window.removeEventListener(INTERVENTION_DEMARREE, charger);
  }, [charger]);

  const basculer = (commande: "intervention_interrompre" | "intervention_reprendre", id: string) =>
    invoke(commande, { id })
      .then(() => {
        setErreur(null);
        charger();
      })
      .catch((e) => setErreur(String(e)));

  if (liste.length === 0 && !erreur) return null;
  return (
    <section className="ecran" aria-labelledby="titre-interventions">
      <h2 id="titre-interventions">{t("iv.titre")}</h2>
      <ul>
        {liste.map((i) => (
          <li key={i.id}>
            <strong>{i.titre}</strong> ({i.propriete}) {"· "}
            {t(i.statut === "en_cours" ? "iv.enCours" : "iv.interrompue")}{" "}
            <button
              className="btn-primaire"
              aria-label={t(i.statut === "en_cours" ? "iv.interrompreTitre" : "iv.reprendreTitre", {
                titre: i.titre,
              })}
              onClick={() =>
                void basculer(
                  i.statut === "en_cours" ? "intervention_interrompre" : "intervention_reprendre",
                  i.id,
                )
              }
            >
              {t(i.statut === "en_cours" ? "iv.interrompre" : "iv.reprendre")}
            </button>
            <TerminerIntervention id={i.id} titre={i.titre} onFin={charger} />
            <SuiviIntervention occurrenceId={i.occurrenceId} />
            {i.statut === "en_cours" && (
              <div>
                {i.securite && (
                  <p>
                    <strong>{t("iv.securite")}</strong> {i.securite}
                  </p>
                )}
                {i.materiel && (
                  <p>
                    <strong>{t("iv.materiel")}</strong> {i.materiel}
                  </p>
                )}
                <h3>{t("iv.instructions")}</h3>
                <p className="pre-ligne">{i.instructions ?? t("iv.aucuneInstruction")}</p>
              </div>
            )}
          </li>
        ))}
      </ul>
      {erreur && <p role="alert">{erreur}</p>}
    </section>
  );
}
