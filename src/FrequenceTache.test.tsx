import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { Rafraichir } from "./EditionEcheance";
import FrequenceTache from "./FrequenceTache";
import { I18nProvider } from "./i18n";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const rafraichir = vi.fn();
const catalogue = { valeur: 1, unite: "annee" };
let personnalisee: unknown = null;

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  personnalisee = null;
  invoke.mockReset();
  invoke.mockImplementation((cmd: string) =>
    Promise.resolve(cmd === "tache_frequence_lire" ? { catalogue, personnalisee } : undefined),
  );
  rafraichir.mockReset();
  document.body.innerHTML = "";
  render(
    <I18nProvider>
      <Rafraichir.Provider value={rafraichir}>
        <FrequenceTache o={{ id: "o1", tacheId: "t1", titre: "Nettoyer" }} />
      </Rafraichir.Provider>
    </I18nProvider>,
  );
});

const ouvrir = async () => {
  fireEvent.click(screen.getByRole("button", { name: "Changer la fréquence de Nettoyer" }));
  return (await screen.findByLabelText("Tous les")) as HTMLInputElement;
};
const bouton = (name: string) => screen.getByRole("button", { name }) as HTMLButtonElement;

it("préremplit avec le catalogue, refuse une valeur hors bornes puis enregistre", async () => {
  const champ = await ouvrir();
  expect(champ.value).toBe("1");
  expect(screen.queryByRole("button", { name: "Revenir au catalogue" })).toBeNull();
  for (const v of ["0", "1000", "1.5", ""]) {
    fireEvent.change(champ, { target: { value: v } });
    expect(bouton("Enregistrer").disabled).toBe(true);
  }
  fireEvent.change(champ, { target: { value: "3" } });
  fireEvent.change(screen.getByLabelText("Unité"), { target: { value: "mois" } });
  fireEvent.click(bouton("Enregistrer"));
  await waitFor(() => expect(rafraichir).toHaveBeenCalled());
  expect(invoke).toHaveBeenCalledWith("tache_frequence_definir", {
    occurrenceId: "o1",
    frequence: { valeur: 3, unite: "mois" },
  });
});

it("revient à la fréquence du catalogue", async () => {
  personnalisee = { valeur: 3, unite: "mois" };
  expect((await ouvrir()).value).toBe("3");
  fireEvent.click(bouton("Revenir au catalogue"));
  await waitFor(() => expect(rafraichir).toHaveBeenCalled());
  expect(invoke).toHaveBeenCalledWith("tache_frequence_definir", {
    occurrenceId: "o1",
    frequence: null,
  });
});

it("ne parle pas de catalogue pour une tâche personnelle", async () => {
  document.body.innerHTML = "";
  render(
    <I18nProvider>
      <FrequenceTache o={{ id: "o2", tacheId: "perso-1", titre: "Spa" }} />
    </I18nProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Changer la fréquence de Spa" }));
  expect(await screen.findByText(/Fréquence de la tâche/)).toBeTruthy();
  expect(screen.queryByText(/cette propriété/)).toBeNull();
});

it("affiche l'erreur sans rafraîchir", async () => {
  await ouvrir();
  invoke.mockRejectedValue("Refusé");
  fireEvent.click(bouton("Enregistrer"));
  await waitFor(() => expect(screen.getByRole("alert").textContent).toBe("Refusé"));
  expect(rafraichir).not.toHaveBeenCalled();
});
