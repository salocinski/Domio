import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "./i18n";
import Corbeille, { AnnulerSuppression, signalerSuppression } from "./Corbeille";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const ENTREE = {
  id: "e1",
  genre: "document",
  titre: "facture.pdf",
  detail: null,
  supprimeLe: "2026-12-26T12:00:00Z",
};

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  invoke.mockImplementation((cmd: string) =>
    Promise.resolve(cmd === "corbeille_lister" ? [ENTREE] : undefined),
  );
});

it("propose d'annuler la dernière suppression", async () => {
  const onRestaure = vi.fn();
  render(
    <I18nProvider>
      <AnnulerSuppression onRestaure={onRestaure} />
    </I18nProvider>,
  );
  expect(screen.queryByRole("button")).toBeNull();
  act(() => {
    signalerSuppression();
  });
  fireEvent.click(await screen.findByRole("button", { name: "Annuler la suppression" }));
  await waitFor(() => expect(onRestaure).toHaveBeenCalled());
  expect(invoke).toHaveBeenCalledWith("corbeille_restaurer", { id: "e1" });
});

it("restaure un élément et ne vide qu'après confirmation", async () => {
  render(
    <I18nProvider>
      <Corbeille />
    </I18nProvider>,
  );
  fireEvent.click(await screen.findByRole("button", { name: "Restaurer Document · facture.pdf" }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("corbeille_restaurer", { id: "e1" }));
  fireEvent.click(screen.getByRole("button", { name: "Vider la corbeille" }));
  expect(invoke).not.toHaveBeenCalledWith("corbeille_vider", {});
  fireEvent.click(screen.getByRole("button", { name: "Vider définitivement" }));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("corbeille_vider", {}));
});
