import { useState } from "react";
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
import Interventions from "./Interventions";
import Historique from "./Historique";
import Onboarding, { ETAPES } from "./Onboarding";
import { lireOnboarding } from "./etatOnboarding";

export default function App() {
  const { t } = useI18n();
  const [termine, setTermine] = useState(() => lireOnboarding(ETAPES.length).termine);
  const [vue, setVue] = useState<"accueil" | "guides">("accueil");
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
              <button
                type="button"
                className="btn-segmente"
                aria-current={vue === "accueil" ? "page" : undefined}
                onClick={() => setVue("accueil")}
              >
                {t("nav.accueil")}
              </button>
              <button
                type="button"
                className="btn-segmente"
                aria-current={vue === "guides" ? "page" : undefined}
                onClick={() => setVue("guides")}
              >
                {t("nav.guides")}
              </button>
            </nav>
            {vue === "guides" ? (
              <Guides />
            ) : (
              <>
                <Sauvegarde />
                <Preferences />
                <TableauDeBord />
                <Planificateur />
                <Interventions />
                <Historique />
                <Proprietes />
                <Parametres />
              </>
            )}
          </>
        )}
      </main>
    </div>
  );
}
