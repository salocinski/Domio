import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import DocumentsGarantie from "./DocumentsGarantie";
import { signalerSuppression } from "./Corbeille";
import Icone from "./Icone";
import { useI18n, type Cle } from "./i18n";

// Doivent rester alignés sur src-tauri/src/composant.rs (qui revalide tout).
const STATUTS = ["en_service", "a_remplacer", "remplace"] as const;
const RESPONSABILITES = ["privative", "commune", "commune_restreinte", "a_verifier"] as const;

type TypeComposant = { id: string; code: string; libelleFr: string; libelleEn: string };
type Composant = {
  id: string;
  typeId: string;
  libelle: string | null;
  description: string | null;
  marque: string | null;
  modele: string | null;
  dateInstallation: string | null;
  dateRemplacement: string | null;
  dureeVieAns: number | null;
  statut: string;
  remplacementPrevu: string | null;
  responsabilite: string;
  alerteResponsabilite: boolean;
};

type Formulaire = Record<
  | "typeId"
  | "libelle"
  | "description"
  | "marque"
  | "modele"
  | "dateInstallation"
  | "dateRemplacement"
  | "dureeVieAns"
  | "statut"
  | "responsabilite",
  string
>;

const VIDE: Formulaire = {
  typeId: "",
  libelle: "",
  description: "",
  marque: "",
  modele: "",
  dateInstallation: "",
  dateRemplacement: "",
  dureeVieAns: "",
  statut: "en_service",
  responsabilite: "",
};

const enFormulaire = (c: Composant): Formulaire => ({
  typeId: c.typeId,
  libelle: c.libelle ?? "",
  description: c.description ?? "",
  marque: c.marque ?? "",
  modele: c.modele ?? "",
  dateInstallation: c.dateInstallation ?? "",
  dateRemplacement: c.dateRemplacement ?? "",
  dureeVieAns: c.dureeVieAns?.toString() ?? "",
  statut: c.statut,
  responsabilite: c.responsabilite,
});

const texte = (v: string) => v.trim() || null;

/** Saisie envoyée à la commande Tauri ; la validation de fond reste côté Rust. */
export const versSaisie = (proprieteId: string, f: Formulaire) => ({
  proprieteId,
  typeId: f.typeId,
  libelle: texte(f.libelle),
  description: texte(f.description),
  marque: texte(f.marque),
  modele: texte(f.modele),
  dateInstallation: texte(f.dateInstallation),
  dateRemplacement: texte(f.dateRemplacement),
  dureeVieAns: f.dureeVieAns.trim() === "" ? null : Number(f.dureeVieAns),
  statut: f.statut,
  responsabilite: f.responsabilite || null, // vide : règle de la propriété, sinon « à vérifier »
});

export default function Composants({
  proprieteId,
  nom,
  copropriete = true,
}: {
  proprieteId: string;
  nom: string;
  /** Faux pour une maison individuelle : aucun élément de copropriété affiché (DOM-120). */
  copropriete?: boolean;
}) {
  const { t, langue } = useI18n();
  const [types, setTypes] = useState<TypeComposant[]>([]);
  const [liste, setListe] = useState<Composant[]>([]);
  const [form, setForm] = useState<Formulaire | null>(null);
  const [edite, setEdite] = useState<string | null>(null);
  const [aSupprimer, setASupprimer] = useState<string | null>(null);
  const [erreur, setErreur] = useState<string | null>(null);
  const [regles, setRegles] = useState<Record<string, string>>({});

  const charger = useCallback(
    () =>
      invoke<Composant[]>("composant_lister", { proprieteId })
        .then(setListe)
        .catch((e) => setErreur(String(e))),
    [proprieteId],
  );
  useEffect(() => {
    void charger();
    invoke<Record<string, string>>("regles_copropriete", { proprieteId })
      .then(setRegles)
      .catch((e) => setErreur(String(e)));
    invoke<TypeComposant[]>("type_composant_lister")
      .then(setTypes)
      .catch((e) => setErreur(String(e)));
  }, [charger, proprieteId]);

  const libelleType = (id: string) => {
    const x = types.find((y) => y.id === id);
    return x ? (langue === "fr" ? x.libelleFr : x.libelleEn) : "";
  };

  const champ = (k: keyof Formulaire) => ({
    value: form?.[k] ?? "",
    onChange: (e: { currentTarget: { value: string } }) => {
      const v = e.currentTarget.value;
      setForm((f) => (f ? { ...f, [k]: v } : f));
    },
  });

  async function enregistrer(e: FormEvent) {
    e.preventDefault();
    if (!form) return;
    try {
      const saisie = versSaisie(proprieteId, form);
      if (edite) await invoke("composant_modifier", { id: edite, saisie });
      else await invoke("composant_creer", { saisie });
      setForm(null);
      setEdite(null);
      setErreur(null);
      await charger();
    } catch (err) {
      setErreur(String(err));
    }
  }

  async function definirRegle(typeId: string, responsabilite: string) {
    try {
      setRegles(
        await invoke<Record<string, string>>("regle_copropriete_definir", {
          proprieteId,
          typeId,
          responsabilite: responsabilite || null,
        }),
      );
      setErreur(null);
    } catch (err) {
      setErreur(String(err));
    }
  }

  const aVerifier = liste.filter((c) => c.alerteResponsabilite).length;

  async function supprimer(id: string) {
    try {
      await invoke("composant_supprimer", { id });
      signalerSuppression();
      setASupprimer(null);
      setErreur(null);
      await charger();
    } catch (err) {
      setErreur(String(err));
    }
  }

  return (
    <section className="panneau" aria-label={t("co.titre", { nom })}>
      <h3>{t("co.titre", { nom })}</h3>
      {copropriete && aVerifier > 0 && (
        <p role="alert">{t("co.alerteResp", { n: String(aVerifier) })}</p>
      )}
      {liste.length === 0 && <p>{t("co.aucun")}</p>}
      <ul>
        {liste.map((c) => (
          <li key={c.id}>
            <strong>{c.libelle ?? libelleType(c.typeId)}</strong> — {libelleType(c.typeId)} (
            {t(`co.statut.${c.statut}` as Cle)})
            {copropriete && ` · ${t(`co.resp.${c.responsabilite}` as Cle)}`}
            {c.remplacementPrevu && ` · ${t("co.prevu", { date: c.remplacementPrevu })}`}{" "}
            <button
              onClick={() => {
                setForm(enFormulaire(c));
                setEdite(c.id);
                setASupprimer(null);
              }}
            >
              {t("pr.modifier")}
            </button>
            {aSupprimer === c.id ? (
              <>
                <button className="btn-danger" onClick={() => supprimer(c.id)}>
                  {t("co.confirmer")}
                </button>
                <button onClick={() => setASupprimer(null)}>{t("pr.annuler")}</button>
              </>
            ) : (
              <button onClick={() => setASupprimer(c.id)}>{t("pr.supprimer")}</button>
            )}
            <DocumentsGarantie composantId={c.id} />
          </li>
        ))}
      </ul>
      {!form && (
        <button
          className="btn-primaire"
          onClick={() => {
            setForm({ ...VIDE, typeId: types[0]?.id ?? "" });
            setEdite(null);
          }}
        >
          <Icone nom="plus" />
          {t("co.ajouter")}
        </button>
      )}
      {form && (
        <form onSubmit={enregistrer}>
          <label>
            {t("co.type")}
            <select required {...champ("typeId")}>
              {types.map((x) => (
                <option key={x.id} value={x.id}>
                  {langue === "fr" ? x.libelleFr : x.libelleEn}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t("co.libelle")}
            <input maxLength={100} {...champ("libelle")} />
          </label>
          <label>
            {t("co.marque")}
            <input maxLength={100} {...champ("marque")} />
          </label>
          <label>
            {t("co.modele")}
            <input maxLength={100} {...champ("modele")} />
          </label>
          <label>
            {t("co.installation")}
            <input type="date" min="1900-01-01" {...champ("dateInstallation")} />
          </label>
          <label>
            {t("co.remplacement")}
            <input type="date" min="1900-01-01" {...champ("dateRemplacement")} />
          </label>
          <label>
            {t("co.duree")}
            <input type="number" min={1} max={200} step={1} {...champ("dureeVieAns")} />
          </label>
          <label>
            {t("co.statut")}
            <select {...champ("statut")}>
              {STATUTS.map((v) => (
                <option key={v} value={v}>
                  {t(`co.statut.${v}` as Cle)}
                </option>
              ))}
            </select>
          </label>
          {copropriete && (
            <label>
              {t("co.resp")}
              <select {...champ("responsabilite")}>
                <option value="">{t("co.regle.aucune")}</option>
                {RESPONSABILITES.map((v) => (
                  <option key={v} value={v}>
                    {t(`co.resp.${v}` as Cle)}
                  </option>
                ))}
              </select>
            </label>
          )}
          <label>
            {t("co.description")}
            <textarea maxLength={2000} {...champ("description")} />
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
      {copropriete && (
        <details>
          <summary>{t("co.regles")}</summary>
          <p>{t("co.reglesAide")}</p>
          {types.map((x) => (
            <label key={x.id}>
              {langue === "fr" ? x.libelleFr : x.libelleEn}
              <select
                value={regles[x.id] ?? ""}
                onChange={(e) => void definirRegle(x.id, e.currentTarget.value)}
              >
                <option value="">{t("co.regle.aucune")}</option>
                {RESPONSABILITES.map((v) => (
                  <option key={v} value={v}>
                    {t(`co.resp.${v}` as Cle)}
                  </option>
                ))}
              </select>
            </label>
          ))}
        </details>
      )}
      {erreur && <p role="alert">{erreur}</p>}
    </section>
  );
}
