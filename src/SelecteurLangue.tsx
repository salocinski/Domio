import { LANGUES, useI18n, type Langue } from "./i18n";

export default function SelecteurLangue() {
  const { langue, setLangue, t } = useI18n();
  return (
    <label className="selecteur-langue">
      {t("langue.libelle")}
      <select value={langue} onChange={(e) => setLangue(e.currentTarget.value as Langue)}>
        {LANGUES.map((l) => (
          <option key={l} value={l}>
            {l.toUpperCase()}
          </option>
        ))}
      </select>
    </label>
  );
}
