import { useI18n } from "./i18n";
import Preferences from "./Preferences";
import Proprietes from "./Proprietes";
import SelecteurLangue from "./SelecteurLangue";

// Étapes de configuration initiale (DOM-095) : elles réutilisent les écrans existants,
// qui enregistrent eux-mêmes leur donnée (langue au choix, propriété à la validation du formulaire, préférences à chaque réglage).

export function EtapeLangue() {
  const { t } = useI18n();
  return (
    <>
      <p>{t("ob.cfg.langue.texte")}</p>
      <SelecteurLangue />
    </>
  );
}

export function EtapePropriete() {
  const { t } = useI18n();
  return (
    <>
      <p>{t("ob.cfg.propriete.texte")}</p>
      <Proprietes />
    </>
  );
}

export function EtapePreferences() {
  const { t } = useI18n();
  return (
    <>
      <p>{t("ob.cfg.prefs.texte")}</p>
      <Preferences />
    </>
  );
}
