import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import DemarrerIntervention from "./DemarrerIntervention";
import { I18nProvider } from "./i18n";
import Interventions from "./Interventions";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const base = {
  id: "i1",
  propriete: "Maison",
  titre: "Nettoyer",
  statut: "en_cours",
  instructions: "Étape 1",
  materiel: "Gants",
  securite: "Échelle stable",
};

const monter = () =>
  render(
    <I18nProvider>
      <DemarrerIntervention o={{ id: "o1", titre: "Nettoyer" }} />
      <Interventions />
    </I18nProvider>,
  );

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  document.body.innerHTML = "";
});

it("démarre depuis une tâche et affiche les instructions", async () => {
  let liste: unknown[] = [];
  invoke.mockImplementation((cmd: string) => {
    if (cmd === "intervention_demarrer") liste = [base];
    return Promise.resolve(cmd === "intervention_lister" ? liste : "i1");
  });
  monter();
  expect(screen.queryByText("Étape 1")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Démarrer l'intervention : Nettoyer" }));
  await waitFor(() => expect(screen.getByText("Étape 1")).toBeTruthy());
  expect(invoke).toHaveBeenCalledWith("intervention_demarrer", { occurrenceId: "o1" });
  expect(screen.getByText("Échelle stable")).toBeTruthy();
});

it("interrompt puis reprend, instructions masquées en pause", async () => {
  let statut = "en_cours";
  invoke.mockImplementation((cmd: string) => {
    if (cmd === "intervention_interrompre") statut = "interrompue";
    if (cmd === "intervention_reprendre") statut = "en_cours";
    return Promise.resolve(cmd === "intervention_lister" ? [{ ...base, statut }] : undefined);
  });
  monter();
  fireEvent.click(await screen.findByRole("button", { name: "Interrompre : Nettoyer" }));
  fireEvent.click(await screen.findByRole("button", { name: "Reprendre : Nettoyer" }));
  await waitFor(() => expect(screen.getByText("Étape 1")).toBeTruthy());
  expect(invoke).toHaveBeenCalledWith("intervention_interrompre", { id: "i1" });
  expect(invoke).toHaveBeenCalledWith("intervention_reprendre", { id: "i1" });
});

it("termine une intervention avec date, durée et coûts en centimes", async () => {
  invoke.mockImplementation((cmd: string) =>
    Promise.resolve(cmd === "intervention_lister" ? [base] : "r1"),
  );
  monter();
  fireEvent.click(
    await screen.findByRole("button", { name: "Terminer l'intervention : Nettoyer" }),
  );
  fireEvent.change(screen.getByLabelText("Date effective"), { target: { value: "2026-01-05" } });
  fireEvent.change(screen.getByLabelText("Durée réelle (min)"), { target: { value: "45" } });
  fireEvent.change(screen.getByLabelText("Coût total (€)"), { target: { value: "12,50" } });
  fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith("intervention_terminer", {
      id: "i1",
      saisie: { realiseeLe: "2026-01-05", dureeMin: 45, coutCents: 1250 },
    }),
  );
});

it("refuse une saisie non numérique sans appeler Rust", async () => {
  invoke.mockImplementation((cmd: string) =>
    Promise.resolve(cmd === "intervention_lister" ? [base] : "r1"),
  );
  monter();
  fireEvent.click(
    await screen.findByRole("button", { name: "Terminer l'intervention : Nettoyer" }),
  );
  fireEvent.change(screen.getByLabelText("Durée réelle (min)"), { target: { value: "abc" } });
  fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
  expect((await screen.findByRole("alert")).textContent).toBe("Durée ou coût invalide.");
  expect(invoke).not.toHaveBeenCalledWith("intervention_terminer", expect.anything());
});

it("relaie l'erreur de démarrage", async () => {
  invoke.mockImplementation((cmd: string) =>
    cmd === "intervention_demarrer" ? Promise.reject("Déjà démarrée") : Promise.resolve([]),
  );
  monter();
  fireEvent.click(screen.getByRole("button", { name: "Démarrer l'intervention : Nettoyer" }));
  await waitFor(() => expect(screen.getByRole("alert").textContent).toBe("Déjà démarrée"));
});
