import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import Depenses from "./Depenses";
import { I18nProvider } from "./i18n";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

afterEach(cleanup);

const base = { proprieteId: "p1", propriete: "Maison", sansCout: 0 };

it("totalise par année, propriété et catégorie sans compter les coûts absents pour zéro", async () => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockResolvedValue([
    { ...base, annee: "2026", categorie: "Toiture", totalCents: 1500, sansCout: 1 },
    { ...base, annee: "2026", categorie: null, totalCents: 200 },
    { ...base, annee: "2025", categorie: "Plomberie", totalCents: null, sansCout: 1 },
  ]);
  render(
    <I18nProvider>
      <Depenses />
    </I18nProvider>,
  );
  const ligne = async (nom: string) =>
    within((await screen.findByRole("rowheader", { name: nom })).closest("tr")!).getByRole("cell")
      .textContent;
  expect(await ligne("2026")).toMatch(/17,00\s\$/);
  expect(await ligne("2025")).toBe("—");
  expect(await ligne("Maison")).toMatch(/17,00/);
  expect(await ligne("Sans catégorie")).toMatch(/2,00/);
  expect(screen.getByText("Interventions sans coût saisi, non comptées : 2")).toBeTruthy();
});
