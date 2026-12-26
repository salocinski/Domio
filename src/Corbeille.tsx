import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { useI18n, type Cle } from "./i18n";

/** Émis après une suppression faite dans l'interface : propose de l'annuler (DOM-119). */
const SUPPRESSION = "domio:suppression";
export const signalerSuppression = () => window.dispatchEvent(new Event(SUPPRESSION));

type Entree = {
  id: string;
  genre: string;
  titre: string | null;
  detail: string | null;
  supprimeLe: string;
};

function useLibelle() {
  const { t } = useI18n();
  return (e: Entree) => {
    const titre = e.genre === "info" ? t(`pi.r.${e.titre}` as Cle) : (e.titre ?? t("hi.sansTitre"));
    return [t(`cb.genre.${e.genre}` as Cle), titre, e.detail].filter(Boolean).join(" · ");
  };
}

/** « Annuler » la dernière suppression : restaure l'entrée la plus récente de la corbeille. */
export function AnnulerSuppression({ onRestaure }: { onRestaure: () => void }) {
  const { t, langue } = useI18n();
  const libelle = useLibelle();
  const [derniere, setDerniere] = useState<Entree | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    const proposer = () => {
      setMessage(null);
      setErreur(null);
      invoke<Entree[]>("corbeille_lister", { langue })
        .then((l) => setDerniere(l[0] ?? null))
        .catch((e) => setErreur(String(e)));
    };
    window.addEventListener(SUPPRESSION, proposer);
    return () => window.removeEventListener(SUPPRESSION, proposer);
  }, [langue]);

  const annuler = (id: string) =>
    invoke("corbeille_restaurer", { id })
      .then(() => {
        setDerniere(null);
        setErreur(null);
        setMessage(t("cb.restauree"));
        onRestaure();
      })
      .catch((e) => setErreur(String(e)));

  return (
    <>
      <div role="status">
        {derniere ? (
          <div className="actions">
            <span>{t("cb.supprime", { element: libelle(derniere) })}</span>
            <button
              type="button"
              className="btn-primaire"
              onClick={() => void annuler(derniere.id)}
            >
              {t("cb.annuler")}
            </button>
            <button type="button" onClick={() => setDerniere(null)}>
              {t("cb.fermer")}
            </button>
          </div>
        ) : (
          message
        )}
      </div>
      {erreur && <p role="alert">{erreur}</p>}
    </>
  );
}

/** Corbeille des réglages : restauration et vidage (seule suppression définitive). */
export default function Corbeille() {
  const { t, langue } = useI18n();
  const libelle = useLibelle();
  const [liste, setListe] = useState<Entree[]>([]);
  const [aVider, setAVider] = useState(false);
  const [message, setMessage] = useState("");
  const [erreur, setErreur] = useState<string | null>(null);

  const charger = useCallback(
    () =>
      invoke<Entree[]>("corbeille_lister", { langue })
        .then((l) => setListe(Array.isArray(l) ? l : []))
        .catch((e) => setErreur(String(e))),
    [langue],
  );
  useEffect(() => {
    void charger();
  }, [charger]);

  const agir = (commande: string, args: Record<string, unknown>, succes: string) =>
    invoke(commande, args)
      .then(() => {
        setErreur(null);
        setAVider(false);
        setMessage(succes);
        return charger();
      })
      .catch((e) => setErreur(String(e)));

  return (
    <section className="ecran" aria-labelledby="titre-corbeille">
      <h2 id="titre-corbeille">{t("cb.titre")}</h2>
      <p>{t("cb.aide")}</p>
      <p role="status">{message}</p>
      {liste.length === 0 && <p>{t("cb.vide")}</p>}
      <ul>
        {liste.map((e) => (
          <li key={e.id}>
            {libelle(e)} ({t("cb.le", { date: new Date(e.supprimeLe).toLocaleDateString(langue) })}){" "}
            <button
              type="button"
              aria-label={t("cb.restaurerTitre", { element: libelle(e) })}
              onClick={() => void agir("corbeille_restaurer", { id: e.id }, t("cb.restauree"))}
            >
              {t("cb.restaurer")}
            </button>
          </li>
        ))}
      </ul>
      {liste.length > 0 && (
        <div className="actions">
          {aVider ? (
            <>
              <button
                type="button"
                className="btn-danger"
                onClick={() => void agir("corbeille_vider", {}, t("cb.videe"))}
              >
                {t("cb.confirmerVider")}
              </button>
              <button type="button" autoFocus onClick={() => setAVider(false)}>
                {t("pr.annuler")}
              </button>
            </>
          ) : (
            <button type="button" className="btn-danger" onClick={() => setAVider(true)}>
              {t("cb.vider")}
            </button>
          )}
        </div>
      )}
      {erreur && <p role="alert">{erreur}</p>}
    </section>
  );
}
