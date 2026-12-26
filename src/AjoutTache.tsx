import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState, type FormEvent } from "react";
import Icone from "./Icone";
import { useI18n } from "./i18n";

const UNITES = ["jour", "semaine", "mois", "annee"] as const;
const SAISONS = ["printemps", "ete", "automne", "hiver"] as const;

type Categorie = { id: string; libelle: string };

export type Saisie = {
  proprieteId: string;
  titre: string;
  categorieId: string;
  frequenceValeur: number;
  frequenceUnite: string;
  saison: string | null;
};

/** Formulaire d'une tâche personnelle, création et modification ; la validation de fond reste côté Rust. */
export function FormulaireTache({
  initiale,
  nomFormulaire,
  aide,
  envoyer: enregistrer,
  onFermer: fermer,
}: {
  initiale: Saisie;
  nomFormulaire: string;
  aide: string;
  envoyer: (saisie: Saisie) => Promise<unknown>;
  onFermer: () => void;
}) {
  const { t, langue } = useI18n();
  const [categories, setCategories] = useState<Categorie[]>([]);
  const [categorieId, setCategorieId] = useState(initiale.categorieId);
  const [titre, setTitre] = useState(initiale.titre);
  const [frequence, setFrequence] = useState(String(initiale.frequenceValeur));
  const [unite, setUnite] = useState(initiale.frequenceUnite);
  const [saison, setSaison] = useState(initiale.saison ?? "");
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    invoke<Categorie[]>("categories_lister", { langue })
      .then((l) => {
        setCategories(l);
        setCategorieId((cur) => cur || (l[0]?.id ?? ""));
      })
      .catch((e) => setErreur(String(e)));
  }, [langue]);

  const envoyer = (e: FormEvent) => {
    e.preventDefault();
    enregistrer({
      proprieteId: initiale.proprieteId,
      titre,
      categorieId,
      frequenceValeur: Number(frequence),
      frequenceUnite: unite,
      saison: saison || null,
    }).catch((err) => setErreur(String(err)));
  };

  return (
    <form className="formulaire-inline" onSubmit={envoyer} aria-label={nomFormulaire}>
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
      <p>{aide}</p>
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

/** Création d'une tâche personnelle de la propriété affichée (DOM-115). */
export default function AjoutTache({
  proprieteId,
  onAjout,
}: {
  proprieteId: string;
  onAjout: () => void;
}) {
  const { t } = useI18n();
  const [ouvert, setOuvert] = useState(false);

  if (!ouvert)
    return (
      <button type="button" className="btn-secondaire" onClick={() => setOuvert(true)}>
        <Icone nom="plus" />
        {t("tp.ajouter")}
      </button>
    );

  return (
    <FormulaireTache
      initiale={{
        proprieteId,
        titre: "",
        categorieId: "",
        frequenceValeur: 1,
        frequenceUnite: "mois",
        saison: null,
      }}
      nomFormulaire={t("tp.titreFormulaire")}
      aide={t("tp.aide")}
      envoyer={(saisie) =>
        invoke("tache_perso_creer", { saisie }).then(() => {
          setOuvert(false);
          onAjout();
        })
      }
      onFermer={() => setOuvert(false)}
    />
  );
}
