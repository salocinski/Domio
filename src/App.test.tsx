import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";
import App from "./App";
import { I18nProvider } from "./i18n";

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("domio.onboarding", '{"etape":0,"termine":true}');
});

afterEach(cleanup);

it("affiche le titre de l'application", () => {
  render(
    <I18nProvider>
      <App />
    </I18nProvider>,
  );
  expect(screen.getByRole("heading", { name: "Domio" })).toBeTruthy();
});

it("applique l'en-tête de marque, la signature et le sélecteur de langue", () => {
  localStorage.setItem("domio.langue", "fr");
  render(
    <I18nProvider>
      <App />
    </I18nProvider>,
  );
  expect(screen.getByRole("banner")).toBeTruthy();
  expect(screen.getByText("Prenez soin de votre chez-vous.")).toBeTruthy();
  expect(screen.getByRole("combobox", { name: "Langue" })).toBeTruthy();
  expect(document.querySelector(".logo-domio")).toBeTruthy();
});

it("traduit la signature en anglais", () => {
  localStorage.setItem("domio.langue", "en");
  render(
    <I18nProvider>
      <App />
    </I18nProvider>,
  );
  expect(screen.getByText("Take care of your home.")).toBeTruthy();
  expect(screen.getByRole("combobox", { name: "Language" })).toBeTruthy();
});
