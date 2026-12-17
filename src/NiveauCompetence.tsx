import { useI18n } from "./i18n";

// Alignés sur src-tauri/src/catalogue.rs (colonnes competence et recours de tache).
export type Competence = "debutant" | "intermediaire" | "avance";
export type Recours = "aucun" | "recommande" | "obligatoire";
export type Niveau = Competence | "pro_recommande" | "pro_obligatoire";

/** Un recours à un professionnel prime sur la compétence requise. */
export function niveauEffectif(competence: Competence, recours: Recours): Niveau {
  if (recours === "obligatoire") return "pro_obligatoire";
  if (recours === "recommande") return "pro_recommande";
  return competence;
}

/** Règle de blocage : « professionnel obligatoire » interdit le mode guidé (DOM-025). */
export const modeGuideAutorise = (niveau: Niveau) => niveau !== "pro_obligatoire";

type Props = { competence: Competence; recours: Recours; criteres?: string | null };

// Composant minimal : à intégrer dans la fiche tâche et à consulter par le mode guidé (cartes ultérieures).
export default function NiveauCompetence({ competence, recours, criteres }: Props) {
  const { t } = useI18n();
  const niveau = niveauEffectif(competence, recours);
  return (
    <section className="panneau" aria-label={t("niv.titre")}>
      <p>
        <strong>{t("niv.titre")}</strong> : {t(`niv.${niveau}`)}
      </p>
      {criteres && (
        <p>
          <strong>{t("niv.criteres")}</strong> : {criteres}
        </p>
      )}
      {!modeGuideAutorise(niveau) && <p role="alert">{t("niv.guideBloque")}</p>}
    </section>
  );
}
