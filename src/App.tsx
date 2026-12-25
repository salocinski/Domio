import { useEffect, useState } from "react";
import { useI18n } from "./i18n";
import LogoDomio from "./LogoDomio";
import Proprietes from "./Proprietes";
import Parametres from "./Parametres";
import Sauvegarde from "./Sauvegarde";
import SelecteurLangue from "./SelecteurLangue";
import Preferences from "./Preferences";
import TableauDeBord from "./TableauDeBord";
import Planificateur from "./Planificateur";
import Guides from "./Guides";
import Interventions, { INTERVENTION_DEMARREE } from "./Interventions";
import Historique from "./Historique";
import Onboarding, { ETAPES } from "./Onboarding";
import { lireOnboarding } from "./etatOnboarding";

const VUES = [
  "accueil",
  "planificateur",
  "interventions",
  "proprietes",
  "guides",
  "reglages",
] as const;

export default function App() {
  const { t } = useI18n();
  const [termine, setTermine] = useState(() => lireOnboarding(ETAPES.length).termine);
  const [vue, setVue] = useState<(typeof VUES)[number]>("accueil");
  // Démarrer une intervention depuis le planificateur mène à son suivi.
  useEffect(() => {
    const ouvrir = () => setVue("interventions");
    window.addEventListener(INTERVENTION_DEMARREE, ouvrir);
    return () => window.removeEventListener(INTERVENTION_DEMARREE, ouvrir);
  }, []);
  return (
    <div className="app">
      <header className="bandeau">
        <div className="marque">
          <LogoDomio className="logo-domio" />
          <div>
            <h1>Domio</h1>
            <p className="signature">{t("app.signature")}</p>
          </div>
        </div>
        <SelecteurLangue />
      </header>
      <main className="contenu">
        {!termine ? (
          <Onboarding onTermine={() => setTermine(true)} />
        ) : (
          <>
            <nav className="navigation-principale" aria-label={t("nav.principale")}>
              {VUES.map((v) => (
                <button
                  key={v}
                  type="button"
                  className="btn-segmente"
                  aria-current={vue === v ? "page" : undefined}
                  onClick={() => setVue(v)}
                >
                  {t(`nav.${v}`)}
                </button>
              ))}
            </nav>
            {vue === "accueil" && <TableauDeBord />}
            {/* Toujours monté : un export ou une restauration en cours survit au changement d'onglet. */}
            <div hidden={vue !== "accueil"}>
              <Sauvegarde />
            </div>
            {vue === "planificateur" && <Planificateur />}
            {vue === "interventions" && (
              <>
                <Interventions />
                <Historique />
              </>
            )}
            {vue === "proprietes" && <Proprietes />}
            {vue === "guides" && <Guides />}
            {vue === "reglages" && (
              <>
                <Preferences />
                <Parametres />
              </>
            )}
          </>
        )}
      </main>
    </div>
  );
}
