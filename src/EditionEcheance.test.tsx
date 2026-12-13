import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import EditionEcheance, { Rafraichir } from "./EditionEcheance";
import { I18nProvider } from "./i18n";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const o = { id: "o1", titre: "Nettoyer", echeance: "2027-03-10" };
const rafraichir = vi.fn();

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  rafraichir.mockReset();
  document.body.innerHTML = "";
  render(
    <I18nProvider>
      <Rafraichir.Provider value={rafraichir}>
        <EditionEcheance o={o} />
      </Rafraichir.Provider>
    </I18nProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Modifier l'échéance de Nettoyer" }));
});

const saisir = (d: string) =>
  fireEvent.change(screen.getByLabelText("Nouvelle échéance"), { target: { value: d } });

it("modifie l'échéance vers une date antérieure, sans report", async () => {
  invoke.mockResolvedValue(undefined);
  saisir("2027-03-01");
  expect((screen.getByRole("button", { name: "Reporter" }) as HTMLButtonElement).disabled).toBe(
    true,
  );
  fireEvent.click(screen.getByRole("button", { name: "Modifier" }));
  await waitFor(() => expect(rafraichir).toHaveBeenCalled());
  expect(invoke).toHaveBeenCalledWith("occurrence_modifier_echeance", {
    id: "o1",
    echeance: "2027-03-01",
  });
});

it("reporte vers une date postérieure", async () => {
  invoke.mockResolvedValue(undefined);
  saisir("2027-04-01");
  fireEvent.click(screen.getByRole("button", { name: "Reporter" }));
  await waitFor(() => expect(rafraichir).toHaveBeenCalled());
  expect(invoke).toHaveBeenCalledWith("occurrence_reporter", { id: "o1", echeance: "2027-04-01" });
});

it("relaie l'erreur sans rafraîchir, et annule", async () => {
  invoke.mockRejectedValue("Collision");
  saisir("2027-04-01");
  fireEvent.click(screen.getByRole("button", { name: "Reporter" }));
  await waitFor(() => expect(screen.getByRole("alert").textContent).toBe("Collision"));
  expect(rafraichir).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Annuler" }));
  expect(screen.queryByRole("alert")).toBeNull();
});
