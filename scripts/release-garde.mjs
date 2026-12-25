// ATL-224 — garde des PR de release (docs/ETUDE_ATL-223_RELEASE_AUTONOME.md) : à appeler avant tout merge de release.
// Usage : node scripts/release-garde.mjs <n° de PR> [--apres-fusion]   (code 0 = autorisé ; 1 = refus, motifs sur stderr ; l'agent s'arrête, R9)
import { execFileSync } from "node:child_process";
import { pathToFileURL } from "node:url";
import { versionDe, avecVersion } from "./bump-version.mjs";
import { FICHIER, lireConfig, reference, resoudre } from "./livraison-config.mjs";

const SEMVER = /^\d+\.\d+\.\d+$/;
// Comparaison semver x.y.z (négatif si a < b).
export const cmp = (a, b) => {
  const [x, y] = [a, b].map((v) => v.split(".").map(Number));
  const i = x.findIndex((n, k) => n !== y[k]);
  return i < 0 ? 0 : x[i] - y[i];
};

/**
 * Logique pure. pr = { headRefName, title, baseRefName, state, isDraft, mergeable, fichiers: [chemins], checks: [{status, conclusion, state}] },
 * motifs = fichiers de version de la configuration de référence (ATL-321), base / head = { fichier: texte } pour ces fichiers, dernierTag = « x.y.z » (sans « v ») ou null.
 * Renvoie la liste des motifs de refus (vide = autorisé).
 * ATL-302 — `apresFusion` : la PR a déjà été fusionnée (par le propriétaire) ; on valide seulement la reprise
 * (tag, build, publication). `base` = parent de fusion, `head` = commit de fusion ; mêmes exigences sur le diff et la CI.
 */
export function evaluer({ pr, base, head, motifs, branche = "master", dernierTag, apresFusion = false, ciAttendue = true }) {
  const refus = [];
  const m = pr.headRefName.match(/^release\/(\d+\.\d+\.\d+)$/);
  const version = m?.[1];
  if (!version) refus.push(`branche « ${pr.headRefName} » : attendu release/x.y.z`);
  else if (pr.title !== `Release - ${version}`) refus.push(`titre « ${pr.title} » : attendu « Release - ${version} »`);
  if (pr.baseRefName !== branche) refus.push(`base « ${pr.baseRefName} » : attendu ${branche}`);
  if (pr.state !== (apresFusion ? "MERGED" : "OPEN")) refus.push(apresFusion ? `PR non fusionnée (${pr.state})` : `PR non ouverte (${pr.state})`);
  if (pr.isDraft) refus.push("PR en brouillon");
  if (!apresFusion && pr.mergeable !== "MERGEABLE") refus.push(`PR non fusionnable (${pr.mergeable})`);
  if (version && dernierTag && cmp(version, dernierTag) <= 0) refus.push(`version ${version} non supérieure au dernier tag v${dernierTag}`);
  const ok = (c) => (c.state ? c.state === "SUCCESS" : c.status === "COMPLETED" && ["SUCCESS", "SKIPPED", "NEUTRAL"].includes(c.conclusion));
  // ATL-313 : un projet sans workflow n'a aucun contrôle à exiger ; dès qu'un check existe il doit être vert.
  if (!pr.checks.length) ciAttendue && refus.push("aucun contrôle CI");
  else if (!pr.checks.every(ok)) refus.push("CI non verte (contrôle en cours ou en échec)");
  const attendus = Object.keys(motifs);
  const horsListe = pr.fichiers.filter((f) => !attendus.includes(f));
  const manquants = attendus.filter((f) => !pr.fichiers.includes(f));
  if (horsListe.length || manquants.length)
    refus.push(`diff : attendu exactement les fichiers de version (en trop : ${horsListe.join(", ") || "aucun"} ; absents : ${manquants.join(", ") || "aucun"})`);
  else if (version)
    for (const f of attendus) {
      // le fichier de tête doit être exactement la base avec la seule version remplacée (et elle doit changer)
      let attendu;
      try {
        attendu = versionDe(f, base[f], motifs) === version ? null : avecVersion(f, base[f], version, motifs);
      } catch {
        attendu = null;
      }
      if (attendu !== head[f]) refus.push(`${f} : autre chose que la ligne de version (ancienne → ${version}) a changé`);
    }
  return refus;
}

const executerReel = (cmd, args) => execFileSync(cmd, args, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });

/** Collecte gh/git puis évalue. `apresFusion` (ATL-302) : compare le commit de fusion à son premier parent. */
export function garde(numero, { apresFusion = false, executer: sh = executerReel } = {}) {
  // ATL-321 : la configuration vient de la branche par défaut, jamais de la PR ni de la copie de travail.
  const { defaut, contenu } = reference(sh);
  if (contenu === null) return [`${FICHIER} absent de la branche « ${defaut} » : le faire fusionner par le propriétaire`];
  const config = lireConfig(contenu);
  const j = JSON.parse(sh("gh", ["pr", "view", String(numero), "--json", "headRefName,title,baseRefName,state,isDraft,mergeable,files,statusCheckRollup,mergeCommit"]));
  const pr = { ...j, fichiers: j.files.map((f) => f.path), checks: j.statusCheckRollup };
  // après fusion la branche de tête peut avoir disparu : seule la base est récupérée
  sh("git", ["fetch", "--quiet", "--tags", "origin", ...(apresFusion ? [pr.baseRefName] : [pr.baseRefName, pr.headRefName])]);
  const fusion = j.mergeCommit?.oid;
  if (apresFusion && !fusion) return ["PR fusionnée sans commit de fusion lisible"];
  const [refBase, refHead] = apresFusion ? [`${fusion}^1`, fusion] : [`origin/${pr.baseRefName}`, `origin/${pr.headRefName}`];
  const lire = (ref) => (f) => sh("git", ["show", `${ref}:${f}`]);
  const motifs = resoudre(config.version, lire(refBase));
  const tags = sh("git", ["tag", "--list", "v*"]).split(/\r?\n/).map((t) => t.slice(1)).filter((v) => SEMVER.test(v));
  const dernierTag = tags.sort(cmp).at(-1) ?? null;
  const tous = (ref) => Object.fromEntries(Object.keys(motifs).map((f) => [f, lire(ref)(f)]));
  const fichiersLus = pr.fichiers.every((f) => Object.hasOwn(motifs, f));
  const ciAttendue = /\.ya?ml$/m.test(sh("git", ["ls-tree", "--name-only", refBase, "--", ".github/workflows/"]));
  return evaluer({
    pr, motifs, branche: config.branche ?? defaut, dernierTag, apresFusion, ciAttendue,
    base: fichiersLus ? tous(refBase) : {}, head: fichiersLus ? tous(refHead) : {},
  });
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    if (!/^\d+$/.test(process.argv[2] ?? "")) throw new Error("usage : node scripts/release-garde.mjs <n° de PR>");
    const refus = garde(process.argv[2], { apresFusion: process.argv.includes("--apres-fusion") });
    if (refus.length) {
      console.error(`REFUS PR #${process.argv[2]} :\n- ${refus.join("\n- ")}`);
      process.exit(1);
    }
    console.log(`OK PR #${process.argv[2]} : release autorisée par la garde`);
  } catch (e) {
    console.error(e.message);
    process.exit(1);
  }
}
