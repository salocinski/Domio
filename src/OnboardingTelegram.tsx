import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { useI18n } from "./i18n";
import { jetonValide } from "./jetonTelegram";
import { nouveauCode } from "./Parametres";

type Etat = { jetonEnregistre: boolean; conversationLiee: boolean };
type Verification = { bot: string; conversationLiee: boolean };

// Étape d'assistant : mêmes commandes Tauri que Parametres (jeton dans le Gestionnaire d'informations
// d'identification, jamais en base ni dans les journaux). Le jeton n'est jamais réaffiché.
export default function OnboardingTelegram() {
  const { t } = useI18n();
  const [etat, setEtat] = useState<Etat | null>(null);
  const [jeton, setJeton] = useState("");
  const [code] = useState(nouveauCode);
  const [message, setMessage] = useState<{ ok: boolean; texte: string } | null>(null);
  const [occupe, setOccupe] = useState(false);

  useEffect(() => {
    invoke<Etat>("telegram_etat")
      .then(setEtat)
      .catch(() => {}); // état inconnu : le test reste inactif, rien à afficher
  }, []);

  async function agir(action: () => Promise<string>) {
    setOccupe(true);
    setMessage({ ok: true, texte: t("ob.tg.attente") });
    try {
      setMessage({ ok: true, texte: await action() });
    } catch (e) {
      setMessage({ ok: false, texte: t("ob.tg.reessayer", { erreur: String(e) }) });
    } finally {
      setOccupe(false);
    }
  }

  function verifier() {
    const saisi = jeton.trim();
    if (!saisi && !etat?.jetonEnregistre) {
      return setMessage({ ok: false, texte: t("ob.tg.jetonRequis") });
    }
    if (saisi && !jetonValide(saisi)) {
      return setMessage({ ok: false, texte: t("ob.tg.jetonFormat") });
    }
    return agir(async () => {
      const v = await invoke<Verification>("telegram_verifier", { jeton: saisi || null, code });
      setJeton("");
      setEtat(await invoke<Etat>("telegram_etat"));
      return v.conversationLiee
        ? t("tg.liee", { bot: v.bot })
        : t("tg.aLier", { bot: v.bot, code });
    });
  }

  const tester = () =>
    agir(async () => {
      await invoke("telegram_tester");
      return t("tg.testEnvoye");
    });

  return (
    <div className="panneau">
      <p>{t("ob.tg.intro")}</p>
      <ol>
        <li>{t("ob.tg.a1")}</li>
        <li>{t("ob.tg.a2")}</li>
        <li>{t("ob.tg.a3")}</li>
        <li>{t("ob.tg.a4")}</li>
      </ol>
      <label>
        {t("tg.jeton")}
        <input
          type="password"
          autoComplete="off"
          spellCheck={false}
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
    </div>
  );
}
