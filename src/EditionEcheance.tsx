import { invoke } from "@tauri-apps/api/core";
import { createContext, useContext, useState } from "react";
import { useI18n } from "./i18n";

/** Rappel du planificateur : recharge les occurrences après une modification ou un report. */
export const Rafraichir = createContext<() => void>(() => {});

type Cible = { id: string; titre: string; echeance: string };

/**
 * Modifier l'échéance d'une occurrence (toute date valide) ou la reporter (date postérieure : statut
 * « reportée » et date d'origine conservée). La validation de fond reste côté Rust (DOM-030, DOM-033).
 */
export default function EditionEcheance({ o }: { o: Cible }) {
  const { t } = useI18n();
  const rafraichir = useContext(Rafraichir);
  const [ouvert, setOuvert] = useState(false);
  const [date, setDate] = useState(o.echeance);
  const [erreur, setErreur] = useState<string | null>(null);

  const appliquer = (commande: "occurrence_modifier_echeance" | "occurrence_reporter") =>
    invoke(commande, { id: o.id, echeance: date })
      .then(() => {
        setOuvert(false);
        setErreur(null);
        rafraichir();
      })
      .catch((e) => setErreur(String(e)));

  if (!ouvert)
    return (
      <button aria-label={t("pl.ed.ouvrir", { titre: o.titre })} onClick={() => setOuvert(true)}>
        {t("pl.ed.modifier")}
      </button>
    );
  return (
    <span
      className="actions-inline"
      role="group"
      aria-label={t("pl.ed.ouvrir", { titre: o.titre })}
    >
      <input
        type="date"
        aria-label={t("pl.ed.date")}
        value={date}
        onChange={(e) => setDate(e.target.value)}
      />
      <button
        className="btn-primaire"
        disabled={!date || date === o.echeance}
        onClick={() => appliquer("occurrence_modifier_echeance")}
      >
        {t("pl.ed.modifier")}
      </button>
      <button disabled={date <= o.echeance} onClick={() => appliquer("occurrence_reporter")}>
        {t("pl.ed.reporter")}
      </button>
      <button
        onClick={() => {
          setOuvert(false);
          setDate(o.echeance);
          setErreur(null);
        }}
      >
        {t("pl.ed.annuler")}
      </button>
      {erreur && <span role="alert">{erreur}</span>}
    </span>
  );
}
