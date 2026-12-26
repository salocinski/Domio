import { invoke } from "@tauri-apps/api/core";
import { type ReactNode, useEffect, useState } from "react";
import { useI18n, type Langue } from "./i18n";
import { choisirActive } from "./TableauDeBord";
import FiltresPlanificateur, {
  AUCUN_FILTRE,
  appliquerFiltres,
  type Filtres,
} from "./FiltresPlanificateur";
import EditionEcheance, { Rafraichir } from "./EditionEcheance";
import StatutOccurrence from "./StatutOccurrence";
import DemarrerIntervention from "./DemarrerIntervention";
import AjoutTache from "./AjoutTache";
import FrequenceTache from "./FrequenceTache";
import TachePerso from "./TachePerso";
import TachesMasquees, { MasquerTache } from "./TachesMasquees";

type Occurrence = {
  id: string;
  tacheId: string;
  titre: string;
  composant: string | null;
  echeance: string; // AAAA-MM-JJ
  statut: string;
  categorieId: string;
  categorie: string;
  niveau: string;
  masquable: boolean;
};
type Propriete = { id: string; nom: string; typeLogement: string };
type Vue = "liste" | "mois" | "saisons";

const VUES: Vue[] = ["liste", "mois", "saisons"];
const SAISONS = ["printemps", "ete", "automne", "hiver"] as const;
type Saison = (typeof SAISONS)[number];
const CLE_ACTIVE = "domio.proprieteActive";

/**
 * Saison météorologique de l'hémisphère nord d'un mois (1 à 12).
 * shortcut: saisons fixes (hiver = déc.-fév.), sans réglage par région ; à lier à `propriete.region` au besoin.
 */
export const saisonDuMois = (mois: number): Saison =>
  mois === 12 || mois <= 2 ? "hiver" : mois <= 5 ? "printemps" : mois <= 8 ? "ete" : "automne";

/** Regroupe par saison (échéance AAAA-MM-JJ), en gardant l'ordre reçu ; saisons sans tâche omises. */
export function grouperParSaison(occ: Occurrence[]): [Saison, Occurrence[]][] {
  return SAISONS.map((s): [Saison, Occurrence[]] => [
    s,
    occ.filter((o) => saisonDuMois(Number(o.echeance.slice(5, 7))) === s),
  ]).filter(([, l]) => l.length > 0);
}

const deux = (n: number) => String(n).padStart(2, "0");

/**
 * Semaines (lundi en premier) d'un mois : dates AAAA-MM-JJ, `null` hors du mois. `mois` va de 1 à 12.
 * shortcut: semaine commençant le lundi (norme ISO), sans réglage ; à rendre configurable si demandé.
 */
export function grilleDuMois(annee: number, mois: number): (string | null)[][] {
  const jours = new Date(Date.UTC(annee, mois, 0)).getUTCDate();
  const decalage = (new Date(Date.UTC(annee, mois - 1, 1)).getUTCDay() + 6) % 7;
  const cases: (string | null)[] = [
    ...Array<null>(decalage).fill(null),
    ...Array.from({ length: jours }, (_, i) => `${annee}-${deux(mois)}-${deux(i + 1)}`),
  ];
  while (cases.length % 7) cases.push(null);
  return Array.from({ length: cases.length / 7 }, (_, i) => cases.slice(i * 7, i * 7 + 7));
}

const aujourdhui = () => {
  const d = new Date();
  return `${d.getFullYear()}-${deux(d.getMonth() + 1)}-${deux(d.getDate())}`;
};

const formater = (langue: Langue, iso: string, opts: Intl.DateTimeFormatOptions) =>
  new Intl.DateTimeFormat(langue, { timeZone: "UTC", ...opts }).format(
    new Date(iso + "T00:00:00Z"),
  );

/** Une occurrence : point d'extension des actions de report (DOM-033) et de statut (DOM-034). */
function Entree({ o, retard, date }: { o: Occurrence; retard: boolean; date?: ReactNode }) {
  const { t } = useI18n();
  return (
    <div className="tache">
      <span>
        {date}
        <strong>{o.titre}</strong>
        {o.composant && ` (${o.composant})`}
        {retard && <span className="retard">{t("pl.enRetard")}</span>}
      </span>
      <span className="tache-actions">
        <StatutOccurrence o={o} />
        <EditionEcheance o={o} />
        <FrequenceTache o={o} />
        <MasquerTache o={o} />
        {o.tacheId.startsWith("perso-") && <TachePerso o={o} />}
        <DemarrerIntervention o={o} />
      </span>
    </div>
  );
}

function Liste({ occ, langue, auj }: { occ: Occurrence[]; langue: Langue; auj: string }) {
  return (
    <ul>
      {occ.map((o) => (
        <li key={o.id}>
          <Entree
            o={o}
            retard={o.echeance < auj}
            date={
              <>
                <time dateTime={o.echeance}>
                  {formater(langue, o.echeance, { dateStyle: "medium" })}
                </time>
                {" : "}
              </>
            }
          />
        </li>
      ))}
    </ul>
  );
}

function Mois({ occ, langue, auj }: { occ: Occurrence[]; langue: Langue; auj: string }) {
  const { t } = useI18n();
  const [{ annee, mois }, setMois] = useState({
    annee: Number(auj.slice(0, 4)),
    mois: Number(auj.slice(5, 7)),
  });
  const aller = (delta: number) => {
    const d = new Date(Date.UTC(annee, mois - 1 + delta, 1));
    setMois({ annee: d.getUTCFullYear(), mois: d.getUTCMonth() + 1 });
  };
  const premier = `${annee}-${deux(mois)}-01`;
  const semaines = grilleDuMois(annee, mois);
  return (
    <div className="navigation-mois">
      <button onClick={() => aller(-1)}>{t("pl.precedent")}</button>
      <h3 aria-live="polite">{formater(langue, premier, { month: "long", year: "numeric" })}</h3>
      <button onClick={() => aller(1)}>{t("pl.suivant")}</button>
      <table className="calendrier">
        <thead>
          <tr>
            {Array.from({ length: 7 }, (_, i) => (
              <th key={i} scope="col">
                {formater(langue, `2024-01-0${i + 1}`, { weekday: "short" })}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {semaines.map((sem, i) => (
            <tr key={i}>
              {sem.map((jour, j) => (
                <td key={j}>
                  {jour && (
                    <>
                      <span>{Number(jour.slice(8))}</span>
                      <ul>
                        {occ
                          .filter((o) => o.echeance === jour)
                          .map((o) => (
                            <li key={o.id}>
                              <Entree o={o} retard={o.echeance < auj} />
                            </li>
                          ))}
                      </ul>
                    </>
                  )}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Saisons({ occ, langue, auj }: { occ: Occurrence[]; langue: Langue; auj: string }) {
  const { t } = useI18n();
  return (
    <>
      {grouperParSaison(occ).map(([s, liste]) => (
        <section key={s} className={`saison saison--${s}`} aria-labelledby={`pl-saison-${s}`}>
          <h3 id={`pl-saison-${s}`}>{t(`pl.s.${s}` as "pl.s.hiver")}</h3>
          <Liste occ={liste} langue={langue} auj={auj} />
        </section>
      ))}
    </>
  );
}

/** Planificateur : occurrences ouvertes de la propriété active en liste, calendrier mensuel ou par saison (DOM-031). */
export default function Planificateur() {
  const { t, langue } = useI18n();
  const [proprieteId, setProprieteId] = useState<string | null>(null);
  const [occ, setOcc] = useState<Occurrence[] | null>(null);
  const [proprietes, setProprietes] = useState<Propriete[]>([]);
  const [filtres, setFiltres] = useState<Filtres>(AUCUN_FILTRE);
  const [vue, setVue] = useState<Vue>("liste");
  const [erreur, setErreur] = useState<string | null>(null);
  const [rev, setRev] = useState(0);

  useEffect(() => {
    invoke<Propriete[]>("propriete_synthese")
      .then((l) => {
        let memorisee: string | null = null;
        try {
          memorisee = localStorage.getItem(CLE_ACTIVE);
        } catch {
          // stockage indisponible : première propriété
        }
        setProprietes(l);
        setProprieteId(choisirActive(l, memorisee));
      })
      .catch((e) => setErreur(String(e)));
  }, []);

  useEffect(() => {
    if (!proprieteId) return;
    invoke<Occurrence[]>("occurrences_lister", { proprieteId, langue })
      .then(setOcc)
      .catch((e) => setErreur(String(e)));
  }, [proprieteId, langue, rev]);

  if (!proprieteId && !erreur) return null;
  // Filtres (DOM-032) appliqués à `occ` avant les vues. Emplacements prévus : report (DOM-033) et statuts (DOM-034) dans `Entree`.
  const auj = aujourdhui();
  const visibles = occ && appliquerFiltres(occ, filtres);
  const Affichage = { liste: Liste, mois: Mois, saisons: Saisons }[vue];

  const contenu = (
    <section className="ecran" aria-labelledby="titre-planificateur">
      <h2 id="titre-planificateur">{t("pl.titre")}</h2>
      <div className="barre-vues" role="group" aria-label={t("pl.vues")}>
        {VUES.map((v) => (
          <button
            key={v}
            className="btn-segmente"
            aria-pressed={v === vue}
            onClick={() => setVue(v)}
          >
            {t(`pl.${v}`)}
          </button>
        ))}
      </div>
      {occ && (
        <FiltresPlanificateur
          proprietes={proprietes}
          proprieteId={proprieteId}
          // shortcut: propriété choisie pour cet écran seulement (non mémorisée) ; à partager avec le tableau de bord au besoin.
          onPropriete={(id) => {
            setOcc(null);
            setFiltres(AUCUN_FILTRE);
            setProprieteId(id);
          }}
          occ={occ}
          filtres={filtres}
          onChange={setFiltres}
        />
      )}
      {proprieteId && (
        <AjoutTache
          key={proprieteId}
          proprieteId={proprieteId}
          onAjout={() => setRev((n) => n + 1)}
        />
      )}
      {occ && visibles && visibles.length === 0 && (
        <p>{t(occ.length === 0 ? "pl.aucune" : "pl.aucuneFiltre")}</p>
      )}
      {visibles && (visibles.length > 0 || vue === "mois") && (
        <Affichage occ={visibles} langue={langue} auj={auj} />
      )}
      {proprieteId && (
        <TachesMasquees
          key={proprieteId}
          proprieteId={proprieteId}
          rev={rev}
          copropriete={proprietes.find((p) => p.id === proprieteId)?.typeLogement !== "maison"}
        />
      )}
      {erreur && <p role="alert">{erreur}</p>}
    </section>
  );
  return <Rafraichir.Provider value={() => setRev((n) => n + 1)}>{contenu}</Rafraichir.Provider>;
}
