import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { useI18n } from "./i18n";
import { signalerSuppression } from "./Corbeille";

type Suivi = {
  commentaires: { id: string; texte: string; createdAt: string }[];
  photos: { id: string; nom: string; taille: number; createdAt: string }[];
};
const VIDE: Suivi = { commentaires: [], photos: [] };

/** Date locale lisible d'un horodatage UTC (AAAA-MM-JJTHH:MM:SSZ). */
const horodatage = (iso: string, langue: string) => new Date(iso).toLocaleString(langue);

/** Photos et commentaires horodatés d'une intervention (DOM-040) ; en lecture seule depuis l'historique. */
export default function SuiviIntervention({
  occurrenceId,
  lectureSeule = false,
}: {
  occurrenceId: string;
  lectureSeule?: boolean;
}) {
  const { t, langue } = useI18n();
  const [suivi, setSuivi] = useState<Suivi>(VIDE);
  const [texte, setTexte] = useState("");
  const [erreur, setErreur] = useState<string | null>(null);

  const charger = useCallback(
    () =>
      invoke<Suivi>("suivi_lire", { occurrenceId })
        .then((s) =>
          setSuivi(s && Array.isArray(s.commentaires) && Array.isArray(s.photos) ? s : VIDE),
        )
        .catch((e) => setErreur(String(e))),
    [occurrenceId],
  );
  useEffect(() => {
    void charger();
  }, [charger]);

  const [aSupprimer, setASupprimer] = useState<string | null>(null);

  const agir = (commande: string, args: Record<string, unknown>) =>
    invoke(commande, args)
      .then(() => {
        setErreur(null);
        return charger();
      })
      .catch((e) => setErreur(String(e)));

  const commenter = (e: FormEvent) => {
    e.preventDefault();
    if (!texte.trim()) return;
    void agir("suivi_commenter", { occurrenceId, texte }).then(() => setTexte(""));
  };

  const retrait = (id: string, commande: string, libelle: string) =>
    lectureSeule ? null : aSupprimer === id ? (
      <>
        {" "}
        <button
          type="button"
          className="btn-danger"
          onClick={() =>
            void agir(commande, { id }).then(() => {
              setASupprimer(null);
              signalerSuppression();
            })
          }
        >
          {t("su.confirmer")}
        </button>{" "}
        <button type="button" autoFocus onClick={() => setASupprimer(null)}>
          {t("pr.annuler")}
        </button>
      </>
    ) : (
      <>
        {" "}
        <button type="button" aria-label={libelle} onClick={() => setASupprimer(id)}>
          {t("pr.supprimer")}
        </button>
      </>
    );

  return (
    <div className="panneau" role="group" aria-label={t("su.titre")}>
      <h4>{t("su.titre")}</h4>
      {suivi.commentaires.length === 0 && suivi.photos.length === 0 && <p>{t("su.aucun")}</p>}
      <ul>
        {suivi.commentaires.map((k) => (
          <li key={k.id}>
            <time dateTime={k.createdAt}>{horodatage(k.createdAt, langue)}</time> {"· "}
            <span className="pre-ligne">{k.texte}</span>
            {retrait(
              k.id,
              "suivi_commentaire_supprimer",
              t("su.supprimerCommentaire", { date: horodatage(k.createdAt, langue) }),
            )}
          </li>
        ))}
        {suivi.photos.map((p) => (
          <li key={p.id}>
            <time dateTime={p.createdAt}>{horodatage(p.createdAt, langue)}</time> {"· "}
            {p.nom}{" "}
            <button
              aria-label={t("su.ouvrirTitre", { nom: p.nom })}
              onClick={() => void agir("suivi_photo_ouvrir", { id: p.id })}
            >
              {t("su.ouvrir")}
            </button>
            {retrait(p.id, "suivi_photo_supprimer", t("su.supprimerPhoto", { nom: p.nom }))}
          </li>
        ))}
      </ul>
      {!lectureSeule && (
        <>
          <form onSubmit={commenter} className="formulaire-inline">
            <label>
              {t("su.commentaire")}
              <textarea
                maxLength={2000}
                value={texte}
                onChange={(e) => setTexte(e.currentTarget.value)}
              />
            </label>
            <button type="submit" className="btn-primaire" disabled={!texte.trim()}>
              {t("su.commenter")}
            </button>
          </form>
          <div className="actions">
            <button onClick={() => void agir("suivi_photo_ajouter", { occurrenceId })}>
              {t("su.ajouterPhoto")}
            </button>
          </div>
        </>
      )}
      {erreur && <p role="alert">{erreur}</p>}
    </div>
  );
}
