import { useI18n } from "./i18n";
import Parametres from "./Parametres";
import Sauvegarde from "./Sauvegarde";
import SelecteurLangue from "./SelecteurLangue";

export default function App() {
  const { t } = useI18n();
  return (
    <main>
      <h1>Domio</h1>
      <p>{t("app.sousTitre")}</p>
      <SelecteurLangue />
      <Sauvegarde />
      <Parametres />
    </main>
  );
}
