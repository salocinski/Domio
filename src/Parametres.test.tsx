import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "./i18n";
import Parametres from "./Parametres";

const Appli = () => (
  <I18nProvider>
    <Parametres />
  </I18nProvider>
);

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  document.body.innerHTML = "";
});

it("le bouton de test est inactif tant que la conversation n'est pas liée", async () => {
  invoke.mockResolvedValue({ jetonEnregistre: true, conversationLiee: false });
  render(<Appli />);
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("telegram_etat"));
  expect((screen.getByText("Tester l'envoi") as HTMLButtonElement).disabled).toBe(true);
});

it("vérifie le bot avec le jeton saisi et le code de liaison, puis efface le jeton", async () => {
  invoke.mockImplementation(async (cmd: string) =>
    cmd === "telegram_verifier"
      ? { bot: "@domio_bot", conversationLiee: true }
      : { jetonEnregistre: true, conversationLiee: true },
  );
  render(<Appli />);
  const champ = screen.getByLabelText("Jeton du bot") as HTMLInputElement;
  fireEvent.change(champ, { target: { value: "123:abc" } });
  fireEvent.click(screen.getByText("Vérifier le bot"));
  await screen.findByText("Bot @domio_bot vérifié, conversation liée.");
  expect(invoke).toHaveBeenCalledWith("telegram_verifier", {
    jeton: "123:abc",
    code: expect.stringMatching(/^[0-9A-F]{8}$/),
  });
  expect(champ.value).toBe("");
});

it("affiche l'erreur renvoyée par le test d'envoi", async () => {
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "telegram_tester") throw "Jeton invalide ou révoqué.";
    return { jetonEnregistre: true, conversationLiee: true };
  });
  render(<Appli />);
  await waitFor(() =>
    expect((screen.getByText("Tester l'envoi") as HTMLButtonElement).disabled).toBe(false),
  );
  fireEvent.click(screen.getByText("Tester l'envoi"));
  expect((await screen.findByRole("alert")).textContent).toBe("Jeton invalide ou révoqué.");
});
