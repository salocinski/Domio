import { invoke } from "@tauri-apps/api/core";
import { useContext, useState } from "react";
import { Rafraichir } from "./EditionEcheance";
import { useI18n } from "./i18n";

const UNITES = ["jour", "semaine", "mois", "annee"] as const;
type Frequence = { valeur: number; unite: (typeof UNITES)[number] };
type Reglage = { catalogue: Frequence; personnalisee: Frequence | null };

/**
 * Changer la fréquence d'une tâche du catalogue, ou revenir à celle du catalogue (DOM-116).
 * La validation de fond et le recalcul des échéances à venir restent côté Rust.
 */
export default function FrequenceTache({ o }: { o: { tacheId: string; titre: string } }) {
  const { t } = useI18n();
  const rafraichir = useContext(Rafraichir);
  const [reglage, setReglage] = useState<Reglage | null>(null);
  const [valeur, setValeur] = useState("");
  const [unite, setUnite] = useState<Frequence["unite"]>("mois");
  const [erreur, setErreur] = useState<string | null>(null);
  const nom = t("fq.ouvrir", { titre: o.titre });
  // Une tâche personnelle (DOM-115) n'est pas au catalogue et ne vise qu'une propriété.
  const perso = o.tacheId.startsWith("perso-");

  const fermer = () => {
    setReglage(null);
    setErreur(null);
  };
  const ouvrir = () =>
    invoke<Reglage>("tache_frequence_lire", { tacheId: o.tacheId })
      .then((r) => {
        const f = r.personnalisee ?? r.catalogue;
        setValeur(String(f.valeur));
        setUnite(f.unite);
        setErreur(null);
        setReglage(r);
      })
      .catch((e) => setErreur(String(e)));
  const definir = (frequence: Frequence | null) =>
    invoke("tache_frequence_definir", { tacheId: o.tacheId, frequence })
      .then(() => {
        fermer();
        rafraichir();
      })
      .catch((e) => setErreur(String(e)));

  const n = Number(valeur);
  const valide = Number.isInteger(n) && n >= 1 && n <= 999;
  return (
    <>
      {reglage ? (
        <span className="actions-inline" role="group" aria-label={nom}>
          <input
            type="number"
            min={1}
            max={999}
            aria-label={t("fq.valeur")}
            value={valeur}
            onChange={(e) => setValeur(e.target.value)}
          />
          <select
            aria-label={t("fq.unite")}
            value={unite}
            onChange={(e) => setUnite(e.target.value as Frequence["unite"])}
          >
            {UNITES.map((u) => (
              <option key={u} value={u}>
                {t(`fq.u.${u}`)}
              </option>
            ))}
          </select>
          <button
            className="btn-primaire"
            disabled={!valide}
            onClick={() => definir({ valeur: n, unite })}
          >
            {t("fq.enregistrer")}
          </button>
          {reglage.personnalisee && (
            <button onClick={() => definir(null)}>
              {t(perso ? "tp.retablir" : "fq.retablir")}
            </button>
          )}
          <button onClick={fermer}>{t("pl.ed.annuler")}</button>
          <small>
            {t(perso ? "tp.initiale" : "fq.catalogue", {
              valeur: String(reglage.catalogue.valeur),
              unite: t(`fq.u.${reglage.catalogue.unite}`),
            })}{" "}
            {!perso && t("fq.portee")}
          </small>
        </span>
      ) : (
        <button aria-label={nom} onClick={ouvrir}>
          {t("fq.bouton")}
        </button>
      )}
      {erreur && <span role="alert">{erreur}</span>}
    </>
  );
}
