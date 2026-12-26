import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState, type FormEvent } from "react";
import { useI18n } from "./i18n";
import { signalerSuppression } from "./Corbeille";

type Garantie = {
  debut: string | null;
  fin: string | null;
  fournisseur: string | null;
  notes: string | null;
};
type Document = { id: string; nom: string; taille: number };
type Dossier = {
  garantie: Garantie | null;
  documents: Document[];
  utilise: number;
  limite: number;
};

const JOURS_PREAVIS = 90;
const MIO = 1024 * 1024;

/** État d'une garantie à la date du jour (AAAA-MM-JJ) : les dates ISO se comparent comme du texte. */
export function statutGarantie(fin: string, aujourdhui: string): "active" | "bientot" | "expiree" {
  if (fin < aujourdhui) return "expiree";
  const limite = new Date(Date.parse(aujourdhui) + JOURS_PREAVIS * 86_400_000);
  return fin <= limite.toISOString().slice(0, 10) ? "bientot" : "active";
}

const texte = (v: string) => v.trim() || null;

export default function DocumentsGarantie({ composantId }: { composantId: string }) {
  const { t } = useI18n();
  const [dossier, setDossier] = useState<Dossier | null>(null);
  const [form, setForm] = useState({ debut: "", fin: "", fournisseur: "", notes: "" });
  const [aSupprimer, setASupprimer] = useState<string | null>(null);
  const [erreur, setErreur] = useState<string | null>(null);

  const charger = useCallback(
    () =>
      invoke<Dossier>("composant_dossier", { composantId })
        .then((d) => {
          setDossier(d);
          const g = d?.garantie;
          setForm({
            debut: g?.debut ?? "",
            fin: g?.fin ?? "",
            fournisseur: g?.fournisseur ?? "",
            notes: g?.notes ?? "",
          });
        })
        .catch((e) => setErreur(String(e))),
    [composantId],
  );
  useEffect(() => {
    void charger();
  }, [charger]);

  async function agir(commande: string, args: Record<string, unknown>) {
    try {
      await invoke(commande, args);
      if (commande === "document_supprimer") signalerSuppression();
      setErreur(null);
      setASupprimer(null);
      await charger();
    } catch (e) {
      setErreur(String(e));
    }
  }

  const enregistrer = (e: FormEvent) => {
    e.preventDefault();
    return agir("garantie_enregistrer", {
      composantId,
      garantie: {
        debut: texte(form.debut),
        fin: texte(form.fin),
        fournisseur: texte(form.fournisseur),
        notes: texte(form.notes),
      },
    });
  };

  const champ = (k: keyof typeof form) => ({
    value: form[k],
    onChange: (e: { currentTarget: { value: string } }) => {
      const v = e.currentTarget.value;
      setForm((f) => ({ ...f, [k]: v }));
    },
  });

  const fin = dossier?.garantie?.fin;
  const documents = dossier?.documents ?? [];
  const utilise = dossier?.utilise ?? 0;
  const limite = dossier?.limite ?? 0;

  return (
    <div className="panneau" role="group" aria-label={t("dg.titre")}>
      <h4>{t("dg.titre")}</h4>
      <p>
        {fin
          ? t(`dg.garantie.${statutGarantie(fin, new Date().toISOString().slice(0, 10))}`, {
              date: fin,
            })
          : t("dg.garantie.aucune")}
      </p>
      <form onSubmit={enregistrer}>
        <label>
          {t("dg.garantie.debut")}
          <input type="date" min="1900-01-01" {...champ("debut")} />
        </label>
        <label>
          {t("dg.garantie.fin")}
          <input type="date" min="1900-01-01" {...champ("fin")} />
        </label>
        <label>
          {t("dg.garantie.fournisseur")}
          <input maxLength={100} {...champ("fournisseur")} />
        </label>
        <label>
          {t("dg.garantie.notes")}
          <textarea maxLength={500} {...champ("notes")} />
        </label>
        <div className="actions">
          <button type="submit" className="btn-primaire" disabled={!form.fin}>
            {t("dg.garantie.enregistrer")}
          </button>
          {dossier?.garantie && (
            <button
              type="button"
              className="btn-danger"
              onClick={() =>
                agir("garantie_enregistrer", {
                  composantId,
                  garantie: { debut: null, fin: null, fournisseur: null, notes: null },
                })
              }
            >
              {t("dg.garantie.retirer")}
            </button>
          )}
        </div>
      </form>
      {documents.length === 0 && <p>{t("dg.aucun")}</p>}
      <ul>
        {documents.map((d) => (
          <li key={d.id}>
            {d.nom} ({(d.taille / MIO).toFixed(1)} Mio){" "}
            <button onClick={() => agir("document_ouvrir", { id: d.id })}>{t("dg.ouvrir")}</button>
            {aSupprimer === d.id ? (
              <>
                <button
                  className="btn-danger"
                  onClick={() => agir("document_supprimer", { id: d.id })}
                >
                  {t("dg.confirmer")}
                </button>
                <button onClick={() => setASupprimer(null)}>{t("pr.annuler")}</button>
              </>
            ) : (
              <button onClick={() => setASupprimer(d.id)}>{t("dg.supprimer")}</button>
            )}
          </li>
        ))}
      </ul>
      <button className="btn-primaire" onClick={() => agir("document_ajouter", { composantId })}>
        {t("dg.ajouter")}
      </button>
      {limite > 0 && (
        <p>
          {t("dg.stockage", {
            utilise: String(Math.round(utilise / MIO)),
            limite: String(Math.round(limite / MIO)),
          })}
          {utilise >= 0.8 * limite && ` ${t("dg.alerte")}`}
        </p>
      )}
      {erreur && <p role="alert">{erreur}</p>}
    </div>
  );
}
