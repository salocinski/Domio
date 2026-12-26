import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import Composants from "./Composants";
import InfosComplementaires from "./InfosComplementaires";
import Icone from "./Icone";
import { signalerSuppression } from "./Corbeille";
import { useI18n, type Cle } from "./i18n";

// Doivent rester alignés sur src-tauri/src/propriete.rs (qui revalide tout).
const TYPES = ["maison", "jumelee", "rangee", "condo"] as const;
const SOUS_SOLS = ["aucun", "non_fini", "fini"] as const;
// Noms propres : non traduits. Codes officiels des régions administratives du Québec.
const REGIONS = [
  "Bas-Saint-Laurent",
  "Saguenay–Lac-Saint-Jean",
  "Capitale-Nationale",
  "Mauricie",
  "Estrie",
  "Montréal",
  "Outaouais",
  "Abitibi-Témiscamingue",
  "Côte-Nord",
  "Nord-du-Québec",
  "Gaspésie–Îles-de-la-Madeleine",
  "Chaudière-Appalaches",
  "Laval",
  "Lanaudière",
  "Laurentides",
  "Montérégie",
  "Centre-du-Québec",
].map((nom, i) => ({ code: String(i + 1).padStart(2, "0"), nom }));

type Propriete = {
  id: string;
  nom: string;
  typeLogement: string;
  adresse: string | null;
  region: string | null;
  anneeConstruction: number | null;
  superficieM2: number | null;
  etages: number | null;
  sousSol: string | null;
  terrainM2: number | null;
  notes: string | null;
};

// Formulaire : tout en texte, converti à l'envoi (vide = non renseigné).
type Formulaire = Record<
  | "nom"
  | "typeLogement"
  | "adresse"
  | "region"
  | "anneeConstruction"
  | "superficieM2"
  | "etages"
  | "sousSol"
  | "terrainM2"
  | "notes",
  string
>;

const VIDE: Formulaire = {
  nom: "",
  typeLogement: "maison",
  adresse: "",
  region: "",
  anneeConstruction: "",
  superficieM2: "",
  etages: "",
  sousSol: "",
  terrainM2: "",
  notes: "",
};

const enFormulaire = (p: Propriete): Formulaire => ({
  nom: p.nom,
  typeLogement: p.typeLogement,
  adresse: p.adresse ?? "",
  region: p.region ?? "",
  anneeConstruction: p.anneeConstruction?.toString() ?? "",
  superficieM2: p.superficieM2?.toString() ?? "",
  etages: p.etages?.toString() ?? "",
  sousSol: p.sousSol ?? "",
  terrainM2: p.terrainM2?.toString() ?? "",
  notes: p.notes ?? "",
});

const texte = (v: string) => v.trim() || null;
const nombre = (v: string) => (v.trim() === "" ? null : Number(v));

/** Saisie envoyée à la commande Tauri ; la validation de fond reste côté Rust. */
export const versSaisie = (f: Formulaire) => ({
  nom: f.nom,
  typeLogement: f.typeLogement,
  adresse: texte(f.adresse),
  region: texte(f.region),
  anneeConstruction: nombre(f.anneeConstruction),
  superficieM2: nombre(f.superficieM2),
  etages: nombre(f.etages),
  sousSol: texte(f.sousSol),
  terrainM2: nombre(f.terrainM2),
  notes: texte(f.notes),
});

export default function Proprietes() {
  const { t } = useI18n();
  const [liste, setListe] = useState<Propriete[]>([]);
  const [form, setForm] = useState<Formulaire | null>(null);
  const [edite, setEdite] = useState<string | null>(null); // id en cours de modification
  const [aSupprimer, setASupprimer] = useState<string | null>(null);
  const [ouverte, setOuverte] = useState<string | null>(null); // propriété dont les composants sont affichés
  const [infosOuvertes, setInfosOuvertes] = useState<string | null>(null);
  const [erreur, setErreur] = useState<string | null>(null);

  const charger = useCallback(
    () =>
      invoke<Propriete[]>("propriete_lister")
        .then(setListe)
        .catch((e) => setErreur(String(e))),
    [],
  );
  useEffect(() => {
    void charger();
  }, [charger]);

  const champ = (k: keyof Formulaire) => ({
    value: form?.[k] ?? "",
    onChange: (e: { currentTarget: { value: string } }) => {
      const v = e.currentTarget.value; // lue avant l'updater : currentTarget n'existe plus ensuite
      setForm((f) => (f ? { ...f, [k]: v } : f));
    },
  });

  async function enregistrer(e: FormEvent) {
    e.preventDefault();
    if (!form) return;
    try {
      const saisie = versSaisie(form);
      if (edite) await invoke("propriete_modifier", { id: edite, saisie });
      else await invoke("propriete_creer", { saisie });
      setForm(null);
      setEdite(null);
      setErreur(null);
      await charger();
    } catch (err) {
      setErreur(String(err));
    }
  }

  async function supprimer(id: string) {
    try {
      await invoke("propriete_supprimer", { id });
      signalerSuppression();
      setASupprimer(null);
      setErreur(null);
      await charger();
    } catch (err) {
      setErreur(String(err));
    }
  }

  return (
    <section className="ecran" aria-labelledby="titre-proprietes">
      <h2 id="titre-proprietes">{t("pr.titre")}</h2>
      {liste.length === 0 && <p>{t("pr.aucune")}</p>}
      <ul>
        {liste.map((p) => (
          <li key={p.id}>
            <strong>{p.nom}</strong> — {t(`pr.type.${p.typeLogement}` as Cle)}
            {p.adresse && `, ${p.adresse}`}{" "}
            <div className="actions">
              <button
                onClick={() => {
                  setForm(enFormulaire(p));
                  setEdite(p.id);
                  setASupprimer(null);
                }}
              >
                {t("pr.modifier")}
              </button>
              <button onClick={() => setOuverte(ouverte === p.id ? null : p.id)}>
                {t("co.bouton")}
              </button>
              <button onClick={() => setInfosOuvertes(infosOuvertes === p.id ? null : p.id)}>
                {t(infosOuvertes === p.id ? "pi.fermer" : "pi.ouvrir")}
              </button>
              {aSupprimer === p.id ? (
                <>
                  <button className="btn-danger" onClick={() => supprimer(p.id)}>
                    {t("pr.confirmer", { nom: p.nom })}
                  </button>
                  <button onClick={() => setASupprimer(null)}>{t("pr.annuler")}</button>
                </>
              ) : (
                <button className="btn-danger" onClick={() => setASupprimer(p.id)}>
                  {t("pr.supprimer")}
                </button>
              )}
            </div>
            {ouverte === p.id && (
              <Composants
                proprieteId={p.id}
                nom={p.nom}
                copropriete={p.typeLogement !== "maison"}
              />
            )}
            {infosOuvertes === p.id && <InfosComplementaires proprieteId={p.id} />}
          </li>
        ))}
      </ul>
      {!form && (
        <button
          className="btn-primaire"
          onClick={() => {
            setForm(VIDE);
            setEdite(null);
          }}
        >
          <Icone nom="plus" />
          {t("pr.ajouter")}
        </button>
      )}
      {form && (
        <form onSubmit={enregistrer}>
          <label>
            {t("pr.nom")}
            <input required maxLength={100} {...champ("nom")} />
          </label>
          <label>
            {t("pr.type")}
            <select required {...champ("typeLogement")}>
              {TYPES.map((v) => (
                <option key={v} value={v}>
                  {t(`pr.type.${v}` as Cle)}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t("pr.adresse")}
            <input maxLength={200} {...champ("adresse")} />
          </label>
          <label>
            {t("pr.region")}
            <select {...champ("region")}>
              <option value="">{t("pr.nonPrecise")}</option>
              {REGIONS.map((r) => (
                <option key={r.code} value={r.code}>
                  {r.nom}
                </option>
              ))}
            </select>
          </label>
          <div className="formulaire-inline champs-courts">
            <label>
              {t("pr.annee")}
              <input type="number" min={1600} step={1} {...champ("anneeConstruction")} />
            </label>
            <label>
              {t("pr.superficie")}
              <input type="number" min={1} max={100000} step={1} {...champ("superficieM2")} />
            </label>
            <label>
              {t("pr.etages")}
              <input type="number" min={1} max={20} step={1} {...champ("etages")} />
            </label>
            <label>
              {t("pr.terrain")}
              <input type="number" min={1} step={1} {...champ("terrainM2")} />
            </label>
          </div>
          <label>
            {t("pr.sousSol")}
            <select {...champ("sousSol")}>
              <option value="">{t("pr.nonPrecise")}</option>
              {SOUS_SOLS.map((v) => (
                <option key={v} value={v}>
                  {t(`pr.sousSol.${v}` as Cle)}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t("pr.notes")}
            <textarea maxLength={2000} {...champ("notes")} />
          </label>
          <div className="actions">
            <button type="submit" className="btn-primaire">
              <Icone nom="check" />
              {t("pr.enregistrer")}
            </button>
            <button
              type="button"
              onClick={() => {
                setForm(null);
                setEdite(null);
                setErreur(null);
              }}
            >
              {t("pr.annuler")}
            </button>
          </div>
        </form>
      )}
      {erreur && <p role="alert">{erreur}</p>}
    </section>
  );
}
