import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { Rafraichir } from "./EditionEcheance";
import { I18nProvider } from "./i18n";
import StatutOccurrence from "./StatutOccurrence";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const rafraichir = vi.fn();
const monter = (statut: string) => {
  document.body.innerHTML = "";
  render(
    <I18nProvider>
      <Rafraichir.Provider value={rafraichir}>
        <StatutOccurrence o={{ id: "o1", titre: "Nettoyer", statut }} />
      </Rafraichir.Provider>
    </I18nProvider>,
  );
  return screen.getByLabelText("Statut de Nettoyer") as HTMLSelectElement;
};

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  rafraichir.mockReset();
});

it("change le statut puis rafraîchit", async () => {
  invoke.mockResolvedValue(undefined);
  const s = monter("a_faire");
  expect(Array.from(s.options).map((x) => x.value)).toEqual(["a_faire", "planifiee", "terminee"]);
  fireEvent.change(s, { target: { value: "terminee" } });
  await waitFor(() => expect(rafraichir).toHaveBeenCalled());
  expect(invoke).toHaveBeenCalledWith("occurrence_changer_statut", {
    id: "o1",
    statut: "terminee",
  });
});

it("affiche « reportée » sans permettre de la choisir", () => {
  const s = monter("reportee");
  expect(s.value).toBe("reportee");
  expect(s.options[0].disabled).toBe(true);
});

it("relaie l'erreur sans rafraîchir", async () => {
  invoke.mockRejectedValue("Refusé");
  fireEvent.change(monter("planifiee"), { target: { value: "a_faire" } });
  await waitFor(() => expect(screen.getByRole("alert").textContent).toBe("Refusé"));
  expect(rafraichir).not.toHaveBeenCalled();
});
