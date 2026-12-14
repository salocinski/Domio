import { useI18n } from "./i18n";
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

export default function App() {
  const { t } = useI18n();
  return (
    <main>
      <h1>Domio</h1>
      <p>{t("app.sousTitre")}</p>
      <SelecteurLangue />
      <Sauvegarde />
      <Preferences />
      <TableauDeBord />
      <Planificateur />
      <Guides />
      <Interventions />
      <Historique />
      <Proprietes />
      <Parametres />
    </main>
  );
}
