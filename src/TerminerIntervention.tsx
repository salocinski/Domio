import { invoke } from "@tauri-apps/api/core";
import { useState, type FormEvent } from "react";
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

/** Clôture d'une intervention : date effective, durée réelle et coûts (DOM-039) ; validation de fond côté Rust. */
export default function TerminerIntervention({
  id,
  titre,
  onFin,
}: {
  id: string;
  titre: string;
  onFin: () => void;
}) {
  const { t } = useI18n();
  const [ouvert, setOuvert] = useState(false);
  const [date, setDate] = useState(aujourdhui);
  const [duree, setDuree] = useState("");
  const [cout, setCout] = useState("");
  const [erreur, setErreur] = useState<string | null>(null);

  if (!ouvert)
    return (
      <button aria-label={t("iv.terminerTitre", { titre })} onClick={() => setOuvert(true)}>
        {t("iv.terminer")}
      </button>
    );

  const envoyer = (e: FormEvent) => {
    e.preventDefault();
    const saisie = {
      realiseeLe: date,
      dureeMin: duree.trim() === "" ? null : Number(duree),
      coutCents: centimes(cout),
    };
    const nombres = [saisie.dureeMin, saisie.coutCents];
    if (nombres.some((n) => n !== null && !Number.isInteger(n))) {
      setErreur(t("iv.saisieInvalide"));
      return;
    }
    invoke("intervention_terminer", { id, saisie })
      .then(onFin)
      .catch((err) => setErreur(String(err)));
  };

  return (
    <form
      className="formulaire-inline"
      onSubmit={envoyer}
      aria-label={t("iv.terminerTitre", { titre })}
    >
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
      <div className="actions">
        <button type="submit" className="btn-primaire">
          <Icone nom="check" />
          {t("iv.enregistrer")}
        </button>
        <button type="button" onClick={() => setOuvert(false)}>
          {t("iv.annuler")}
        </button>
      </div>
      {erreur && <p role="alert">{erreur}</p>}
    </form>
  );
}
