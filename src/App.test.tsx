import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import App from "./App";
import { I18nProvider } from "./i18n";
import { INTERVENTION_DEMARREE } from "./Interventions";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("domio.onboarding", '{"etape":0,"termine":true}');
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  invoke.mockResolvedValue([]);
});

afterEach(cleanup);

it("affiche le titre de l'application", () => {
  render(
    <I18nProvider>
      <App />
    </I18nProvider>,
  );
  expect(screen.getByRole("heading", { name: "Domio" })).toBeTruthy();
});

it("applique l'en-tête de marque, la signature et le sélecteur de langue", () => {
  render(
    <I18nProvider>
      <App />
    </I18nProvider>,
  );
  expect(screen.getByRole("banner")).toBeTruthy();
  expect(screen.getByText("Prenez soin de votre chez-vous.")).toBeTruthy();
  expect(screen.getByRole("combobox", { name: "Langue" })).toBeTruthy();
  expect(document.querySelector(".logo-domio")).toBeTruthy();
});

it("ne charge les guides qu'après l'ouverture du menu dédié", () => {
  render(
    <I18nProvider>
      <App />
    </I18nProvider>,
  );
  expect(screen.queryByRole("heading", { name: "Guides d'entretien" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Guides d'entretien" }));
  expect(screen.getByRole("heading", { name: "Guides d'entretien" })).toBeTruthy();
});

it("traduit la signature et le menu des guides en anglais", () => {
  localStorage.setItem("domio.langue", "en");
  render(
    <I18nProvider>
      <App />
    </I18nProvider>,
  );
  expect(screen.getByText("Take care of your home.")).toBeTruthy();
  expect(screen.getByRole("combobox", { name: "Language" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Maintenance guides" }));
  expect(screen.getByRole("heading", { name: "Maintenance guides" })).toBeTruthy();
});

it("range chaque bloc dans un onglet et ouvre les interventions au démarrage de l'une d'elles", async () => {
  // Avec une propriété : plusieurs blocs ne s'affichent pas sans donnée.
  const maison = {
    id: "p1",
    nom: "Maison",
    typeLogement: "maison",
    composants: 0,
    aFaire: 0,
    enRetard: 0,
  };
  invoke.mockImplementation((c: string) =>
    Promise.resolve(c === "propriete_lister" || c === "propriete_synthese" ? [maison] : []),
  );
  render(
    <I18nProvider>
      <App />
    </I18nProvider>,
  );
  const present = (id: string) => document.getElementById(`titre-${id}`) !== null;
  const ouvrir = (nom: string) => fireEvent.click(screen.getByRole("button", { name: nom }));
  for (const [onglet, ids] of [
    ["Accueil", ["sauvegarde", "tableau"]],
    ["Planificateur", ["planificateur"]],
    // La section des interventions en cours ne s'affiche que s'il y en a.
    ["Interventions", ["historique"]],
    ["Propriétés", ["proprietes"]],
    ["Réglages", ["preferences", "telegram"]],
  ] as const) {
    ouvrir(onglet);
    await waitFor(() => expect(ids.filter((i) => !present(i))).toEqual([]));
    expect(screen.getByRole("button", { name: onglet }).getAttribute("aria-current")).toBe("page");
    // La sauvegarde reste montée, masquée hors de l'accueil.
    expect(document.getElementById("titre-sauvegarde")!.closest("[hidden]") === null).toBe(
      onglet === "Accueil",
    );
  }
  act(() => void window.dispatchEvent(new Event(INTERVENTION_DEMARREE)));
  expect(screen.getByRole("button", { name: "Interventions" }).getAttribute("aria-current")).toBe(
    "page",
  );
});
