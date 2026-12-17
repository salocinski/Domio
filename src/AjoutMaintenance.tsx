import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState, type FormEvent } from "react";
import Icone from "./Icone";
import { useI18n } from "./i18n";

const deux = (n: number) => String(n).padStart(2, "0");
const aujourdhui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${deux(d.getMonth() + 1)}-${deux(d.getDate())}`;
};

/** Montant saisi en euros (virgule ou point) vers des centimes ; vide = absent, invalide = NaN. */
const centimes = (s: string) =>
  s.trim() === "" ? null : Math.round(Number(s.replace(",", ".")) * 100);

type Option = { id: string; libelle: string };

/** Saisie d'une maintenance déjà faite hors planning (DOM-101) ; la validation de fond reste côté Rust. */
export default function AjoutMaintenance({ onAjout }: { onAjout: () => void }) {
  const { t, langue } = useI18n();
  const [ouvert, setOuvert] = useState(false);
  const [proprietes, setProprietes] = useState<Option[]>([]);
  const [taches, setTaches] = useState<Option[]>([]);
  const [proprieteId, setProprieteId] = useState("");
  const [tacheId, setTacheId] = useState("");
  const [libelle, setLibelle] = useState("");
  const [date, setDate] = useState(aujourdhui);
  const [duree, setDuree] = useState("");
  const [cout, setCout] = useState("");
  const [commentaire, setCommentaire] = useState("");
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    if (!ouvert) return;
    invoke<{ id: string; nom: string }[]>("propriete_lister")
      .then((l) => {
        const v = Array.isArray(l) ? l.map((p) => ({ id: p.id, libelle: p.nom })) : [];
        setProprietes(v);
        setProprieteId((cur) => cur || (v[0]?.id ?? ""));
      })
      .catch((e) => setErreur(String(e)));
  }, [ouvert]);

  useEffect(() => {
    if (!ouvert || !proprieteId) return;
    invoke<{ id: string; titre: string }[]>("realisation_taches", { proprieteId, langue })
      .then((l) =>
        setTaches(Array.isArray(l) ? l.map((x) => ({ id: x.id, libelle: x.titre })) : []),
      )
      .catch((e) => setErreur(String(e)));
  }, [ouvert, proprieteId, langue]);

  if (!ouvert)
    return (
      <button type="button" className="btn-secondaire" onClick={() => setOuvert(true)}>
        <Icone nom="plus" />
        {t("ajm.ajouter")}
      </button>
    );

  const envoyer = (e: FormEvent) => {
    e.preventDefault();
    const saisie = {
      proprieteId,
      tacheId: tacheId || null,
      libelle: libelle.trim() === "" ? null : libelle,
      realiseeLe: date,
      dureeMin: duree.trim() === "" ? null : Number(duree),
      coutCents: centimes(cout),
      commentaire: commentaire.trim() === "" ? null : commentaire,
    };
    if ([saisie.dureeMin, saisie.coutCents].some((n) => n !== null && !Number.isInteger(n))) {
      setErreur(t("iv.saisieInvalide"));
      return;
    }
    invoke("realisation_creer", { saisie })
      .then(() => {
        setOuvert(false);
        setErreur(null);
        setTacheId("");
        setLibelle("");
        setDuree("");
        setCout("");
        setCommentaire("");
        onAjout();
      })
      .catch((err) => setErreur(String(err)));
  };

  return (
    <form className="formulaire-inline" onSubmit={envoyer} aria-label={t("ajm.titre")}>
      <label>
        {t("hi.propriete")}{" "}
        <select
          required
          value={proprieteId}
          onChange={(e) => {
            setProprieteId(e.target.value);
            setTacheId(""); // la tâche choisie peut ne pas exister pour l'autre propriété
          }}
        >
          {proprietes.map((p) => (
            <option key={p.id} value={p.id}>
              {p.libelle}
            </option>
          ))}
        </select>
      </label>{" "}
      <label>
        {t("hi.tache")}{" "}
        <select value={tacheId} onChange={(e) => setTacheId(e.target.value)}>
          <option value="">{t("ajm.aucuneTache")}</option>
          {taches.map((x) => (
            <option key={x.id} value={x.id}>
              {x.libelle}
            </option>
          ))}
        </select>
      </label>{" "}
      <label>
        {t("ajm.libelle")}{" "}
        <input
          value={libelle}
          maxLength={200}
          required={tacheId === ""}
          onChange={(e) => setLibelle(e.target.value)}
        />
      </label>{" "}
      <label>
        {t("iv.date")}{" "}
        <input
          type="date"
          required
          value={date}
          max={aujourdhui()}
          onChange={(e) => setDate(e.target.value)}
        />
      </label>{" "}
      <label>
        {t("iv.duree")}{" "}
        <input inputMode="numeric" value={duree} onChange={(e) => setDuree(e.target.value)} />
      </label>{" "}
      <label>
        {t("iv.cout")}{" "}
        <input inputMode="decimal" value={cout} onChange={(e) => setCout(e.target.value)} />
      </label>{" "}
      <label>
        {t("ajm.commentaire")}{" "}
        <textarea
          value={commentaire}
          maxLength={2000}
          onChange={(e) => setCommentaire(e.target.value)}
        />
      </label>
      <p>{t("ajm.aide")}</p>
      <div className="actions">
        <button type="submit" className="btn-primaire">
          <Icone nom="check" />
          {t("iv.enregistrer")}
        </button>
        <button type="button" onClick={() => setOuvert(false)}>
          {t("iv.annuler")}
        </button>
      </div>
      {erreur && <span role="alert">{erreur}</span>}
    </form>
  );
}
