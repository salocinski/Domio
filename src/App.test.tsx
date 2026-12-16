import { render, screen } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import App from "./App";
import { I18nProvider } from "./i18n";

beforeEach(() => {
  localStorage.setItem("domio.onboarding", '{"etape":0,"termine":true}');
});

it("affiche le titre de l'application", () => {
  render(
    <I18nProvider>
      <App />
    </I18nProvider>,
  );
  expect(screen.getByRole("heading", { name: "Domio" })).toBeTruthy();
});
