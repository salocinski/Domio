import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { useI18n } from "./i18n";

type Etat = { jetonEnregistre: boolean; conversationLiee: boolean };
type Verification = { bot: string; conversationLiee: boolean };

// Code à usage unique que l'utilisateur envoie au bot : il lie sa conversation, pas celle d'un tiers.
export const nouveauCode = () =>
  Array.from(crypto.getRandomValues(new Uint8Array(4)), (b) => b.toString(16).padStart(2, "0"))
    .join("")
    .toUpperCase();

export default function Parametres() {
  const { t } = useI18n();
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
        ? t("tg.liee", { bot: v.bot })
        : t("tg.aLier", { bot: v.bot, code });
    });

  const tester = () =>
    agir(async () => {
      await invoke("telegram_tester");
      return t("tg.testEnvoye");
    });

  return (
    <section className="ecran" aria-labelledby="titre-telegram">
      <h2 id="titre-telegram">{t("tg.titre")}</h2>
      <label>
        {t("tg.jeton")}
        <input
          type="password"
          autoComplete="off"
          value={jeton}
          placeholder={etat?.jetonEnregistre ? t("tg.jetonEnregistre") : ""}
          onChange={(e) => setJeton(e.currentTarget.value)}
        />
      </label>
      <p>
        {t("tg.code")} <strong>{code}</strong> {t("tg.codeAide")}
      </p>
      <div className="actions">
        <button className="btn-primaire" onClick={verifier} disabled={occupe}>
          {t("tg.verifier")}
        </button>
        <button onClick={tester} disabled={occupe || !etat?.conversationLiee}>
          {t("tg.tester")}
        </button>
      </div>
      {message && <p role={message.ok ? "status" : "alert"}>{message.texte}</p>}
    </section>
  );
}
