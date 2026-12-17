import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import Icone from "./Icone";
import { useI18n } from "./i18n";
import { INTERVENTION_DEMARREE } from "./Interventions";

/** Démarre l'intervention d'une occurrence planifiée (DOM-038) ; la validation de fond reste côté Rust. */
export default function DemarrerIntervention({ o }: { o: { id: string; titre: string } }) {
  const { t } = useI18n();
  const [erreur, setErreur] = useState<string | null>(null);
  return (
    <>
      <button
        className="btn-primaire"
        aria-label={t("iv.demarrerTitre", { titre: o.titre })}
        onClick={() =>
          void invoke("intervention_demarrer", { occurrenceId: o.id })
            .then(() => {
              setErreur(null);
              window.dispatchEvent(new Event(INTERVENTION_DEMARREE));
            })
            .catch((e) => setErreur(String(e)))
        }
      >
        <Icone nom="jouer" />
        {t("iv.demarrer")}
      </button>
      {erreur && <span role="alert">{erreur}</span>}
    </>
  );
}
