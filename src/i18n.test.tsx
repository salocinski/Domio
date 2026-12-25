import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import App from "./App";
import { I18nProvider, choisir, traduire } from "./i18n";

vi.mock("@tauri-apps/api/core", () => ({ invoke: () => new Promise(() => {}) }));

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  localStorage.setItem("domio.onboarding", '{"etape":0,"termine":true}');
  document.body.innerHTML = "";
});

it("interpole les variables et garde le marqueur si la variable manque", () => {
  expect(traduire("en", "tg.liee", { bot: "@b" })).toBe("Bot @b verified, conversation linked.");
  expect(traduire("fr", "tg.liee")).toContain("{bot}");
});

it("choisir retombe sur l'autre langue si la traduction manque", () => {
  expect(choisir({ fr: "Ramoner" }, "en")).toBe("Ramoner");
  expect(choisir({ fr: "a", en: "b" }, "en")).toBe("b");
  expect(choisir({}, "fr")).toBeUndefined();
});

it("change de langue sans perdre la saisie, la mémorise et laisse la note intacte", () => {
  render(
    <I18nProvider>
      <App />
      <textarea aria-label="note" defaultValue="Chaudière : à revoir" />
    </I18nProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Réglages" }));
  fireEvent.change(screen.getByLabelText("Jeton du bot"), { target: { value: "123:abc" } });
  fireEvent.change(screen.getByLabelText("Langue"), { target: { value: "en" } });
  expect((screen.getByLabelText("Bot token") as HTMLInputElement).value).toBe("123:abc");
  expect((screen.getByLabelText("note") as HTMLTextAreaElement).value).toBe("Chaudière : à revoir");
  expect(localStorage.getItem("domio.langue")).toBe("en");
});
