import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import AjoutTache from "./AjoutTache";
import { I18nProvider } from "./i18n";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const onAjout = vi.fn();
beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  onAjout.mockReset();
  document.body.innerHTML = "";
});

const ouvrir = async () => {
  render(
    <I18nProvider>
      <AjoutTache proprieteId="p" onAjout={onAjout} />
    </I18nProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Créer une tâche" }));
  await screen.findByRole("option", { name: "Extérieur" });
  fireEvent.change(screen.getByLabelText("Nom de la tâche"), {
    target: { value: "Nettoyer le spa" },
  });
};

const repondre = (creation: () => Promise<unknown>) =>
  invoke.mockImplementation((cmd: string) =>
    cmd === "categories_lister" ? Promise.resolve([{ id: "k", libelle: "Extérieur" }]) : creation(),
  );

it("envoie la tâche avec sa fréquence et sa saison puis ferme le formulaire", async () => {
  repondre(() => Promise.resolve("perso-1"));
  await ouvrir();
  fireEvent.change(screen.getByLabelText("Tous les"), { target: { value: "2" } });
  fireEvent.change(screen.getByLabelText("Unité"), { target: { value: "semaine" } });
  fireEvent.change(screen.getByLabelText("Saison"), { target: { value: "ete" } });
  fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
  await waitFor(() => expect(onAjout).toHaveBeenCalled());
  expect(invoke).toHaveBeenCalledWith("tache_perso_creer", {
    saisie: {
      proprieteId: "p",
      titre: "Nettoyer le spa",
      categorieId: "k",
      frequenceValeur: 2,
      frequenceUnite: "semaine",
      saison: "ete",
    },
  });
  expect(screen.queryByRole("form")).toBeNull();
});

it("affiche le refus du moteur et garde la saisie", async () => {
  repondre(() => Promise.reject("Catégorie inconnue."));
  await ouvrir();
  fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
  expect((await screen.findByRole("alert")).textContent).toBe("Catégorie inconnue.");
  expect((screen.getByLabelText("Nom de la tâche") as HTMLInputElement).value).toBe(
    "Nettoyer le spa",
  );
  expect(onAjout).not.toHaveBeenCalled();
});
