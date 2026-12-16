import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "./i18n";
import Onboarding, { ETAPES } from "./Onboarding";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  invoke.mockImplementation((cmd: string) =>
    Promise.resolve(cmd === "propriete_lister" ? [] : undefined),
  );
  document.body.innerHTML = "";
});

const rendre = (onTermine = () => {}) =>
  render(
    <I18nProvider>
      <Onboarding etapes={ETAPES} onTermine={onTermine} />
    </I18nProvider>,
  );
const clic = (nom: string) => fireEvent.click(screen.getByRole("button", { name: nom }));

it("langue : le choix est enregistré et change l'interface", () => {
  rendre();
  clic("Suivant");
  expect(screen.getByRole("heading", { name: "Langue" })).toBeTruthy();
  fireEvent.change(screen.getByRole("combobox"), { target: { value: "en" } });
  expect(localStorage.getItem("domio.langue")).toBe("en");
  expect(screen.getByRole("heading", { name: "Language" })).toBeTruthy();
});

it("propriété : créée à la validation du formulaire", async () => {
  rendre();
  clic("Suivant");
  clic("Suivant");
  expect(screen.getByRole("heading", { name: "Votre première propriété" })).toBeTruthy();
  clic("Ajouter une propriété");
  const nom = screen.getByLabelText("Nom");
  fireEvent.change(nom, { target: { value: "Maison" } });
  fireEvent.submit(nom.closest("form")!);
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith(
      "propriete_creer",
      expect.objectContaining({ saisie: expect.objectContaining({ nom: "Maison" }) }),
    ),
  );
});

it("préférences : réglage enregistré, puis fin de l'assistant", () => {
  const fin = vi.fn();
  rendre(fin);
  clic("Suivant");
  clic("Suivant");
  clic("Ignorer cette étape");
  expect(screen.getByRole("heading", { name: "Notifications", level: 2 })).toBeTruthy();
  fireEvent.click(screen.getAllByRole("checkbox")[0]);
  expect(invoke).toHaveBeenCalledWith("notification_planifier", expect.anything());
  clic("Suivant");
  clic("Terminer");
  expect(fin).toHaveBeenCalledOnce();
});
