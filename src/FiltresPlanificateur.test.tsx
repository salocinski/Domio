import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "./i18n";
import { appliquerFiltres, categoriesPresentes } from "./FiltresPlanificateur";
import Planificateur from "./Planificateur";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const o = (id: string, categorieId: string, niveau: string) => ({
  id,
  tacheId: "t" + id,
  titre: "Tâche " + id,
  composant: null,
  echeance: "2027-03-10",
  statut: "a_faire",
  categorieId,
  categorie: "Cat " + categorieId,
  niveau,
});
const occ = [o("1", "k1", "obligatoire"), o("2", "k1", "facultative"), o("3", "k2", "obligatoire")];

it("filtre par catégorie et priorité, et liste les catégories présentes", () => {
  const ids = (c: string, n: string) =>
    appliquerFiltres(occ, { categorie: c, niveau: n }).map((x) => x.id);
  expect(ids("", "")).toEqual(["1", "2", "3"]);
  expect(ids("k1", "")).toEqual(["1", "2"]);
  expect(ids("", "obligatoire")).toEqual(["1", "3"]);
  expect(ids("k1", "obligatoire")).toEqual(["1"]);
  expect(ids("k2", "facultative")).toEqual([]);
  expect(categoriesPresentes(occ)).toEqual([
    ["k1", "Cat k1"],
    ["k2", "Cat k2"],
  ]);
});

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("domio.langue", "fr");
  document.body.innerHTML = "";
  invoke.mockReset();
  invoke.mockImplementation((cmd: string, args: { proprieteId?: string }) =>
    Promise.resolve(
      cmd === "taches_masquees"
        ? []
        : cmd === "propriete_synthese"
          ? [
              { id: "p", nom: "Maison" },
              { id: "q", nom: "Chalet" },
            ]
          : args.proprieteId === "q"
            ? [o("9", "k3", "recommandee")]
            : occ,
    ),
  );
});

it("applique les filtres dans le planificateur et change de propriété", async () => {
  render(
    <I18nProvider>
      <Planificateur />
    </I18nProvider>,
  );
  await waitFor(() => expect(screen.getByText("Tâche 1")).toBeTruthy());
  fireEvent.change(screen.getByLabelText("Priorité"), { target: { value: "obligatoire" } });
  expect(screen.queryByText("Tâche 2")).toBeNull();
  expect(screen.getByText("Tâche 3")).toBeTruthy();
  fireEvent.change(screen.getByLabelText("Catégorie"), { target: { value: "k1" } });
  expect(screen.queryByText("Tâche 3")).toBeNull();
  fireEvent.change(screen.getByLabelText("Priorité"), { target: { value: "facultative" } });
  fireEvent.change(screen.getByLabelText("Catégorie"), { target: { value: "k2" } });
  expect(screen.getByText("Aucune tâche ne correspond aux filtres.")).toBeTruthy();

  fireEvent.change(screen.getByLabelText("Propriété"), { target: { value: "q" } });
  await waitFor(() => expect(screen.getByText("Tâche 9")).toBeTruthy());
  expect((screen.getByLabelText("Catégorie") as HTMLSelectElement).value).toBe("");
  expect(invoke).toHaveBeenCalledWith("occurrences_lister", { proprieteId: "q", langue: "fr" });
});
