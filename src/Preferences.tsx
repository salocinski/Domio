import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import { useI18n } from "./i18n";
import {
  CADENCES,
  enregistrerPreferences,
  heureValide,
  lirePreferences,
  typesActifs,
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
    // Aucun type actif : plus rien à envoyer, la tâche est supprimée aussi.
    const types = typesActifs(nouvelles);
    const action =
      nouvelles.consentement && types
        ? invoke("notification_planifier", {
            cadence: nouvelles.cadence,
            heure: nouvelles.heure,
            types,
            jour: nouvelles.jour,
          })
        : invoke("notification_deplanifier");
    action.then(() => setEchecPlanif(false)).catch(() => setEchecPlanif(true));
  }

  return (
    <section className="ecran" aria-labelledby="titre-preferences">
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
              {t(`pref.${c}`)}
            </option>
          ))}
        </select>
      </label>
      {p.cadence !== "quotidienne" && (
        <label>
          {t("pref.jour")}
          <select value={p.jour} onChange={(e) => maj({ jour: Number(e.currentTarget.value) })}>
            {(
              ["pref.j1", "pref.j2", "pref.j3", "pref.j4", "pref.j5", "pref.j6", "pref.j7"] as const
            ).map((cle, i) => (
              <option key={cle} value={i + 1}>
                {t(cle)}
              </option>
            ))}
          </select>
        </label>
      )}
      <label>
        {t("pref.heure")}
        <input
          type="time"
          required
          value={p.heure}
          onChange={(e) => maj({ heure: e.currentTarget.value })}
        />
      </label>
      <fieldset>
        <legend>{t("pref.types")}</legend>
        <label>
          <input
            type="checkbox"
            checked={p.retards}
            onChange={(e) => maj({ retards: e.currentTarget.checked })}
          />
          {t("pref.retards")}
        </label>
        <label>
          <input
            type="checkbox"
            checked={p.aVenir}
            onChange={(e) => maj({ aVenir: e.currentTarget.checked })}
          />
          {t("pref.aVenir")}
        </label>
      </fieldset>
      {echec && <p role="alert">{t("pref.echec")}</p>}
      {echecPlanif && <p role="alert">{t("pref.echecPlanif")}</p>}
    </section>
  );
}
