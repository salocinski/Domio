import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import CarnetImprime from "./CarnetImprime";
import { imprimer } from "./imprimer";
import Icone from "./Icone";
import Depenses from "./Depenses";
import { dollars } from "./dollars";
import { useI18n } from "./i18n";
import AjoutMaintenance from "./AjoutMaintenance";
import CorrigerIntervention from "./CorrigerIntervention";

type Realisation = {
  id: string;
  occurrenceId: string | null;
  proprieteId: string;
  tacheId: string | null;
  propriete: string;
  titre: string | null;
  realiseeLe: string;
  dureeMin: number | null;
  coutCents: number | null;
  commentaire: string | null;
};

type Option = { id: string; libelle: string };

/** Historique des réalisations par propriété, filtrable, consultable hors connexion (données locales, DOM-040/041). */
export default function Historique() {
  const { t, langue } = useI18n();
  const [liste, setListe] = useState<Realisation[]>([]);
  const [erreur, setErreur] = useState<string | null>(null);
  const [proprieteId, setProprieteId] = useState("");
  const [tacheId, setTacheId] = useState("");
  const [du, setDu] = useState("");
  const [au, setAu] = useState("");
  // Choix des listes déroulantes : cumul de tout ce qui a été vu, pour qu'un filtre actif ne les vide pas.
  const [proprietes, setProprietes] = useState<Option[]>([]);
  const [taches, setTaches] = useState<Option[]>([]);
  const [filtre, setFiltre] = useState(false);
  const [rev, setRev] = useState(0); // relance la lecture après un ajout, une correction ou une suppression
  const [annonce, setAnnonce] = useState("");
  const titre = useRef<HTMLHeadingElement>(null);
  const [exportee, setExportee] = useState<string | null>(null); // propriété en cours d'impression
  // « Enregistrer au format PDF » de la fenêtre d'impression laisse choisir la destination (DOM-108).
  const exporter = (id: string, nom: string) => {
    flushSync(() => setExportee(id)); // le carnet doit être dans la page avant l'impression
    imprimer(`${t("hi.carnet")} - ${nom}`, () => setExportee(null));
  };
  const relire = (message: string) => {
    setAnnonce(message);
    setRev((n) => n + 1);
  };

  useEffect(() => {
    const f = {
      proprieteId: proprieteId || null,
      tacheId: tacheId || null,
      du: du || null,
      au: au || null,
    };
    invoke<Realisation[]>("historique_lister", { langue, filtre: f })
      .then((l) => {
        const v = Array.isArray(l) ? l : [];
        setListe(v);
        setErreur(null);
        const fusion = (an: Option[], nv: Option[]) => {
          const m = new Map(an.map((o) => [o.id, o]));
          nv.forEach((o) => m.set(o.id, o));
          return m.size === an.length ? an : [...m.values()];
        };
        setProprietes((a) =>
          fusion(
            a,
            v.map((r) => ({ id: r.proprieteId, libelle: r.propriete })),
          ),
        );
        setTaches((a) =>
          fusion(
            a,
            v
              .filter((r) => r.tacheId)
              .map((r) => ({ id: r.tacheId!, libelle: r.titre ?? t("hi.sansTitre") })),
          ),
        );
      })
      .catch((e) => setErreur(String(e)));
  }, [langue, proprieteId, tacheId, du, au, rev]); // eslint-disable-line react-hooks/exhaustive-deps

  const actif = proprieteId || tacheId || du || au;

  const groupes = new Map<string, Realisation[]>();
  // Par identifiant : deux propriétés de même nom ne doivent pas partager un carnet.
  liste.forEach((r) => groupes.set(r.proprieteId, [...(groupes.get(r.proprieteId) ?? []), r]));
  const carnet = exportee ? groupes.get(exportee) : undefined;
  const tache = taches.find((o) => o.id === tacheId);
  const filtres = [
    tache && `${t("hi.tache")} : ${tache.libelle}`,
    du && `${t("hi.du")} ${du}`,
    au && `${t("hi.au")} ${au}`,
  ].filter((f): f is string => !!f);

  return (
    <section className="ecran" aria-labelledby="titre-historique">
      <h2 id="titre-historique" ref={titre} tabIndex={-1}>
        {t("hi.titre")}
      </h2>
      <p role="status">{annonce}</p>
      <AjoutMaintenance onAjout={() => setRev((n) => n + 1)} />
      <Depenses key={rev} />
      <button
        type="button"
        className="btn-secondaire"
        aria-expanded={filtre}
        onClick={() => setFiltre(!filtre)}
      >
        <Icone nom="calendrier" />
        {t("hi.filtres")}
      </button>
      {(filtre || actif) && (
        <div role="group" aria-label={t("hi.filtres")} className="groupe-filtres">
          <label>
            {t("hi.propriete")}
            <select value={proprieteId} onChange={(e) => setProprieteId(e.target.value)}>
              <option value="">{t("hi.toutes")}</option>
              {proprietes.map((o) => (
                <option key={o.id} value={o.id}>
                  {o.libelle}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t("hi.tache")}
            <select value={tacheId} onChange={(e) => setTacheId(e.target.value)}>
              <option value="">{t("hi.toutes")}</option>
              {taches.map((o) => (
                <option key={o.id} value={o.id}>
                  {o.libelle}
                </option>
              ))}
            </select>
          </label>
          <label>
            {t("hi.du")}
            <input type="date" value={du} onChange={(e) => setDu(e.target.value)} />
          </label>
          <label>
            {t("hi.au")}
            <input type="date" value={au} onChange={(e) => setAu(e.target.value)} />
          </label>
        </div>
      )}
      {liste.length === 0 && !erreur && <p>{t("hi.aucun")}</p>}
      {liste.length > 0 && <p>{t("hi.aidePdf")}</p>}
      {[...groupes].map(([id, rs]) => (
        <section key={id} className="groupe-historique" aria-label={rs[0].propriete}>
          <h3>{rs[0].propriete}</h3>
          <button
            type="button"
            className="btn-secondaire"
            aria-label={t("hi.exporterTitre", { nom: rs[0].propriete })}
            onClick={() => exporter(id, rs[0].propriete)}
          >
            {t("hi.exporter")}
          </button>
          <ul>
            {rs.map((r) => (
              <li key={r.id}>
                <strong>{r.titre ?? t("hi.sansTitre")}</strong> {"· "}
                {r.realiseeLe}
                {r.dureeMin !== null && ` · ${t("hi.duree", { min: String(r.dureeMin) })}`}
                {r.coutCents !== null && ` · ${dollars(r.coutCents, langue)}`}
                {r.commentaire && <p className="pre-ligne">{r.commentaire}</p>}
                <CorrigerIntervention
                  r={r}
                  onModifie={() => relire(t("hi.enregistree"))}
                  onSupprime={() => {
                    titre.current?.focus();
                    relire(t("hi.supprimee"));
                  }}
                />
              </li>
            ))}
          </ul>
        </section>
      ))}
      {erreur && <p role="alert">{erreur}</p>}
      {carnet && (
        <CarnetImprime propriete={carnet[0].propriete} lignes={carnet} filtres={filtres} />
      )}
    </section>
  );
}
