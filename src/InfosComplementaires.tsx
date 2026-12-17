import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { useI18n, type Cle } from "./i18n";

// Doit rester aligné sur src-tauri/src/propriete_info.rs (qui revalide tout).
export const RUBRIQUES = [
  "toiture",
  "chauffage",
  "ventilation",
  "climatisation",
  "thermopompe",
  "chauffe_eau",
  "fenetres",
  "sanitaires",
  "exterieur",
] as const;

type Info = { rubrique: string; detail: string | null; annee: number | null; notes: string | null };
type Champs = { detail: string; annee: string; notes: string };

const enChamps = (i?: Info): Champs => ({
  detail: i?.detail ?? "",
  annee: i?.annee?.toString() ?? "",
  notes: i?.notes ?? "",
});

/** Informations complémentaires d'une propriété : chaque rubrique est facultative, enrichie à tout moment. */
export default function InfosComplementaires({ proprieteId }: { proprieteId: string }) {
  const { t } = useI18n();
  const [saisies, setSaisies] = useState<Record<string, Champs>>({});
  const [renseignees, setRenseignees] = useState<Set<string>>(new Set());
  const [erreur, setErreur] = useState<string | null>(null);

  const charger = useCallback(
    () =>
      invoke<Info[]>("propriete_info_lister", { id: proprieteId })
        .then((l) => {
          setSaisies(Object.fromEntries(l.map((i) => [i.rubrique, enChamps(i)])));
          setRenseignees(new Set(l.map((i) => i.rubrique)));
        })
        .catch((e) => setErreur(String(e))),
    [proprieteId],
  );
  useEffect(() => {
    void charger();
  }, [charger]);

  async function enregistrer(rubrique: string) {
    const c = saisies[rubrique] ?? enChamps();
    try {
      await invoke("propriete_info_enregistrer", {
        id: proprieteId,
        rubrique,
        saisie: {
          detail: c.detail.trim() || null,
          annee: c.annee.trim() === "" ? null : Number(c.annee),
          notes: c.notes.trim() || null,
        },
      });
      setErreur(null);
      await charger();
    } catch (err) {
      setErreur(String(err));
    }
  }

  const champ = (rubrique: string, k: keyof Champs) => ({
    value: (saisies[rubrique] ?? enChamps())[k],
    onChange: (e: { currentTarget: { value: string } }) => {
      const v = e.currentTarget.value;
      setSaisies((s) => ({ ...s, [rubrique]: { ...(s[rubrique] ?? enChamps()), [k]: v } }));
    },
  });

  return (
    <div className="panneau">
      <p>{t("pi.aide")}</p>
      <p>{t("pi.progres", { n: String(renseignees.size), total: String(RUBRIQUES.length) })}</p>
      {RUBRIQUES.map((r) => (
        <fieldset key={r}>
          <legend>{t(`pi.r.${r}` as Cle)}</legend>
          <label>
            {t("pi.detail")}
            <input maxLength={200} {...champ(r, "detail")} />
          </label>
          <label>
            {t("pi.annee")}
            <input type="number" min={1600} step={1} {...champ(r, "annee")} />
          </label>
          <label>
            {t("pi.notes")}
            <textarea maxLength={1000} {...champ(r, "notes")} />
          </label>
          <div className="actions">
            <button type="button" className="btn-primaire" onClick={() => enregistrer(r)}>
              {t("pi.enregistrer")}
            </button>
          </div>
        </fieldset>
      ))}
      {erreur && <p role="alert">{erreur}</p>}
    </div>
  );
}
