import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import Historique from "./Historique";
import { I18nProvider } from "./i18n";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const r = {
  id: "r1",
  occurrenceId: "o1",
  proprieteId: "p1",
  tacheId: "t1",
  propriete: "Maison",
  titre: "Nettoyer",
  realiseeLe: "2026-01-05",
  dureeMin: null,
  coutCents: 1500,
  commentaire: null,
};
const date = "2026-01-05T10:00:00Z";

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  invoke.mockImplementation((c: string) => {
    if (c === "historique_lister") return Promise.resolve([r]);
    if (c !== "suivi_lire") return Promise.resolve([]);
    return Promise.resolve({
      commentaires: [{ id: "k1", texte: "fait", createdAt: date }],
      photos: [{ id: "f1", nom: "vue.png", taille: 1, createdAt: date }],
    });
  });
  document.body.innerHTML = "";
});

const afficher = () =>
  render(
    <I18nProvider>
      <Historique />
    </I18nProvider>,
  );
const lectures = () => invoke.mock.calls.filter(([c]) => c === "historique_lister").length;
const nom = "l'intervention : Nettoyer du 2026-01-05";

it("corrige une intervention puis relit la liste et le bilan", async () => {
  afficher();
  fireEvent.click(await screen.findByRole("button", { name: `Modifier ${nom}` }));
  fireEvent.change(screen.getByLabelText("Coût total ($)"), { target: { value: "20,5" } });
  const avant = lectures();
  fireEvent.click(screen.getByRole("button", { name: "Enregistrer" }));
  expect(await screen.findByText("Intervention corrigée.")).toBeTruthy();
  expect(invoke).toHaveBeenCalledWith("realisation_modifier", {
    id: "r1",
    saisie: { realiseeLe: "2026-01-05", dureeMin: null, coutCents: 2050, commentaire: null },
  });
  await waitFor(() => expect(lectures()).toBeGreaterThan(avant));
});

it("ne supprime qu'après confirmation, annulable au clavier", async () => {
  afficher();
  const bouton = await screen.findByRole("button", { name: `Supprimer ${nom}` });
  fireEvent.click(bouton);
  fireEvent.keyDown(screen.getByRole("alertdialog"), { key: "Escape" });
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(document.activeElement).toBe(bouton);
  expect(invoke).not.toHaveBeenCalledWith("realisation_supprimer", { id: "r1" });
  fireEvent.click(bouton);
  fireEvent.click(screen.getByRole("button", { name: "Supprimer définitivement" }));
  expect(await screen.findByText("Intervention supprimée.")).toBeTruthy();
  expect(invoke).toHaveBeenCalledWith("realisation_supprimer", { id: "r1" });
});

it("retire une photo après confirmation, seulement en correction", async () => {
  afficher();
  await screen.findByText("vue.png", { exact: false });
  expect(screen.queryByRole("button", { name: "Supprimer la photo vue.png" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: `Modifier ${nom}` }));
  fireEvent.click(screen.getByRole("button", { name: "Supprimer la photo vue.png" }));
  fireEvent.click(screen.getByRole("button", { name: "Confirmer la suppression" }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("suivi_photo_supprimer", { id: "f1" }));
});
