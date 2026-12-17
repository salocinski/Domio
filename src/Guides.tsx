import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { useI18n } from "./i18n";
import NiveauCompetence, { type Competence, type Recours } from "./NiveauCompetence";
import PictoGuide from "./PictoGuide";

// Aligné sur src-tauri/src/guide.rs.
export type Guide = {
  id: string;
  titre: string;
  description: string | null;
  objectif: string | null;
  materiel: string | null;
  dureeMinutes: number | null;
  competence: Competence;
  recours: Recours;
  etapes: string[];
  precautions: string;
  erreursFrequentes: string;
  recoursCriteres: string | null;
};

const SAISONS = ["printemps", "ete", "automne", "hiver"] as const;
type Saison = (typeof SAISONS)[number];
type Resume = { id: string; titre: string; categorie: string; saison: Saison | null };

/** Fiche guide : rubriques fixes, précautions et erreurs fréquentes toujours présentes. */
export function FicheGuide({ guide }: { guide: Guide }) {
  const { t } = useI18n();
  const texte = (v: string | null | undefined) => (v && v.trim() ? v : t("gd.nonRenseigne"));
  return (
    <article aria-label={guide.titre}>
      <h3>{guide.titre}</h3>
      {guide.description && <p>{guide.description}</p>}
      <p>
        <strong>{t("gd.objectif")}</strong> : {texte(guide.objectif)}
      </p>
      <p>
        <strong>{t("gd.materiel")}</strong> : {texte(guide.materiel)}
      </p>
      <p>
        <strong>{t("gd.duree")}</strong> :{" "}
        {guide.dureeMinutes
          ? t("gd.minutes", { n: String(guide.dureeMinutes) })
          : t("gd.nonRenseigne")}
      </p>
      <NiveauCompetence
        competence={guide.competence}
        recours={guide.recours}
        criteres={guide.recoursCriteres}
      />
      <h4>{t("gd.etapes")}</h4>
      <ol>
        {guide.etapes.map((e, i) => (
          <li key={i}>{e}</li>
        ))}
      </ol>
      <h4>{t("gd.precautions")}</h4>
      <p>{texte(guide.precautions)}</p>
      <h4>{t("gd.erreurs")}</h4>
      <p>{texte(guide.erreursFrequentes)}</p>
    </article>
  );
}

export default function Guides() {
  const { t, langue } = useI18n();
  const [liste, setListe] = useState<Resume[]>([]);
  const [choix, setChoix] = useState("");
  const [guide, setGuide] = useState<Guide | null>(null);
  const [erreur, setErreur] = useState("");
  const [saison, setSaison] = useState<Saison | "">("");

  useEffect(() => {
    invoke<Resume[]>("guide_lister", { langue })
      .then(setListe)
      .catch((e) => setErreur(String(e)));
  }, [langue]);

  useEffect(() => {
    if (!choix) return;
    invoke<Guide>("guide_lire", { id: choix, langue })
      .then((g) => {
        setGuide(g);
        setErreur("");
      })
      .catch((e) => setErreur(String(e)));
  }, [choix, langue]);

  return (
    <section className="ecran" aria-label={t("gd.titre")}>
      <h2>{t("gd.titre")}</h2>
      {liste.length === 0 ? (
        <p>{t("gd.vide")}</p>
      ) : (
        <>
          <div className="guides-saisons" role="group" aria-label={t("pl.saisons")}>
            {(["", ...SAISONS] as const).map((s) => (
              <button
                key={s}
                type="button"
                aria-pressed={saison === s}
                onClick={() => setSaison(s)}
              >
                {s ? t(`pl.s.${s}` as const) : t("pl.toutes")}
              </button>
            ))}
          </div>
          <ul className="guides-grille" aria-label={t("gd.choisir")}>
            {liste
              .filter((g) => !saison || g.saison === saison)
              .map((g) => (
                <li key={g.id}>
                  <button
                    type="button"
                    className="guide-carte"
                    data-saison={g.saison ?? "toute"}
                    aria-pressed={choix === g.id}
                    onClick={() => setChoix(g.id)}
                  >
                    <span className="guide-cadre">
                      <PictoGuide categorie={g.categorie} />
                    </span>
                    <span className="guide-titre">{g.titre}</span>
                    <span className="guide-saison">
                      {g.saison ? t(`pl.s.${g.saison}` as const) : t("gd.toutAn")}
                    </span>
                  </button>
                </li>
              ))}
          </ul>
        </>
      )}
      {erreur && <p role="alert">{erreur}</p>}
      {choix && guide && guide.id === choix && <FicheGuide guide={guide} />}
    </section>
  );
}
