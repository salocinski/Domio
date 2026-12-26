import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "./i18n";
import TachesMasquees, { MasquerTache } from "./TachesMasquees";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  invoke.mockImplementation((cmd: string) =>
    Promise.resolve(cmd === "taches_masquees" ? [{ tacheId: "t", titre: "Purger" }] : undefined),
  );
});

it("masque une tâche masquable, sans bouton pour une tâche protégée", () => {
  render(
    <I18nProvider>
      <MasquerTache o={{ id: "o1", titre: "Purger", masquable: true }} />
      <MasquerTache o={{ id: "o2", titre: "Avertisseur", masquable: false }} />
    </I18nProvider>,
  );
  expect(screen.getAllByRole("button")).toHaveLength(1);
  fireEvent.click(screen.getByRole("button", { name: "Masquer Purger" }));
  expect(invoke).toHaveBeenCalledWith("tache_masquer", { occurrenceId: "o1" });
});

it("ne mentionne pas la copropriété pour une maison individuelle", async () => {
  const { unmount } = render(
    <I18nProvider>
      <TachesMasquees proprieteId="p" rev={0} copropriete={false} />
    </I18nProvider>,
  );
  expect(
    await screen.findByText("Les tâches de sécurité ne peuvent pas être masquées."),
  ).toBeTruthy();
  unmount();
});

it("liste les tâches masquées et les réactive", async () => {
  render(
    <I18nProvider>
      <TachesMasquees proprieteId="p" rev={0} />
    </I18nProvider>,
  );
  expect(await screen.findByText("Tâches masquées (1)")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Réactiver Purger", hidden: true }));
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith("tache_reactiver", { proprieteId: "p", tacheId: "t" }),
  );
});
