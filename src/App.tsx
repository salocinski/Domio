import { invoke } from "@tauri-apps/api/core";
import { Fragment, useEffect, useState } from "react";
import Corbeille, { AnnulerSuppression } from "./Corbeille";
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
import { lirePreferences } from "./prefsNotif";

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
  // Une restauration remonte la vue pour relire ses données.
  const [rev, setRev] = useState(0);
  // Réponses Telegram « fait » / « reporter » (DOM-109) : seulement avec le consentement.
  useEffect(() => {
    if (!lirePreferences().consentement) return;
    invoke<number>("telegram_reponses")
      .then((n) => n > 0 && setRev((r) => r + 1))
      .catch(() => {}); // Hors ligne : relues au prochain lancement (consigné au journal).
  }, []);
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
            <AnnulerSuppression onRestaure={() => setRev((n) => n + 1)} />
            {vue === "accueil" && <TableauDeBord key={`accueil-${rev}`} />}
            {/* Toujours monté : un export ou une restauration en cours survit au changement d'onglet. */}
            <div hidden={vue !== "accueil"}>
              <Sauvegarde />
            </div>
            <Fragment key={rev}>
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
                  <Corbeille />
                </>
              )}
            </Fragment>
          </>
        )}
      </main>
    </div>
  );
}
