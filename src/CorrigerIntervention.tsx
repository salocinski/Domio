import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState, type FormEvent } from "react";
import { centimes } from "./dollars";
import { signalerSuppression } from "./Corbeille";
import { useI18n } from "./i18n";
import SuiviIntervention from "./SuiviIntervention";

type Realisee = {
  id: string;
  occurrenceId: string | null;
  titre: string | null;
  realiseeLe: string;
  dureeMin: number | null;
  coutCents: number | null;
  commentaire: string | null;
};

/** Correction ou suppression d'une intervention réalisée (DOM-118) ; validation de fond côté Rust. */
export default function CorrigerIntervention({
  r,
  onModifie,
  onSupprime,
}: {
  r: Realisee;
  onModifie: () => void;
  onSupprime: () => void;
}) {
  const { t } = useI18n();
  const [mode, setMode] = useState<"modifier" | "supprimer" | null>(null);
  const [date, setDate] = useState("");
  const [duree, setDuree] = useState("");
  const [cout, setCout] = useState("");
  const [commentaire, setCommentaire] = useState("");
  const [erreur, setErreur] = useState<string | null>(null);
  const modifier = useRef<HTMLButtonElement>(null);
  const supprimer = useRef<HTMLButtonElement>(null);
  const retour = useRef<typeof modifier | null>(null);

  // Le focus revient sur le bouton qui a ouvert le panneau.
  useEffect(() => {
    if (mode === null) retour.current?.current?.focus();
  }, [mode]);

  const nom = { titre: r.titre ?? t("hi.sansTitre"), date: r.realiseeLe };
  const fermer = () => {
    setErreur(null);
    setMode(null);
  };

  const ouvrirModification = () => {
    setDate(r.realiseeLe.slice(0, 10));
    setDuree(r.dureeMin === null ? "" : String(r.dureeMin));
    setCout(r.coutCents === null ? "" : (r.coutCents / 100).toFixed(2));
    setCommentaire(r.commentaire ?? "");
    setErreur(null);
    retour.current = modifier;
    setMode("modifier");
  };

  const enregistrer = (e: FormEvent) => {
    e.preventDefault();
    const saisie = {
      realiseeLe: date,
      dureeMin: duree.trim() === "" ? null : Number(duree),
      coutCents: centimes(cout),
      commentaire: commentaire.trim() || null,
    };
    if ([saisie.dureeMin, saisie.coutCents].some((n) => n !== null && !Number.isInteger(n))) {
      setErreur(t("iv.saisieInvalide"));
      return;
    }
    invoke("realisation_modifier", { id: r.id, saisie })
      .then(() => {
        fermer();
        onModifie();
      })
      .catch((err) => setErreur(String(err)));
  };

  const confirmer = () =>
    invoke("realisation_supprimer", { id: r.id })
      .then(() => {
        signalerSuppression();
        onSupprime();
      })
      .catch((err) => setErreur(String(err)));

  const d = new Date();
  const aujourdhui = new Date(d.getTime() - d.getTimezoneOffset() * 60000)
    .toISOString()
    .slice(0, 10);

  return (
    <>
      <div className="actions">
        <button
          ref={modifier}
          type="button"
          aria-label={t("hi.modifierTitre", nom)}
          aria-expanded={mode === "modifier"}
          onClick={ouvrirModification}
        >
          {t("pr.modifier")}
        </button>
        <button
          ref={supprimer}
          type="button"
          aria-label={t("hi.supprimerTitre", nom)}
          aria-expanded={mode === "supprimer"}
          onClick={() => {
            setErreur(null);
            retour.current = supprimer;
            setMode("supprimer");
          }}
        >
          {t("pr.supprimer")}
        </button>
      </div>
      {mode === "modifier" && (
        <form
          className="formulaire-inline"
          onSubmit={enregistrer}
          aria-label={t("hi.modifierTitre", nom)}
        >
          <label>
            {t("iv.date")}{" "}
            <input
              type="date"
              required
              autoFocus
              value={date}
              max={aujourdhui}
              onChange={(e) => setDate(e.target.value)}
            />
          </label>
          <label>
            {t("iv.duree")}{" "}
            <input inputMode="numeric" value={duree} onChange={(e) => setDuree(e.target.value)} />
          </label>
          <label>
            {t("iv.cout")}{" "}
            <input inputMode="decimal" value={cout} onChange={(e) => setCout(e.target.value)} />
          </label>
          <label>
            {t("ajm.commentaire")}
            <textarea
              maxLength={2000}
              value={commentaire}
              onChange={(e) => setCommentaire(e.target.value)}
            />
          </label>
          <div className="actions">
            <button type="submit" className="btn-primaire">
              {t("pr.enregistrer")}
            </button>
            <button type="button" onClick={fermer}>
              {t("pr.annuler")}
            </button>
          </div>
        </form>
      )}
      {mode === "supprimer" && (
        <div
          role="alertdialog"
          className="panneau"
          aria-label={t("hi.confirmerTitre", nom)}
          aria-describedby={`suppr-${r.id}`}
          onKeyDown={(e) => e.key === "Escape" && fermer()}
        >
          <p id={`suppr-${r.id}`}>{t("hi.confirmerTexte")}</p>
          <div className="actions">
            <button type="button" className="btn-danger" onClick={() => void confirmer()}>
              {t("hi.confirmer")}
            </button>
            <button type="button" autoFocus onClick={fermer}>
              {t("pr.annuler")}
            </button>
          </div>
        </div>
      )}
      {erreur && <p role="alert">{erreur}</p>}
      {r.occurrenceId && (
        <SuiviIntervention occurrenceId={r.occurrenceId} lectureSeule={mode !== "modifier"} />
      )}
    </>
  );
}
