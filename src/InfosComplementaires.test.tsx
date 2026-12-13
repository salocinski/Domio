import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "./i18n";
import InfosComplementaires from "./InfosComplementaires";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const rendre = () =>
  render(
    <I18nProvider>
      <InfosComplementaires proprieteId="p1" />
    </I18nProvider>,
  );

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  document.body.innerHTML = "";
});

it("s'affiche vide sans bloquer l'usage et préremplit les rubriques connues", async () => {
  invoke.mockResolvedValue([{ rubrique: "toiture", detail: "Bardeaux", annee: 2015, notes: null }]);
  rendre();
  await screen.findByText("1 rubrique(s) renseignée(s) sur 9");
  const toit = within(screen.getByRole("group", { name: "Toiture" }));
  expect((toit.getByLabelText("Type ou détails") as HTMLInputElement).value).toBe("Bardeaux");
  const chauffage = within(screen.getByRole("group", { name: "Chauffage" }));
  expect((chauffage.getByLabelText("Type ou détails") as HTMLInputElement).value).toBe("");
});

it("enregistre une rubrique : vide devient null, année convertie", async () => {
  invoke.mockResolvedValue([]);
  rendre();
  await screen.findByText("0 rubrique(s) renseignée(s) sur 9");
  const g = within(screen.getByRole("group", { name: "Chauffage" }));
  fireEvent.change(g.getByLabelText("Type ou détails"), { target: { value: " Électrique " } });
  fireEvent.change(g.getByLabelText("Année d'installation ou de remplacement"), {
    target: { value: "2020" },
  });
  fireEvent.click(g.getByText("Enregistrer la rubrique"));
  await vi.waitFor(() =>
    expect(invoke).toHaveBeenCalledWith("propriete_info_enregistrer", {
      id: "p1",
      rubrique: "chauffage",
      saisie: { detail: "Électrique", annee: 2020, notes: null },
    }),
  );
});

it("affiche l'erreur de validation du backend", async () => {
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "propriete_info_enregistrer") throw "Année : valeur entre 1600 et 2026 attendue.";
    return [];
  });
  rendre();
  const g = within(await screen.findByRole("group", { name: "Toiture" }));
  fireEvent.change(g.getByLabelText("Année d'installation ou de remplacement"), {
    target: { value: "1500" },
  });
  fireEvent.click(g.getByText("Enregistrer la rubrique"));
  await screen.findByText("Année : valeur entre 1600 et 2026 attendue.");
});
