import { useI18n } from "./i18n";

export type Filtres = { categorie: string; niveau: string }; // "" = toutes

export const AUCUN_FILTRE: Filtres = { categorie: "", niveau: "" };
export const NIVEAUX = ["obligatoire", "recommandee", "facultative"] as const;

type Filtrable = { categorieId: string; categorie: string; niveau: string };

/** Occurrences correspondant à la catégorie et à la priorité (niveau) choisies ; "" ne filtre pas. */
export const appliquerFiltres = <T extends Filtrable>(occ: T[], f: Filtres): T[] =>
  occ.filter(
    (o) => (!f.categorie || o.categorieId === f.categorie) && (!f.niveau || o.niveau === f.niveau),
  );

/** Catégories présentes dans les occurrences (id, libellé), sans doublon, dans l'ordre reçu. */
export const categoriesPresentes = (occ: Filtrable[]): [string, string][] => [
  ...new Map(occ.map((o) => [o.categorieId, o.categorie] as [string, string])),
];

type Props = {
  proprietes: { id: string; nom: string }[];
  proprieteId: string | null;
  onPropriete: (id: string) => void;
  occ: Filtrable[];
  filtres: Filtres;
  onChange: (f: Filtres) => void;
};

/** Filtres du planificateur : propriété, catégorie et priorité (DOM-032), appliqués avant les vues. */
export default function FiltresPlanificateur({
  proprietes,
  proprieteId,
  onPropriete,
  occ,
  filtres,
  onChange,
}: Props) {
  const { t } = useI18n();
  return (
    <div className="groupe-filtres" role="group" aria-label={t("pl.filtres")}>
      <label>
        {t("tb.propriete")}{" "}
        <select value={proprieteId ?? ""} onChange={(e) => onPropriete(e.target.value)}>
          {proprietes.map((p) => (
            <option key={p.id} value={p.id}>
              {p.nom}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t("pl.categorie")}{" "}
        <select
          value={filtres.categorie}
          onChange={(e) => onChange({ ...filtres, categorie: e.target.value })}
        >
          <option value="">{t("pl.toutes")}</option>
          {categoriesPresentes(occ).map(([id, libelle]) => (
            <option key={id} value={id}>
              {libelle}
            </option>
          ))}
        </select>
      </label>
      <label>
        {t("pl.priorite")}{" "}
        <select
          value={filtres.niveau}
          onChange={(e) => onChange({ ...filtres, niveau: e.target.value })}
        >
          <option value="">{t("pl.toutes")}</option>
          {NIVEAUX.map((n) => (
            <option key={n} value={n}>
              {t(`pl.niveau.${n}` as "pl.niveau.obligatoire")}
            </option>
          ))}
        </select>
      </label>
    </div>
  );
}
