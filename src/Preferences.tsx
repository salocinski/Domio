import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { useI18n } from "./i18n";
import {
  CADENCES,
  enregistrerPreferences,
  heureValide,
  lirePreferences,
  type Cadence,
} from "./prefsNotif";

export default function Preferences() {
  const { t } = useI18n();
  const [p, setP] = useState(lirePreferences);
  const [echec, setEchec] = useState(false);
  const [echecPlanif, setEchecPlanif] = useState(false);

  function maj(suite: Partial<typeof p>) {
    const nouvelles = { ...p, ...suite };
    setP(nouvelles);
    // Une heure en cours de saisie (incomplète) n'est pas enregistrée.
    if (!heureValide(nouvelles.heure)) return;
    setEchec(!enregistrerPreferences(nouvelles));
    // Tâche planifiée Windows (DOM-83) : créée avec le consentement, supprimée sans lui.
    const action = nouvelles.consentement
      ? invoke("notification_planifier", { cadence: nouvelles.cadence, heure: nouvelles.heure })
      : invoke("notification_deplanifier");
    action.then(() => setEchecPlanif(false)).catch(() => setEchecPlanif(true));
  }

  return (
    <section aria-labelledby="titre-preferences">
      <h2 id="titre-preferences">{t("pref.titre")}</h2>
      <label>
        <input
          type="checkbox"
          checked={p.consentement}
          onChange={(e) => maj({ consentement: e.currentTarget.checked })}
        />
        {t("pref.consentement")}
      </label>
      <label>
        {t("pref.cadence")}
        <select
          value={p.cadence}
          onChange={(e) => maj({ cadence: e.currentTarget.value as Cadence })}
        >
          {CADENCES.map((c) => (
            <option key={c} value={c}>
              {t(c === "quotidienne" ? "pref.quotidienne" : "pref.hebdomadaire")}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t("pref.heure")}
        <input
          type="time"
          required
          value={p.heure}
          onChange={(e) => maj({ heure: e.currentTarget.value })}
        />
      </label>
      {echec && <p role="alert">{t("pref.echec")}</p>}
      {echecPlanif && <p role="alert">{t("pref.echecPlanif")}</p>}
    </section>
  );
}
