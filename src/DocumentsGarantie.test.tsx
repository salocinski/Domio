import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import DocumentsGarantie, { statutGarantie } from "./DocumentsGarantie";
import { I18nProvider } from "./i18n";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const MIO = 1024 * 1024;
const dossier = (surcharge = {}) => ({
  garantie: null,
  documents: [{ id: "d1", nom: "facture.pdf", taille: 2 * MIO }],
  utilise: 100 * MIO,
  limite: 2048 * MIO,
  ...surcharge,
});

const rendre = () =>
  render(
    <I18nProvider>
      <DocumentsGarantie composantId="k1" />
    </I18nProvider>,
  );

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  document.body.innerHTML = "";
});

it("classe la garantie : active, bientôt (90 jours), expirée", () => {
  expect(statutGarantie("2026-12-31", "2027-01-01")).toBe("expiree");
  expect(statutGarantie("2027-01-01", "2027-01-01")).toBe("bientot");
  expect(statutGarantie("2027-04-01", "2027-01-01")).toBe("bientot");
  expect(statutGarantie("2027-04-02", "2027-01-01")).toBe("active");
});

it("liste les documents et la garantie, ajoute, ouvre puis supprime après confirmation", async () => {
  invoke.mockImplementation(async (cmd: string) =>
    cmd === "composant_dossier"
      ? dossier({ garantie: { debut: null, fin: "2099-01-01", fournisseur: null, notes: null } })
      : undefined,
  );
  rendre();
  await screen.findByText("facture.pdf (2.0 Mio)");
  expect(screen.getByText("Garantie jusqu'au 2099-01-01")).toBeTruthy();
  fireEvent.click(screen.getByText("Ajouter un document"));
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith("document_ajouter", { composantId: "k1" }),
  );
  fireEvent.click(screen.getByText("Ouvrir"));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("document_ouvrir", { id: "d1" }));
  fireEvent.click(screen.getByText("Supprimer le document"));
  expect(invoke).not.toHaveBeenCalledWith("document_supprimer", expect.anything());
  fireEvent.click(screen.getByText("Confirmer la suppression du document"));
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("document_supprimer", { id: "d1" }));
});

it("enregistre la garantie saisie ; la fin est requise", async () => {
  invoke.mockImplementation(async (cmd: string) =>
    cmd === "composant_dossier" ? dossier() : undefined,
  );
  rendre();
  await screen.findByText("Aucune garantie enregistrée.");
  const bouton = screen.getByText("Enregistrer la garantie") as HTMLButtonElement;
  expect(bouton.disabled).toBe(true);
  fireEvent.change(screen.getByLabelText("Fin de garantie"), { target: { value: "2030-05-01" } });
  fireEvent.change(screen.getByLabelText("Fournisseur ou garant"), { target: { value: " Acme " } });
  fireEvent.click(bouton);
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith("garantie_enregistrer", {
      composantId: "k1",
      garantie: { debut: null, fin: "2030-05-01", fournisseur: "Acme", notes: null },
    }),
  );
});

it("avertit à 80 % du stockage et affiche le refus du backend", async () => {
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "document_ajouter") throw "Stockage plein (2 Gio) : ajout refusé.";
    return dossier({ utilise: 1700 * MIO });
  });
  rendre();
  await screen.findByText(/Stockage presque plein/);
  fireEvent.click(screen.getByText("Ajouter un document"));
  await screen.findByText("Stockage plein (2 Gio) : ajout refusé.");
});
