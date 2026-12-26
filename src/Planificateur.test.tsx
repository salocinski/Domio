import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "./i18n";
import Planificateur, { grilleDuMois, grouperParSaison, saisonDuMois } from "./Planificateur";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const occ = [
  {
    id: "o1",
    tacheId: "t1",
    titre: "Nettoyer les gouttières",
    composant: "Toit",
    echeance: "2027-03-10",
    statut: "a_faire",
    categorieId: "k1",
    categorie: "Toiture",
    niveau: "recommandee",
    masquable: true,
  },
  {
    id: "o2",
    tacheId: "t2",
    titre: "Tester l'avertisseur",
    composant: null,
    echeance: "2027-01-05",
    statut: "planifiee",
    categorieId: "k2",
    categorie: "Sécurité",
    niveau: "obligatoire",
    masquable: false,
  },
];

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"], now: new Date("2027-03-02T12:00:00") });
  localStorage.clear();
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  invoke.mockImplementation((cmd: string) =>
    Promise.resolve(
      cmd === "propriete_synthese"
        ? [{ id: "p", nom: "Maison" }]
        : cmd === "taches_masquees"
          ? []
          : occ,
    ),
  );
  document.body.innerHTML = "";
});
afterEach(() => vi.useRealTimers());

const monter = () =>
  render(
    <I18nProvider>
      <Planificateur />
    </I18nProvider>,
  );

it("associe chaque mois à sa saison", () => {
  expect([12, 1, 2, 3, 5, 6, 8, 9, 11].map(saisonDuMois)).toEqual([
    "hiver",
    "hiver",
    "hiver",
    "printemps",
    "printemps",
    "ete",
    "ete",
    "automne",
    "automne",
  ]);
});

it("regroupe par saison en omettant les saisons vides", () => {
  expect(grouperParSaison(occ).map(([s, l]) => [s, l.map((o) => o.id)])).toEqual([
    ["printemps", ["o1"]],
    ["hiver", ["o2"]],
  ]);
});

it("construit la grille d'un mois, lundi en premier", () => {
  const g = grilleDuMois(2027, 3); // 1er mars 2027 = lundi, 31 jours
  expect(g[0][0]).toBe("2027-03-01");
  expect(g.every((s) => s.length === 7)).toBe(true);
  expect(g.flat().filter(Boolean)).toHaveLength(31);
  expect(grilleDuMois(2027, 5)[0].indexOf("2027-05-01")).toBe(5); // samedi
  expect(grilleDuMois(2028, 2).flat().filter(Boolean)).toHaveLength(29); // bissextile
});

it("affiche la liste, le mois courant puis les saisons", async () => {
  monter();
  await waitFor(() => expect(screen.getByText("Nettoyer les gouttières")).toBeTruthy());
  expect(invoke).toHaveBeenCalledWith("occurrences_lister", { proprieteId: "p", langue: "fr" });
  expect(screen.getByText(/en retard/)).toBeTruthy(); // 5 janvier < 2 mars

  fireEvent.click(screen.getByRole("button", { name: "Mois" }));
  expect(screen.getByRole("heading", { name: "mars 2027" })).toBeTruthy();
  expect(screen.getAllByRole("columnheader")).toHaveLength(7);
  expect(screen.getByText("Nettoyer les gouttières")).toBeTruthy();
  expect(screen.queryByText("Tester l'avertisseur")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Mois précédent" }));
  fireEvent.click(screen.getByRole("button", { name: "Mois précédent" }));
  expect(screen.getByRole("heading", { name: "janvier 2027" })).toBeTruthy();
  expect(screen.getByText("Tester l'avertisseur")).toBeTruthy();

  fireEvent.click(screen.getByRole("button", { name: "Saisons" }));
  expect(screen.getByRole("heading", { name: "Printemps" })).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Hiver" })).toBeTruthy();
});

it("indique l'absence de tâche et relaie l'erreur", async () => {
  invoke.mockImplementation((cmd: string) =>
    cmd === "propriete_synthese" ? Promise.resolve([{ id: "p", nom: "M" }]) : Promise.resolve([]),
  );
  monter();
  await waitFor(() => expect(screen.getByText("Aucune tâche planifiée.")).toBeTruthy());
  document.body.innerHTML = "";
  invoke.mockRejectedValue("échec");
  monter();
  await waitFor(() => expect(screen.getByRole("alert").textContent).toBe("échec"));
});
