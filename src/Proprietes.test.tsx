import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "./i18n";
import Proprietes, { versSaisie } from "./Proprietes";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const maison = {
  id: "p1",
  nom: "Maison",
  typeLogement: "maison",
  adresse: "1 rue A",
  region: "06",
  anneeConstruction: 1990,
  superficieM2: null,
  etages: null,
  sousSol: null,
  terrainM2: null,
  notes: null,
};

const rendre = () =>
  render(
    <I18nProvider>
      <Proprietes />
    </I18nProvider>,
  );

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  document.body.innerHTML = "";
});

it("convertit le formulaire : vide devient null, nombres convertis", () => {
  const s = versSaisie({
    nom: " X ",
    typeLogement: "condo",
    adresse: "  ",
    region: "",
    anneeConstruction: "1985",
    superficieM2: "",
    etages: "2",
    sousSol: "fini",
    terrainM2: "",
    notes: "",
  });
  expect(s).toMatchObject({
    adresse: null,
    region: null,
    anneeConstruction: 1985,
    etages: 2,
    terrainM2: null,
  });
});

it("crée une propriété avec les champs saisis puis recharge la liste", async () => {
  let creee = false;
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "propriete_creer") creee = true;
    return cmd === "propriete_lister" ? (creee ? [maison] : []) : maison;
  });
  rendre();
  await screen.findByText("Aucune propriété pour l'instant.");
  fireEvent.click(screen.getByText("Ajouter une propriété"));
  fireEvent.change(screen.getByLabelText("Nom"), { target: { value: "Maison" } });
  fireEvent.change(screen.getByLabelText("Type de logement"), { target: { value: "jumelee" } });
  fireEvent.change(screen.getByLabelText("Année de construction"), { target: { value: "1990" } });
  fireEvent.click(screen.getByText("Enregistrer"));
  await screen.findByText("Maison");
  expect(invoke).toHaveBeenCalledWith("propriete_creer", {
    saisie: expect.objectContaining({
      nom: "Maison",
      typeLogement: "jumelee",
      anneeConstruction: 1990,
      adresse: null,
    }),
  });
});

it("modifie une propriété existante", async () => {
  invoke.mockImplementation(async (cmd: string) =>
    cmd === "propriete_lister" ? [maison] : maison,
  );
  rendre();
  fireEvent.click(await screen.findByText("Modifier"));
  expect((screen.getByLabelText("Adresse") as HTMLInputElement).value).toBe("1 rue A");
  fireEvent.change(screen.getByLabelText("Nom"), { target: { value: "Chalet" } });
  fireEvent.click(screen.getByText("Enregistrer"));
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith("propriete_modifier", {
      id: "p1",
      saisie: expect.objectContaining({ nom: "Chalet", region: "06" }),
    }),
  );
});

it("ne supprime qu'après confirmation", async () => {
  invoke.mockImplementation(async (cmd: string) =>
    cmd === "propriete_lister" ? [maison] : undefined,
  );
  rendre();
  fireEvent.click(await screen.findByText("Supprimer"));
  expect(invoke).not.toHaveBeenCalledWith("propriete_supprimer", expect.anything());
  fireEvent.click(screen.getByText("Confirmer la suppression de Maison"));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("propriete_supprimer", { id: "p1" }));
});

it("affiche l'erreur de validation renvoyée par le backend et garde le formulaire", async () => {
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "propriete_creer") throw "Étages : valeur entre 1 et 20 attendue.";
    return [];
  });
  rendre();
  fireEvent.click(await screen.findByText("Ajouter une propriété"));
  fireEvent.change(screen.getByLabelText("Nom"), { target: { value: "M" } });
  fireEvent.click(screen.getByText("Enregistrer"));
  await screen.findByText("Étages : valeur entre 1 et 20 attendue.");
  expect(screen.getByLabelText("Nom")).toBeTruthy();
});
