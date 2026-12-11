import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

type Etat = { jetonEnregistre: boolean; conversationLiee: boolean };
type Verification = { bot: string; conversationLiee: boolean };

// Code à usage unique que l'utilisateur envoie au bot : il lie sa conversation, pas celle d'un tiers.
const nouveauCode = () =>
  Array.from(crypto.getRandomValues(new Uint8Array(4)), (b) => b.toString(16).padStart(2, "0"))
    .join("")
    .toUpperCase();

export default function Parametres() {
  const [etat, setEtat] = useState<Etat | null>(null);
  const [jeton, setJeton] = useState("");
  const [code] = useState(nouveauCode);
  const [message, setMessage] = useState<{ ok: boolean; texte: string } | null>(null);
  const [occupe, setOccupe] = useState(false);

  useEffect(() => {
    invoke<Etat>("telegram_etat")
      .then(setEtat)
      .catch((e) => setMessage({ ok: false, texte: String(e) }));
  }, []);

  async function agir(action: () => Promise<string>) {
    setOccupe(true);
    try {
      setMessage({ ok: true, texte: await action() });
    } catch (e) {
      setMessage({ ok: false, texte: String(e) });
    } finally {
      setOccupe(false);
    }
  }

  const verifier = () =>
    agir(async () => {
      const v = await invoke<Verification>("telegram_verifier", { jeton: jeton || null, code });
      setJeton("");
      setEtat(await invoke<Etat>("telegram_etat"));
      return v.conversationLiee
        ? `Bot ${v.bot} vérifié, conversation liée.`
        : `Bot ${v.bot} vérifié. Envoyez le code ${code} au bot dans Telegram, puis relancez la vérification.`;
    });

  const tester = () =>
    agir(async () => {
      await invoke("telegram_tester");
      return "Message de test envoyé. Vérifiez Telegram.";
    });

  return (
    <section aria-labelledby="titre-telegram">
      <h2 id="titre-telegram">Notifications Telegram</h2>
      <label>
        Jeton du bot
        <input
          type="password"
          autoComplete="off"
          value={jeton}
          placeholder={
            etat?.jetonEnregistre ? "Jeton enregistré (laisser vide pour le garder)" : ""
          }
          onChange={(e) => setJeton(e.currentTarget.value)}
        />
      </label>
      <p>
        Code de liaison : <strong>{code}</strong> (à envoyer au bot dans Telegram)
      </p>
      <button onClick={verifier} disabled={occupe}>
        Vérifier le bot
      </button>
      <button onClick={tester} disabled={occupe || !etat?.conversationLiee}>
        Tester l'envoi
      </button>
      {message && <p role={message.ok ? "status" : "alert"}>{message.texte}</p>}
    </section>
  );
}
