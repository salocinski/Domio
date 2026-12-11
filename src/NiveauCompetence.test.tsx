import { render, screen } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { I18nProvider } from "./i18n";
import NiveauCompetence, { modeGuideAutorise, niveauEffectif } from "./NiveauCompetence";

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("domio.langue", "fr");
  document.body.innerHTML = "";
});

it("le recours à un professionnel prime sur la compétence", () => {
  expect(niveauEffectif("avance", "aucun")).toBe("avance");
  expect(niveauEffectif("debutant", "recommande")).toBe("pro_recommande");
  expect(niveauEffectif("debutant", "obligatoire")).toBe("pro_obligatoire");
});

it("seul « professionnel obligatoire » bloque le mode guidé", () => {
  expect(modeGuideAutorise("pro_obligatoire")).toBe(false);
  for (const n of ["debutant", "intermediaire", "avance", "pro_recommande"] as const)
    expect(modeGuideAutorise(n)).toBe(true);
});

it("affiche le niveau, les critères et le blocage", () => {
  const { unmount } = render(
    <I18nProvider>
      <NiveauCompetence
        competence="debutant"
        recours="obligatoire"
        criteres="Gaz : technicien certifié."
      />
    </I18nProvider>,
  );
  expect(screen.getByText("Professionnel obligatoire", { exact: false })).toBeTruthy();
  expect(screen.getByText("Gaz : technicien certifié.", { exact: false })).toBeTruthy();
  expect(screen.getByRole("alert")).toBeTruthy();
  unmount();
  render(
    <I18nProvider>
      <NiveauCompetence competence="intermediaire" recours="aucun" />
    </I18nProvider>,
  );
  expect(screen.getByText("Intermédiaire", { exact: false })).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();
});
