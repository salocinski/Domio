import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import App from "./App";
import { I18nProvider } from "./i18n";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

beforeEach(() => {
  cleanup();
  localStorage.setItem("domio.onboarding", '{"etape":0,"termine":true}');
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  invoke.mockResolvedValue([]);
});

it("affiche le titre de l'application", () => {
  render(
    <I18nProvider>
      <App />
    </I18nProvider>,
  );
  expect(screen.getByRole("heading", { name: "Domio" })).toBeTruthy();
});

it("ne charge les guides qu'après l'ouverture du menu dédié", () => {
  render(
    <I18nProvider>
      <App />
    </I18nProvider>,
  );

  expect(screen.queryByRole("heading", { name: "Guides d'entretien" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Guides d'entretien" }));
  expect(screen.getByRole("heading", { name: "Guides d'entretien" })).toBeTruthy();
});

it("traduit le menu des guides en anglais", () => {
  localStorage.setItem("domio.langue", "en");
  render(
    <I18nProvider>
      <App />
    </I18nProvider>,
  );

  fireEvent.click(screen.getByRole("button", { name: "Maintenance guides" }));
  expect(screen.getByRole("heading", { name: "Maintenance guides" })).toBeTruthy();
});
