import { invoke } from "@tauri-apps/api/core";
import { useContext, useState } from "react";
import { FormulaireTache, type Saisie } from "./AjoutTache";
import { signalerSuppression } from "./Corbeille";
import { Rafraichir } from "./EditionEcheance";
import { useI18n } from "./i18n";

/** Modifier ou supprimer une tâche personnelle (DOM-122) ; le catalogue est refusé côté Rust. */
export default function TachePerso({ o }: { o: { tacheId: string; titre: string } }) {
  const { t } = useI18n();
  const rafraichir = useContext(Rafraichir);
  const [saisie, setSaisie] = useState<Saisie | null>(null);
  const [aSupprimer, setASupprimer] = useState(false);
  const [erreur, setErreur] = useState<string | null>(null);
  const { tacheId, titre } = o;
  const nomModifier = t("tp.modifierTitre", { titre });

  const ouvrir = () =>
    invoke<Saisie>("tache_perso_lire", { tacheId })
      .then((s) => {
        setErreur(null);
        setSaisie(s);
      })
      .catch((e) => setErreur(String(e)));
  const supprimer = () =>
    invoke("tache_perso_supprimer", { tacheId })
      .then(() => {
        signalerSuppression();
        rafraichir();
      })
      .catch((e) => setErreur(String(e)));

  return (
    <>
      {saisie ? (
        <FormulaireTache
          initiale={saisie}
          nomFormulaire={nomModifier}
          aide={t("tp.aideModifier")}
          envoyer={(s) =>
            invoke("tache_perso_modifier", { tacheId, saisie: s }).then(() => {
              setSaisie(null);
              rafraichir();
            })
          }
          onFermer={() => setSaisie(null)}
        />
      ) : (
        <button type="button" aria-label={nomModifier} onClick={ouvrir}>
          {t("pr.modifier")}
        </button>
      )}
      {aSupprimer ? (
        <span className="actions-inline" role="group">
          <span>{t("tp.avertirSuppression")}</span>
          <button type="button" className="btn-danger" onClick={supprimer}>
            {t("tp.confirmerSuppression")}
          </button>
          <button type="button" autoFocus onClick={() => setASupprimer(false)}>
            {t("pr.annuler")}
          </button>
        </span>
      ) : (
        <button
          type="button"
          aria-label={t("tp.supprimerTitre", { titre })}
          onClick={() => setASupprimer(true)}
        >
          {t("pr.supprimer")}
        </button>
      )}
      {erreur && <span role="alert">{erreur}</span>}
    </>
  );
}
