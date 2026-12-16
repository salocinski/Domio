import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { I18nProvider } from "./i18n";
import { jetonValide } from "./jetonTelegram";
import OnboardingTelegram from "./OnboardingTelegram";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

const JETON = "1234567890:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
const rendre = () =>
  render(
    <I18nProvider>
      <OnboardingTelegram />
    </I18nProvider>,
  );

beforeEach(() => {
  localStorage.setItem("domio.langue", "fr");
  invoke.mockReset();
  document.body.innerHTML = "";
});

it("valide la forme du jeton", () => {
  expect(jetonValide(JETON)).toBe(true);
  expect(jetonValide("  " + JETON + " ")).toBe(true);
  for (const mauvais of [
    "",
    "123:abc",
    "abc:" + "A".repeat(35),
    JETON + " x",
    "1234567890" + "A".repeat(35),
  ])
    expect(jetonValide(mauvais)).toBe(false);
});

it("refuse un jeton mal formé sans appeler le backend de vérification", async () => {
  invoke.mockResolvedValue({ jetonEnregistre: false, conversationLiee: false });
  rendre();
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("telegram_etat"));
  fireEvent.change(screen.getByLabelText("Jeton du bot"), { target: { value: "n'importe quoi" } });
  fireEvent.click(screen.getByText("Vérifier le bot"));
  expect((await screen.findByRole("alert")).textContent).toContain("Jeton invalide");
  expect(invoke).not.toHaveBeenCalledWith("telegram_verifier", expect.anything());
});

it("exige un jeton quand aucun n'est enregistré", async () => {
  invoke.mockResolvedValue({ jetonEnregistre: false, conversationLiee: false });
  rendre();
  fireEvent.click(screen.getByText("Vérifier le bot"));
  expect((await screen.findByRole("alert")).textContent).toContain("Saisissez le jeton");
});

it("masque le jeton, le transmet puis l'efface ; il n'apparaît jamais dans la page", async () => {
  invoke.mockImplementation(async (cmd: string) =>
    cmd === "telegram_verifier"
      ? { bot: "@domio_bot", conversationLiee: true }
      : { jetonEnregistre: true, conversationLiee: true },
  );
  rendre();
  const champ = screen.getByLabelText("Jeton du bot") as HTMLInputElement;
  expect(champ.type).toBe("password");
  fireEvent.change(champ, { target: { value: JETON } });
  fireEvent.click(screen.getByText("Vérifier le bot"));
  await screen.findByText("Bot @domio_bot vérifié, conversation liée.");
  expect(invoke).toHaveBeenCalledWith("telegram_verifier", {
    jeton: JETON,
    code: expect.stringMatching(/^[0-9A-F]{8}$/),
  });
  expect(champ.value).toBe("");
  expect(document.body.textContent).not.toContain(JETON);
});

it("test d'envoi : inactif sans conversation liée, erreur claire sinon", async () => {
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "telegram_tester") throw "Jeton invalide ou révoqué.";
    return { jetonEnregistre: true, conversationLiee: true };
  });
  rendre();
  const bouton = screen.getByText("Tester l'envoi") as HTMLButtonElement;
  expect(bouton.disabled).toBe(true);
  await waitFor(() => expect(bouton.disabled).toBe(false));
  fireEvent.click(bouton);
  expect((await screen.findByRole("alert")).textContent).toBe("Échec : Jeton invalide ou révoqué.");
});
