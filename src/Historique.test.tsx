import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import Historique from "./Historique";
import { I18nProvider } from "./i18n";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const base = { occurrenceId: null, dureeMin: null, commentaire: null };
const r1 = {
  ...base,
  id: "r1",
  proprieteId: "p1",
  tacheId: "t1",
  propriete: "Maison",
  titre: "Nettoyer",
  realiseeLe: "2026-01-05",
  coutCents: 1500,
};
const r2 = {
  ...base,
  id: "r2",
  proprieteId: "p2",
  tacheId: "t2",
  propriete: "Studio",
  titre: "Purger",
  realiseeLe: "2026-03-10",
  coutCents: null,
};

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  document.body.innerHTML = "";
});

it("groupe par propriété, garde date et coût, et filtre côté base", async () => {
  invoke.mockImplementation((c: string, a: { filtre: { proprieteId: string | null } }) => {
    if (c !== "historique_lister") return Promise.resolve([]);
    return Promise.resolve(a.filtre.proprieteId === "p2" ? [r2] : [r1, r2]);
  });
  render(
    <I18nProvider>
      <Historique />
    </I18nProvider>,
  );
  expect(await screen.findByRole("heading", { name: "Maison" })).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Studio" })).toBeTruthy();
  expect(screen.getByText(/2026-01-05/)).toBeTruthy();
  expect(screen.getByText(/15,00\s\$/)).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Filtres" }));
  fireEvent.change(screen.getByLabelText("Propriété"), { target: { value: "p2" } });
  await waitFor(() =>
    expect(invoke).toHaveBeenLastCalledWith("historique_lister", {
      langue: "fr",
      filtre: { proprieteId: "p2", tacheId: null, du: null, au: null },
    }),
  );
  await waitFor(() => expect(screen.queryByRole("heading", { name: "Maison" })).toBeNull());
});
