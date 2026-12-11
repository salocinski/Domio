import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import App from "./App";
import { I18nProvider } from "./i18n";

it("affiche le titre de l'application", () => {
  render(
    <I18nProvider>
      <App />
    </I18nProvider>,
  );
  expect(screen.getByRole("heading", { name: "Domio" })).toBeTruthy();
});
