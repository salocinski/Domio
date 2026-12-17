import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import AjoutMaintenance from "./AjoutMaintenance";
import { I18nProvider } from "./i18n";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  document.body.innerHTML = "";
  invoke.mockImplementation((c: string) => {
    if (c === "propriete_lister") return Promise.resolve([{ id: "p1", nom: "Maison" }]);
    if (c === "realisation_taches") return Promise.resolve([{ id: "t1", titre: "Nettoyer" }]);
    return Promise.resolve("r1");
  });
});

const rendre = (onAjout = vi.fn()) => {
  render(
    <I18nProvider>
      <AjoutMaintenance onAjout={onAjout} />
    </I18nProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Ajouter une maintenance déjà faite" }));
  return onAjout;
};

it("enregistre une maintenance libre avec la date, le coût en centimes et relance l'historique", async () => {
  const onAjout = rendre();
  await screen.findByRole("option", { name: "Nettoyer" });
  fireEvent.change(screen.getByLabelText("Libellé"), { target: { value: "Robinet réparé" } });
  fireEvent.change(screen.getByLabelText("Date effective"), { target: { value: "2026-03-01" } });
  fireEvent.change(screen.getByLabelText(/Coût total/), { target: { value: "12,5" } });
  fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
  await waitFor(() => expect(onAjout).toHaveBeenCalled());
  expect(invoke).toHaveBeenCalledWith("realisation_creer", {
    saisie: {
      proprieteId: "p1",
      tacheId: null,
      libelle: "Robinet réparé",
      realiseeLe: "2026-03-01",
      dureeMin: null,
      coutCents: 1250,
      commentaire: null,
    },
  });
});

it("lie une tâche du catalogue et affiche l'erreur de fond", async () => {
  invoke.mockImplementation((c: string) =>
    c === "realisation_creer"
      ? Promise.reject("La date effective ne peut pas être dans le futur.")
      : Promise.resolve(
          c === "propriete_lister"
            ? [{ id: "p1", nom: "Maison" }]
            : [{ id: "t1", titre: "Nettoyer" }],
        ),
  );
  const onAjout = rendre();
  await screen.findByRole("option", { name: "Nettoyer" });
  fireEvent.change(screen.getByLabelText("Tâche"), { target: { value: "t1" } });
  fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
  expect((await screen.findByRole("alert")).textContent).toMatch(/futur/);
  expect(onAjout).not.toHaveBeenCalled();
  expect(invoke).toHaveBeenCalledWith(
    "realisation_creer",
    expect.objectContaining({ saisie: expect.objectContaining({ tacheId: "t1", libelle: null }) }),
  );
});
