import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import Historique from "./Historique";
import { I18nProvider } from "./i18n";
import SuiviIntervention from "./SuiviIntervention";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const suivi = {
  commentaires: [{ id: "k1", texte: "Joint remplacé", createdAt: "2026-01-05T10:00:00Z" }],
  photos: [{ id: "p1", nom: "vue.jpg", taille: 12, createdAt: "2026-01-05T10:05:00Z" }],
};

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  document.body.innerHTML = "";
});

it("affiche commentaires et photos, ajoute un commentaire et ouvre une photo", async () => {
  invoke.mockImplementation((cmd: string) => Promise.resolve(cmd === "suivi_lire" ? suivi : null));
  render(
    <I18nProvider>
      <SuiviIntervention occurrenceId="o1" />
    </I18nProvider>,
  );
  expect(await screen.findByText("Joint remplacé")).toBeTruthy();
  expect(screen.getByText(/vue\.jpg/)).toBeTruthy();
  const ajouter = screen.getByRole("button", {
    name: "Ajouter le commentaire",
  }) as HTMLButtonElement;
  expect(ajouter.disabled).toBe(true);
  fireEvent.change(screen.getByLabelText("Commentaire"), { target: { value: "RAS" } });
  fireEvent.click(ajouter);
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith("suivi_commenter", { occurrenceId: "o1", texte: "RAS" }),
  );
  fireEvent.click(screen.getByRole("button", { name: "Ouvrir la photo vue.jpg" }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("suivi_photo_ouvrir", { id: "p1" }));
  fireEvent.click(screen.getByRole("button", { name: "Ajouter une photo" }));
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith("suivi_photo_ajouter", { occurrenceId: "o1" }),
  );
});

it("relaie l'erreur de Rust", async () => {
  invoke.mockImplementation((cmd: string) =>
    cmd === "suivi_commenter" ? Promise.reject("Commentaire vide.") : Promise.resolve(suivi),
  );
  render(
    <I18nProvider>
      <SuiviIntervention occurrenceId="o1" />
    </I18nProvider>,
  );
  fireEvent.change(await screen.findByLabelText("Commentaire"), { target: { value: "x" } });
  fireEvent.click(screen.getByRole("button", { name: "Ajouter le commentaire" }));
  expect((await screen.findByRole("alert")).textContent).toBe("Commentaire vide.");
});

it("l'historique montre le suivi en lecture seule", async () => {
  invoke.mockImplementation((cmd: string) =>
    Promise.resolve(
      cmd === "historique_lister"
        ? [
            {
              id: "r1",
              occurrenceId: "o1",
              propriete: "Maison",
              titre: "Nettoyer",
              realiseeLe: "2026-01-05",
              dureeMin: 45,
              coutCents: null,
              commentaire: null,
            },
          ]
        : suivi,
    ),
  );
  render(
    <I18nProvider>
      <Historique />
    </I18nProvider>,
  );
  expect(await screen.findByText("Nettoyer")).toBeTruthy();
  expect(await screen.findByText("Joint remplacé")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Ajouter une photo" })).toBeNull();
  expect(screen.getByText(/45 min/)).toBeTruthy();
});
