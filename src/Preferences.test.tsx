import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "./i18n";
import { PAR_DEFAUT, lirePreferences, normaliser } from "./prefsNotif";
import Preferences from "./Preferences";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue(undefined);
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
  expect(lirePreferences()).toEqual({
    ...PAR_DEFAUT,
    cadence: "quotidienne",
    heure: "19:30",
    consentement: true,
  });
  document.body.innerHTML = "";
  rendre();
  expect((screen.getByLabelText("Heure d'envoi") as HTMLInputElement).value).toBe("19:30");
});

it("choisit le jour pour les cadences hebdomadaire, bihebdomadaire et mensuelle", () => {
  rendre();
  fireEvent.click(screen.getByLabelText("Autoriser l'envoi de messages Telegram"));
  fireEvent.change(screen.getByLabelText("Cadence"), { target: { value: "mensuelle" } });
  fireEvent.change(screen.getByLabelText("Jour d'envoi"), { target: { value: "5" } });
  expect(invoke).toHaveBeenLastCalledWith("notification_planifier", {
    cadence: "mensuelle",
    heure: "08:00",
    types: "retards,avenir",
    jour: 5,
  });
  fireEvent.change(screen.getByLabelText("Cadence"), { target: { value: "bihebdomadaire" } });
  expect(lirePreferences()).toMatchObject({ cadence: "bihebdomadaire", jour: 5 });
  fireEvent.change(screen.getByLabelText("Cadence"), { target: { value: "quotidienne" } });
  expect(screen.queryByLabelText("Jour d'envoi")).toBeNull();
  expect(normaliser({ jour: 9 }).jour).toBe(1);
});

it("n'enregistre pas une heure vide", () => {
  rendre();
  fireEvent.change(screen.getByLabelText("Heure d'envoi"), { target: { value: "" } });
  expect(lirePreferences().heure).toBe(PAR_DEFAUT.heure);
});

it("planifie la tâche Windows avec le consentement et la supprime sans lui", () => {
  rendre();
  fireEvent.change(screen.getByLabelText("Cadence"), { target: { value: "quotidienne" } });
  fireEvent.click(screen.getByLabelText("Autoriser l'envoi de messages Telegram"));
  expect(invoke).toHaveBeenLastCalledWith("notification_planifier", {
    cadence: "quotidienne",
    heure: "08:00",
    types: "retards,avenir",
    jour: 1,
  });
  fireEvent.click(screen.getByLabelText("Autoriser l'envoi de messages Telegram"));
  expect(invoke).toHaveBeenLastCalledWith("notification_deplanifier");
});

it("la désactivation d'un type est transmise, et sans aucun type la tâche est supprimée", () => {
  rendre();
  fireEvent.click(screen.getByLabelText("Autoriser l'envoi de messages Telegram"));
  fireEvent.click(screen.getByLabelText("Tâches en retard"));
  expect(invoke).toHaveBeenLastCalledWith("notification_planifier", {
    cadence: "hebdomadaire",
    heure: "08:00",
    types: "avenir",
    jour: 1,
  });
  expect(lirePreferences().retards).toBe(false);
  fireEvent.click(screen.getByLabelText("Tâches à venir"));
  expect(invoke).toHaveBeenLastCalledWith("notification_deplanifier");
  expect(normaliser({}).aVenir).toBe(true);
});

it("signale l'échec de la planification", async () => {
  invoke.mockRejectedValue("Planification impossible.");
  rendre();
  fireEvent.click(screen.getByLabelText("Autoriser l'envoi de messages Telegram"));
  await waitFor(() =>
    expect(screen.getByRole("alert").textContent).toContain("Planification Windows"),
  );
});
