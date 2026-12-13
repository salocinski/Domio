import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "./i18n";
import TableauDeBord, { choisirActive } from "./TableauDeBord";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const liste = [
  { id: "a", nom: "Maison", composants: 2, aFaire: 5, enRetard: 1 },
  { id: "b", nom: "Chalet", composants: 1, aFaire: 3, enRetard: 0 },
];

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  document.body.innerHTML = "";
});

it("retombe sur la première propriété si la mémorisée a disparu", () => {
  expect(choisirActive(liste, "b")).toBe("b");
  expect(choisirActive(liste, "zzz")).toBe("a");
  expect(choisirActive(liste, null)).toBe("a");
  expect(choisirActive([], "a")).toBeNull();
});

it("affiche chaque propriété, les totaux, et mémorise la bascule", async () => {
  invoke.mockResolvedValue(liste);
  render(
    <I18nProvider>
      <TableauDeBord />
    </I18nProvider>,
  );
  await waitFor(() => expect(screen.getByRole("button", { name: "Chalet" })).toBeTruthy());
  expect(screen.getByRole("row", { name: /Total\s+3\s+8\s+1/ })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Chalet" }));
  expect((screen.getByRole("combobox") as HTMLSelectElement).value).toBe("b");
  expect(localStorage.getItem("domio.proprieteActive")).toBe("b");
});

it("n'affiche rien sans propriété", async () => {
  invoke.mockResolvedValue([]);
  const { container } = render(
    <I18nProvider>
      <TableauDeBord />
    </I18nProvider>,
  );
  await waitFor(() => expect(invoke).toHaveBeenCalled());
  expect(container.innerHTML).toBe("");
});
