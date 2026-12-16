import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import App from "./App";
import { I18nProvider } from "./i18n";
import Onboarding, { type Etape } from "./Onboarding";
import { lireOnboarding, normaliser } from "./etatOnboarding";

vi.mock("@tauri-apps/api/core", () => ({ invoke: () => new Promise(() => {}) }));

const ETAPES: Etape[] = [
  { id: "a", titre: "tg.titre", contenu: () => <p>contenu A</p> },
  { id: "b", titre: "pref.titre", contenu: () => <p>contenu B</p>, ignorable: true },
  { id: "c", titre: "sv.titre", contenu: () => <p>contenu C</p> },
];

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("domio.langue", "fr");
  document.body.innerHTML = "";
});

const rendre = (onTermine = () => {}) =>
  render(
    <I18nProvider>
      <Onboarding etapes={ETAPES} onTermine={onTermine} />
    </I18nProvider>,
  );
const clic = (nom: string) => fireEvent.click(screen.getByRole("button", { name: nom }));

it("navigue avec progression visible et retour arrière", () => {
  rendre();
  expect(screen.getByText("Étape 1 sur 3")).toBeTruthy();
  expect((screen.getByRole("button", { name: "Précédent" }) as HTMLButtonElement).disabled).toBe(
    true,
  );
  clic("Suivant");
  expect(screen.getByText("Étape 2 sur 3")).toBeTruthy();
  expect(screen.getByText("contenu B")).toBeTruthy();
  expect((screen.getByRole("progressbar") as HTMLProgressElement).value).toBe(2);
  clic("Précédent");
  expect(screen.getByText("contenu A")).toBeTruthy();
});

it("reprend à la dernière étape après interruption", () => {
  rendre();
  clic("Suivant");
  document.body.innerHTML = "";
  rendre();
  expect(screen.getByText("Étape 2 sur 3")).toBeTruthy();
  expect(lireOnboarding(3)).toEqual({ etape: 1, termine: false });
});

it("n'ignore que les étapes ignorables", () => {
  rendre();
  expect(screen.queryByRole("button", { name: "Ignorer cette étape" })).toBeNull();
  clic("Suivant");
  clic("Ignorer cette étape");
  expect(screen.getByText("contenu C")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Ignorer cette étape" })).toBeNull();
});

it("termine : drapeau enregistré et rappel de fin", () => {
  const fin = vi.fn();
  rendre(fin);
  clic("Suivant");
  clic("Suivant");
  clic("Terminer");
  expect(fin).toHaveBeenCalledOnce();
  expect(lireOnboarding(3).termine).toBe(true);
});

it("normalise un état corrompu ou hors bornes", () => {
  expect(normaliser({ etape: 9, termine: "oui" }, 3)).toEqual({ etape: 2, termine: false });
  expect(normaliser({ etape: -4 }, 3).etape).toBe(0);
  expect(normaliser({ etape: 1.5 }, 3).etape).toBe(0);
  localStorage.setItem("domio.onboarding", "{pas du json");
  expect(lireOnboarding(3)).toEqual({ etape: 0, termine: false });
});

it("App : assistant au premier lancement seulement", () => {
  const app = () =>
    render(
      <I18nProvider>
        <App />
      </I18nProvider>,
    );
  app();
  expect(screen.getByRole("heading", { name: "Bienvenue dans Domio" })).toBeTruthy();
  expect(screen.queryByRole("heading", { name: "Sauvegarde" })).toBeNull();
  while (screen.queryByRole("button", { name: "Suivant" })) clic("Suivant");
  clic("Terminer");
  expect(screen.getByRole("heading", { name: "Sauvegarde" })).toBeTruthy();
  document.body.innerHTML = "";
  app();
  expect(screen.queryByRole("heading", { name: "Bienvenue dans Domio" })).toBeNull();
});
