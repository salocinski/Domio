import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { useI18n } from "./i18n";

type Synthese = { id: string; nom: string; composants: number; aFaire: number; enRetard: number };

const CLE_ACTIVE = "domio.proprieteActive";

function lireActive(): string | null {
  try {
    return localStorage.getItem(CLE_ACTIVE);
  } catch {
    return null; // stockage indisponible : aucune propriété mémorisée
  }
}

/** Propriété active : la mémorisée si elle existe encore, sinon la première (null s'il n'y en a aucune). */
export const choisirActive = (liste: { id: string }[], memorisee: string | null) =>
  liste.find((p) => p.id === memorisee)?.id ?? liste[0]?.id ?? null;

/** Bascule rapide entre propriétés et vue consolidée de toutes les propriétés (DOM-017). */
export default function TableauDeBord() {
  const { t } = useI18n();
  const [liste, setListe] = useState<Synthese[]>([]);
  const [active, setActive] = useState<string | null>(lireActive);
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    invoke<Synthese[]>("propriete_synthese")
      .then(setListe)
      .catch((e) => setErreur(String(e)));
  }, []);

  if (liste.length === 0 && !erreur) return null;
  const courante = choisirActive(liste, active);
  const choisir = (id: string) => {
    setActive(id);
    try {
      // shortcut: localStorage faute de commande Tauri sur la table `preference` ; à migrer comme la langue.
      localStorage.setItem(CLE_ACTIVE, id);
    } catch {
      // non mémorisée : valable pour la session
    }
  };
  const total = (k: "composants" | "aFaire" | "enRetard") => liste.reduce((n, p) => n + p[k], 0);

  return (
    <section className="ecran" aria-labelledby="titre-tableau">
      <h2 id="titre-tableau">{t("tb.titre")}</h2>
      {liste.length > 0 && (
        <>
          <label>
            {t("tb.active")}
            <select value={courante ?? ""} onChange={(e) => choisir(e.currentTarget.value)}>
              {liste.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.nom}
                </option>
              ))}
            </select>
          </label>
          <table>
            <thead>
              <tr>
                <th>{t("tb.propriete")}</th>
                <th className="nombre">{t("tb.composants")}</th>
                <th className="nombre">{t("tb.aFaire")}</th>
                <th className="nombre">{t("tb.enRetard")}</th>
              </tr>
            </thead>
            <tbody>
              {liste.map((p) => (
                <tr key={p.id} aria-current={p.id === courante || undefined}>
                  <th scope="row">
                    <button className="btn-lien" onClick={() => choisir(p.id)}>
                      {p.nom}
                    </button>
                  </th>
                  <td className="nombre">{p.composants}</td>
                  <td className="nombre">{p.aFaire}</td>
                  <td className="nombre">{p.enRetard}</td>
                </tr>
              ))}
            </tbody>
            <tfoot>
              <tr>
                <th scope="row">{t("tb.total")}</th>
                <td className="nombre">{total("composants")}</td>
                <td className="nombre">{total("aFaire")}</td>
                <td className="nombre">{total("enRetard")}</td>
              </tr>
            </tfoot>
          </table>
        </>
      )}
      {erreur && <p role="alert">{erreur}</p>}
    </section>
  );
}
