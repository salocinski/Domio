import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import Composants, { versSaisie } from "./Composants";
import { I18nProvider } from "./i18n";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const types = [
  { id: "tc-toiture", code: "toiture", libelleFr: "Toiture", libelleEn: "Roof" },
  { id: "tc-chauffage", code: "chauffage", libelleFr: "Chauffage", libelleEn: "Heating" },
];
const toit = {
  id: "k1",
  typeId: "tc-toiture",
  libelle: "Toit principal",
  description: null,
  marque: null,
  modele: null,
  dateInstallation: "2020-03-15",
  dateRemplacement: null,
  dureeVieAns: 25,
  statut: "en_service",
  remplacementPrevu: "2045-03-15",
};

const rendre = () =>
  render(
    <I18nProvider>
      <Composants proprieteId="p1" nom="Maison" />
    </I18nProvider>,
  );

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  document.body.innerHTML = "";
});

it("convertit le formulaire : vide devient null, durée convertie", () => {
  const s = versSaisie("p1", {
    typeId: "tc-toiture",
    libelle: " X ",
    description: "",
    marque: "  ",
    modele: "",
    dateInstallation: "2020-01-01",
    dateRemplacement: "",
    dureeVieAns: "15",
    statut: "en_service",
  });
  expect(s).toMatchObject({
    proprieteId: "p1",
    marque: null,
    dateRemplacement: null,
    dureeVieAns: 15,
  });
});

it("crée un composant rattaché à la propriété puis recharge la liste", async () => {
  let cree = false;
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "composant_creer") cree = true;
    if (cmd === "type_composant_lister") return types;
    return cmd === "composant_lister" ? (cree ? [toit] : []) : toit;
  });
  rendre();
  await screen.findByText("Aucun composant pour l'instant.");
  fireEvent.click(screen.getByText("Ajouter un composant"));
  fireEvent.change(screen.getByLabelText("Libellé"), { target: { value: "Toit principal" } });
  fireEvent.change(screen.getByLabelText("Durée de vie indicative (années)"), {
    target: { value: "25" },
  });
  fireEvent.click(screen.getByText("Enregistrer"));
  await screen.findByText("Toit principal");
  expect(screen.getByText(/Remplacement prévu : 2045-03-15/)).toBeTruthy();
  expect(invoke).toHaveBeenCalledWith("composant_creer", {
    saisie: expect.objectContaining({ proprieteId: "p1", typeId: "tc-toiture", dureeVieAns: 25 }),
  });
});

it("modifie puis ne supprime qu'après confirmation", async () => {
  invoke.mockImplementation(async (cmd: string) =>
    cmd === "type_composant_lister" ? types : cmd === "composant_lister" ? [toit] : toit,
  );
  rendre();
  fireEvent.click(await screen.findByText("Modifier"));
  fireEvent.change(screen.getByLabelText("Statut"), { target: { value: "a_remplacer" } });
  fireEvent.click(screen.getByText("Enregistrer"));
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith("composant_modifier", {
      id: "k1",
      saisie: expect.objectContaining({ statut: "a_remplacer" }),
    }),
  );
  fireEvent.click(await screen.findByText("Supprimer"));
  expect(invoke).not.toHaveBeenCalledWith("composant_supprimer", expect.anything());
  fireEvent.click(screen.getByText("Confirmer la suppression du composant"));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("composant_supprimer", { id: "k1" }));
});

it("affiche l'erreur de validation du backend et garde le formulaire", async () => {
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "composant_creer") throw "Durée de vie : valeur entre 1 et 200 ans attendue.";
    return cmd === "type_composant_lister" ? types : [];
  });
  rendre();
  fireEvent.click(await screen.findByText("Ajouter un composant"));
  fireEvent.click(screen.getByText("Enregistrer"));
  await screen.findByText("Durée de vie : valeur entre 1 et 200 ans attendue.");
  expect(screen.getByLabelText("Statut")).toBeTruthy();
});
