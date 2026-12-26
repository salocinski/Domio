import { invoke } from "@tauri-apps/api/core";
import { useContext, useEffect, useState } from "react";
import { Rafraichir } from "./EditionEcheance";
import { useI18n } from "./i18n";

type Masquee = { tacheId: string; titre: string };

/** Masquer une tâche non pertinente (DOM-117) ; le refus des tâches protégées est décidé côté Rust. */
export function MasquerTache({ o }: { o: { id: string; titre: string; masquable: boolean } }) {
  const { t } = useI18n();
  const rafraichir = useContext(Rafraichir);
  const [erreur, setErreur] = useState<string | null>(null);
  if (!o.masquable) return null;
  return (
    <>
      <button
        aria-label={t("mq.ouvrir", { titre: o.titre })}
        onClick={() =>
          invoke("tache_masquer", { occurrenceId: o.id })
            .then(rafraichir)
            .catch((e) => setErreur(String(e)))
        }
      >
        {t("mq.masquer")}
      </button>
      {erreur && <span role="alert">{erreur}</span>}
    </>
  );
}

/** Tâches masquées de la propriété, réactivables. `rev` relit la liste après un changement. */
export default function TachesMasquees({
  proprieteId,
  rev,
  copropriete = true,
}: {
  proprieteId: string;
  rev: number;
  copropriete?: boolean;
}) {
  const { t, langue } = useI18n();
  const rafraichir = useContext(Rafraichir);
  const [liste, setListe] = useState<Masquee[]>([]);
  const [erreur, setErreur] = useState<string | null>(null);

  useEffect(() => {
    invoke<Masquee[]>("taches_masquees", { proprieteId, langue })
      .then(setListe)
      .catch((e) => setErreur(String(e)));
  }, [proprieteId, langue, rev]);

  return (
    <>
      {liste.length > 0 && (
        <details>
          <summary>{t("mq.titre", { n: String(liste.length) })}</summary>
          <p>{t(copropriete ? "mq.protegees" : "mq.protegeesMaison")}</p>
          <ul>
            {liste.map((m) => (
              <li key={m.tacheId}>
                {m.titre}{" "}
                <button
                  aria-label={t("mq.reactiverTache", { titre: m.titre })}
                  onClick={() =>
                    invoke("tache_reactiver", { proprieteId, tacheId: m.tacheId })
                      .then(rafraichir)
                      .catch((e) => setErreur(String(e)))
                  }
                >
                  {t("mq.reactiver")}
                </button>
              </li>
            ))}
          </ul>
        </details>
      )}
      {erreur && <p role="alert">{erreur}</p>}
    </>
  );
}
