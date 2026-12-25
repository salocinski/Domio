import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import Icone from "./Icone";
import { useI18n } from "./i18n";

type Resume = { joursDepuis: number | null; cadenceJours: number; rappelDu: boolean };
type Progression = { fait: number; total: number };
type Apercu = {
  creeLe: string;
  appVersion: string;
  compteurs: Record<string, number>;
  photos: number;
};

const CADENCES = [0, 7, 14, 30];

export default function Sauvegarde() {
  const { t } = useI18n();
  const [etat, setEtat] = useState<Resume | null>(null);
  const [progression, setProgression] = useState<Progression | null>(null);
  const [apercu, setApercu] = useState<Apercu | null>(null);
  const [message, setMessage] = useState<{ ok: boolean; texte: string } | null>(null);

  const charger = useCallback(
    () =>
      invoke<Resume>("sauvegarde_etat")
        .then(setEtat)
        .catch(() => setEtat(null)),
    [],
  );
  useEffect(() => {
    void charger();
  }, [charger]);

  // Une opération longue : on interroge l'avancement réel (octets traités) tant qu'elle dure.
  async function suivre(operation: () => Promise<void>) {
    let fini = false;
    setMessage(null);
    setProgression({ fait: 0, total: 0 });
    const minuteur = setInterval(() => {
      invoke<Progression>("sauvegarde_progression")
        .then((p) => !fini && setProgression(p))
        .catch(() => undefined);
    }, 250);
    try {
      await operation();
    } catch (e) {
      setMessage({ ok: false, texte: String(e) });
    } finally {
      fini = true;
      clearInterval(minuteur);
      setProgression(null);
    }
  }

  const exporter = () =>
    suivre(async () => {
      const fichier = await invoke<string | null>("sauvegarde_exporter");
      setMessage({
        ok: true,
        texte: fichier ? t("sv.exporte", { fichier }) : t("sv.exportAnnule"),
      });
      await charger();
    });

  const choisir = () =>
    suivre(async () => {
      setApercu(await invoke<Apercu | null>("restauration_choisir"));
    });

  const confirmer = () =>
    suivre(async () => {
      const securite = await invoke<string>("restauration_confirmer");
      setApercu(null);
      setMessage({ ok: true, texte: t("sv.restaure", { fichier: securite }) });
      await charger();
    });

  const abandonner = async () => {
    await invoke("restauration_abandonner");
    setApercu(null);
  };

  const changerCadence = async (jours: number) => {
    try {
      await invoke("sauvegarde_cadence", { jours });
      await charger();
    } catch (e) {
      setMessage({ ok: false, texte: String(e) });
    }
  };

  const plusTard = async () => {
    await invoke("sauvegarde_reporter");
    await charger();
  };

  const occupe = progression !== null;
  const pourcent = progression && progression.total > 0 ? progression.fait : 0;

  return (
    <section className="ecran" aria-labelledby="titre-sauvegarde">
      <h2 id="titre-sauvegarde">{t("sv.titre")}</h2>
      {etat?.rappelDu && !occupe && (
        <p role="status">
          {t("sv.rappel")}{" "}
          <button className="btn-primaire" onClick={exporter}>
            {t("sv.exporterMaintenant")}
          </button>{" "}
          <button onClick={plusTard}>{t("sv.plusTard")}</button>
        </p>
      )}
      <p>
        {etat?.joursDepuis == null
          ? t("sv.jamais")
          : t("sv.derniere", { n: String(etat.joursDepuis) })}
      </p>
      <div className="formulaire-inline">
        <label>
          {t("sv.cadence")}
          <select
            value={etat?.cadenceJours ?? 0}
            disabled={occupe}
            onChange={(e) => void changerCadence(Number(e.currentTarget.value))}
          >
            {CADENCES.map((j) => (
              <option key={j} value={j}>
                {j === 0 ? t("sv.jamaisRappel") : t("sv.tousLes", { n: String(j) })}
              </option>
            ))}
          </select>
        </label>
        <div className="actions">
          <button className="btn-primaire" onClick={exporter} disabled={occupe || apercu !== null}>
            <Icone nom="telecharger" />
            {t("sv.exporter")}
          </button>
          <button onClick={choisir} disabled={occupe || apercu !== null}>
            <Icone nom="restaurer" />
            {t("sv.restaurer")}
          </button>
        </div>
      </div>
      {occupe && (
        <div className="actions">
          <progress
            aria-label={t("sv.progression")}
            value={pourcent}
            max={progression.total > 0 ? progression.total : undefined}
          />
          <button onClick={() => void invoke("sauvegarde_annuler")}>{t("sv.annuler")}</button>
        </div>
      )}
      {apercu && !occupe && (
        <div className="panneau" role="group" aria-label={t("sv.restaurer")}>
          <p>
            {t("sv.apercu", {
              date: apercu.creeLe,
              version: apercu.appVersion,
              p: String(apercu.compteurs.propriete ?? 0),
              r: String(apercu.compteurs.realisation ?? 0),
              ph: String(apercu.photos),
            })}
          </p>
          <p role="alert">{t("sv.avertissement")}</p>
          <div className="actions">
            <button className="btn-danger" onClick={confirmer}>
              {t("sv.confirmer")}
            </button>
            <button onClick={abandonner}>{t("sv.annuler")}</button>
          </div>
        </div>
      )}
      {message && <p role={message.ok ? "status" : "alert"}>{message.texte}</p>}
    </section>
  );
}
