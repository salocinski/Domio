import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState, type FormEvent } from "react";
import Icone from "./Icone";
import { useI18n } from "./i18n";

const UNITES = ["jour", "semaine", "mois", "annee"] as const;
const SAISONS = ["printemps", "ete", "automne", "hiver"] as const;

type Categorie = { id: string; libelle: string };

/** Création d'une tâche personnelle de la propriété affichée (DOM-115) ; la validation de fond reste côté Rust. */
export default function AjoutTache({
  proprieteId,
  onAjout,
}: {
  proprieteId: string;
  onAjout: () => void;
}) {
  const { t, langue } = useI18n();
  const [ouvert, setOuvert] = useState(false);
  const [categories, setCategories] = useState<Categorie[]>([]);
  const [categorieId, setCategorieId] = useState("");
  const [titre, setTitre] = useState("");
  const [frequence, setFrequence] = useState("1");
  const [unite, setUnite] = useState<string>("mois");
  const [saison, setSaison] = useState("");
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    if (!ouvert) return;
    invoke<Categorie[]>("categories_lister", { langue })
      .then((l) => {
        setCategories(l);
        setCategorieId((cur) => cur || (l[0]?.id ?? ""));
      })
      .catch((e) => setErreur(String(e)));
  }, [ouvert, langue]);

  if (!ouvert)
    return (
      <button type="button" className="btn-secondaire" onClick={() => setOuvert(true)}>
        <Icone nom="plus" />
        {t("tp.ajouter")}
      </button>
    );

  const fermer = () => {
    setOuvert(false);
    setErreur(null);
  };
  const envoyer = (e: FormEvent) => {
    e.preventDefault();
    const saisie = {
      proprieteId,
      titre,
      categorieId,
      frequenceValeur: Number(frequence),
      frequenceUnite: unite,
      saison: saison || null,
    };
    invoke("tache_perso_creer", { saisie })
      .then(() => {
        fermer();
        setTitre("");
        onAjout();
      })
      .catch((err) => setErreur(String(err)));
  };

  return (
    <form className="formulaire-inline" onSubmit={envoyer} aria-label={t("tp.titreFormulaire")}>
      <label>
        {t("tp.nom")}{" "}
        <input
          required
          autoFocus
          maxLength={200}
          value={titre}
          onChange={(e) => setTitre(e.target.value)}
        />
      </label>{" "}
      <label>
        {t("pl.categorie")}{" "}
        <select required value={categorieId} onChange={(e) => setCategorieId(e.target.value)}>
          {categories.map((c) => (
            <option key={c.id} value={c.id}>
              {c.libelle}
            </option>
          ))}
        </select>
      </label>{" "}
      <label>
        {t("tp.tousLes")}{" "}
        <input
          type="number"
          required
          min={1}
          max={999}
          step={1}
          value={frequence}
          onChange={(e) => setFrequence(e.target.value)}
        />
      </label>{" "}
      <label>
        {t("tp.unite")}{" "}
        <select value={unite} onChange={(e) => setUnite(e.target.value)}>
          {UNITES.map((u) => (
            <option key={u} value={u}>
              {t(`tp.u.${u}`)}
            </option>
          ))}
        </select>
      </label>{" "}
      <label>
        {t("tp.saison")}{" "}
        <select value={saison} onChange={(e) => setSaison(e.target.value)}>
          <option value="">{t("tp.toutesSaisons")}</option>
          {SAISONS.map((s) => (
            <option key={s} value={s}>
              {t(`pl.s.${s}`)}
            </option>
          ))}
        </select>
      </label>
      <p>{t("tp.aide")}</p>
      <div className="actions">
        <button type="submit" className="btn-primaire">
          <Icone nom="check" />
          {t("iv.enregistrer")}
        </button>
        <button type="button" onClick={fermer}>
          {t("iv.annuler")}
        </button>
      </div>
      {erreur && <span role="alert">{erreur}</span>}
    </form>
  );
}
