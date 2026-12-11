import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "./i18n";
import Sauvegarde from "./Sauvegarde";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const Appli = () => (
  <I18nProvider>
    <Sauvegarde />
  </I18nProvider>
);

const resume = { joursDepuis: 3, cadenceJours: 7, rappelDu: false };

function simuler(reponses: Record<string, unknown> = {}) {
  invoke.mockImplementation(async (cmd: string) => {
    const r = cmd in reponses ? reponses[cmd] : cmd === "sauvegarde_etat" ? resume : null;
    if (r instanceof Error) throw r.message;
    return r;
  });
}

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  document.body.innerHTML = "";
});

it("affiche l'ancienneté de la dernière sauvegarde, sans rappel si elle n'est pas due", async () => {
  simuler();
  render(<Appli />);
  await screen.findByText("Dernière sauvegarde : il y a 3 jour(s).");
  expect(screen.queryByText("Plus tard")).toBeNull();
});

it("propose le rappel et le reporte avec « Plus tard »", async () => {
  simuler({ sauvegarde_etat: { ...resume, rappelDu: true } });
  render(<Appli />);
  fireEvent.click(await screen.findByText("Plus tard"));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("sauvegarde_reporter"));
});

it("enregistre la cadence choisie", async () => {
  simuler();
  render(<Appli />);
  await screen.findByText("Dernière sauvegarde : il y a 3 jour(s).");
  fireEvent.change(screen.getByLabelText("Rappel de sauvegarde"), { target: { value: "30" } });
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("sauvegarde_cadence", { jours: 30 }));
});

it("annonce un export annulé : aucun fichier créé", async () => {
  simuler({ sauvegarde_exporter: null });
  render(<Appli />);
  fireEvent.click(await screen.findByText("Exporter une sauvegarde"));
  await screen.findByText("Export annulé : aucun fichier créé.");
});

it("affiche l'erreur d'un export en échec", async () => {
  simuler({ sauvegarde_exporter: new Error("Photo introuvable : l'export est interrompu.") });
  render(<Appli />);
  fireEvent.click(await screen.findByText("Exporter une sauvegarde"));
  expect((await screen.findByRole("alert")).textContent).toBe(
    "Photo introuvable : l'export est interrompu.",
  );
});

it("restaure seulement après confirmation et avertit du remplacement", async () => {
  simuler({
    restauration_choisir: {
      creeLe: "2026-12-01T10:00:00Z",
      appVersion: "0.1.0",
      compteurs: { propriete: 2, realisation: 5 },
      photos: 4,
    },
    restauration_confirmer: "C:\\Documents\\pre-restore.domio",
  });
  render(<Appli />);
  fireEvent.click(await screen.findByText("Restaurer une sauvegarde"));
  await screen.findByText(/remplace toutes les données actuelles/);
  expect(invoke).not.toHaveBeenCalledWith("restauration_confirmer");
  fireEvent.click(screen.getByText("Remplacer mes données"));
  await screen.findByText(
    "Données restaurées. Export de sécurité : C:\\Documents\\pre-restore.domio",
  );
});

it("abandonne l'archive validée sans rien restaurer", async () => {
  simuler({
    restauration_choisir: { creeLe: "x", appVersion: "0.1.0", compteurs: {}, photos: 0 },
  });
  render(<Appli />);
  fireEvent.click(await screen.findByText("Restaurer une sauvegarde"));
  await screen.findByText(/remplace toutes les données actuelles/);
  fireEvent.click(screen.getByText("Annuler"));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("restauration_abandonner"));
  expect(invoke).not.toHaveBeenCalledWith("restauration_confirmer");
});
