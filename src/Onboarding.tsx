import { useEffect, useRef, useState, type ReactNode } from "react";
import { useI18n, type Cle } from "./i18n";
import OnboardingTelegram from "./OnboardingTelegram";
import { EtapeLangue, EtapePreferences, EtapePropriete } from "./EtapesConfig";
import { enregistrerOnboarding, lireOnboarding } from "./etatOnboarding";

export type Etape = {
  id: string;
  titre: Cle;
  contenu: () => ReactNode;
  /** Une étape ignorable peut être passée sans être renseignée (à faire plus tard dans l'application). */
  ignorable?: boolean;
};

function BienvenueTexte() {
  const { t } = useI18n();
  return <p>{t("ob.bienvenue.texte")}</p>;
}

// Liste déclarative : DOM-094 (Telegram) et DOM-095 (langue, propriété, préférences) y ajoutent leurs étapes.
export const ETAPES: Etape[] = [
  { id: "bienvenue", titre: "ob.bienvenue.titre", contenu: () => <BienvenueTexte /> },
  { id: "langue", titre: "ob.cfg.langue.titre", contenu: () => <EtapeLangue /> },
  {
    id: "propriete",
    titre: "ob.cfg.propriete.titre",
    contenu: () => <EtapePropriete />,
    ignorable: true,
  },
  {
    id: "preferences",
    titre: "ob.cfg.prefs.titre",
    contenu: () => <EtapePreferences />,
    ignorable: true,
  },
  { id: "telegram", titre: "ob.tg.titre", contenu: () => <OnboardingTelegram />, ignorable: true },
];

export default function Onboarding({
  etapes = ETAPES,
  onTermine,
}: {
  etapes?: Etape[];
  onTermine: () => void;
}) {
  const { t } = useI18n();
  const [etape, setEtape] = useState(() => lireOnboarding(etapes.length).etape);
  const titre = useRef<HTMLHeadingElement>(null);
  const premiereFois = useRef(true);

  // Le focus suit le changement d'étape (clavier, lecteurs d'écran) ; pas au premier affichage.
  useEffect(() => {
    if (premiereFois.current) premiereFois.current = false;
    else titre.current?.focus();
  }, [etape]);

  const courante = etapes[etape];
  const derniere = etape === etapes.length - 1;

  function aller(n: number) {
    setEtape(n);
    enregistrerOnboarding({ etape: n, termine: false });
  }
  function avancer() {
    if (!derniere) return aller(etape + 1);
    enregistrerOnboarding({ etape, termine: true });
    onTermine();
  }

  return (
    <section className="ecran ecran--assistant" aria-label={t("ob.aria")}>
      <progress value={etape + 1} max={etapes.length} aria-label={t("ob.aria")} />
      <p role="status" className="etape-progression">
        {t("ob.progression", { n: String(etape + 1), total: String(etapes.length) })}
      </p>
      <h2 ref={titre} tabIndex={-1}>
        {t(courante.titre)}
      </h2>
      {courante.contenu()}
      <div className="actions">
        <button className="btn-secondaire" onClick={() => aller(etape - 1)} disabled={etape === 0}>
          {t("ob.precedent")}
        </button>
        {courante.ignorable && !derniere && (
          <button className="btn-secondaire" onClick={avancer}>
            {t("ob.ignorer")}
          </button>
        )}
        <button className="btn-primaire" onClick={avancer}>
          {t(derniere ? "ob.terminer" : "ob.suivant")}
        </button>
      </div>
    </section>
  );
}
