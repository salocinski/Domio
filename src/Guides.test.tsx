import { render, screen, waitFor, fireEvent } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import Guides, { FicheGuide, type Guide } from "./Guides";
import { I18nProvider } from "./i18n";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const guide: Guide = {
  id: "t1",
  titre: "Nettoyer les gouttières",
  description: null,
  objectif: null,
  materiel: "Échelle, gants",
  dureeMinutes: 45,
  competence: "debutant",
  recours: "obligatoire",
  etapes: ["Retirer les feuilles.", "Vérifier l'écoulement."],
  precautions: "Échelle stable.",
  erreursFrequentes: "",
  recoursCriteres: "Toit en pente forte : professionnel.",
};

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  document.body.innerHTML = "";
});

it("affiche toutes les rubriques, signale celles qui manquent et les critères de recours", () => {
  render(
    <I18nProvider>
      <FicheGuide guide={guide} />
    </I18nProvider>,
  );
  expect(screen.getAllByRole("listitem")).toHaveLength(2);
  expect(screen.getByText("Échelle stable.")).toBeTruthy();
  expect(screen.getByText("Erreurs fréquentes")).toBeTruthy();
  expect(screen.getAllByText("Non renseigné", { exact: false }).length).toBe(2); // objectif et erreurs
  expect(screen.getByText("45 min", { exact: false })).toBeTruthy();
  expect(screen.getByText("Toit en pente forte : professionnel.", { exact: false })).toBeTruthy();
});

it("liste les guides puis charge celui qui est choisi", async () => {
  invoke.mockImplementation((cmd: string) =>
    Promise.resolve(
      cmd === "guide_lister"
        ? [
            {
              id: "t1",
              titre: "Nettoyer les gouttières",
              categorie: "toiture_gouttieres",
              saison: "printemps",
            },
            {
              id: "t2",
              titre: "Tester les détecteurs",
              categorie: "electricite_securite",
              saison: null,
            },
          ]
        : guide,
    ),
  );
  render(
    <I18nProvider>
      <Guides />
    </I18nProvider>,
  );
  const carte = await screen.findByRole("button", { name: /Nettoyer les gouttières/ });
  expect(carte.getAttribute("aria-pressed")).toBe("false");
  fireEvent.click(carte);
  await waitFor(() => expect(screen.getByRole("article")).toBeTruthy());
  expect(invoke).toHaveBeenCalledWith("guide_lire", { id: "t1", langue: "fr" });
  expect(carte.getAttribute("aria-pressed")).toBe("true");
});

it("filtre les cartes par saison ; un guide sans saison reste sous « Toutes »", async () => {
  invoke.mockResolvedValue([
    { id: "t1", titre: "Gouttières", categorie: "toiture_gouttieres", saison: "printemps" },
    { id: "t2", titre: "Détecteurs", categorie: "electricite_securite", saison: null },
  ]);
  render(
    <I18nProvider>
      <Guides />
    </I18nProvider>,
  );
  await screen.findByRole("button", { name: /Gouttières/ });
  expect(screen.getByRole("button", { name: /Détecteurs/ }).textContent).toContain("Toute l'année");
  fireEvent.click(screen.getByRole("button", { name: "Hiver" }));
  expect(screen.queryByRole("button", { name: /Gouttières/ })).toBeNull();
  expect(screen.queryByRole("button", { name: /Détecteurs/ })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Printemps" }));
  expect(screen.getByRole("button", { name: /Gouttières/ })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Toutes" }));
  expect(screen.getByRole("button", { name: /Détecteurs/ })).toBeTruthy();
});

it("indique l'absence de guide", async () => {
  invoke.mockResolvedValue([]);
  render(
    <I18nProvider>
      <Guides />
    </I18nProvider>,
  );
  expect(await screen.findByText("Aucun guide disponible pour l'instant.")).toBeTruthy();
});
