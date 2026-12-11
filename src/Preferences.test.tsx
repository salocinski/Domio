import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { I18nProvider } from "./i18n";
import { PAR_DEFAUT, lirePreferences, normaliser } from "./prefsNotif";
import Preferences from "./Preferences";

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem("domio.langue", "fr");
  document.body.innerHTML = "";
});

const rendre = () =>
  render(
    <I18nProvider>
      <Preferences />
    </I18nProvider>,
  );

it("l'envoi est désactivé par défaut et les champs invalides retombent sur le défaut", () => {
  expect(lirePreferences()).toEqual(PAR_DEFAUT);
  expect(PAR_DEFAUT.consentement).toBe(false);
  expect(normaliser({ cadence: "x", heure: "25:00", consentement: "oui" })).toEqual(PAR_DEFAUT);
  localStorage.setItem("domio.notifications", "{pas du json");
  expect(lirePreferences()).toEqual(PAR_DEFAUT);
});

it("enregistre cadence, heure et consentement, relus au rechargement", () => {
  rendre();
  fireEvent.click(screen.getByLabelText("Autoriser l'envoi de messages Telegram"));
  fireEvent.change(screen.getByLabelText("Cadence"), { target: { value: "quotidienne" } });
  fireEvent.change(screen.getByLabelText("Heure d'envoi"), { target: { value: "19:30" } });
  expect(lirePreferences()).toEqual({ cadence: "quotidienne", heure: "19:30", consentement: true });
  document.body.innerHTML = "";
  rendre();
  expect((screen.getByLabelText("Heure d'envoi") as HTMLInputElement).value).toBe("19:30");
});

it("n'enregistre pas une heure vide", () => {
  rendre();
  fireEvent.change(screen.getByLabelText("Heure d'envoi"), { target: { value: "" } });
  expect(lirePreferences().heure).toBe(PAR_DEFAUT.heure);
});
