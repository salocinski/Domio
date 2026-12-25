// ATL-237 — partie mécanique d'une livraison (skill /livraison) : préflight, bump, contrôles, PR, CI, garde, fusion, tag, build, publication.
// Usage : node scripts/livrer.mjs [x.y.z | patch | minor] [--dry-run] [--notes-file notes.md] [--pr-file pr.md]
// --dry-run : préflight, version et simulation du bump en mémoire ; AUCUNE écriture, aucun push, PR ni tag.
// Tout échec s'arrête net (code 1, R9) ; la fusion n'a lieu que si la garde sort en code 0. Jamais de suppression de tag ni de release.
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { appliquer, avecVersion, versionDe } from "./bump-version.mjs";
import { cmp, garde } from "./release-garde.mjs";
import { FICHIER, ciPresente, lireConfig, proposer, reference, resoudre } from "./livraison-config.mjs";

const SEMVER = /^\d+\.\d+\.\d+$/;
const dormir = (ms) => new Promise((r) => setTimeout(r, ms));

// ---------- logique pure (testée dans tools/livrer.test.mjs) ----------

/** Version à livrer. demande : undefined (déduite), "patch", "minor" ou « x.y.z » imposée ; dernierTag sans « v ». */
export function deduireVersion({ dernierTag, sujets, demande }) {
  // ATL-313 : premier tag d'un projet — aucune base pour déduire, la version doit être donnée.
  if (dernierTag == null) {
    if (!SEMVER.test(demande ?? "")) throw new Error("aucun tag vx.y.z : première livraison, donner la version (x.y.z)");
    return demande;
  }
  if (!SEMVER.test(dernierTag ?? "")) throw new Error(`dernier tag « ${dernierTag} » invalide (attendu x.y.z)`);
  if (demande && !["patch", "minor"].includes(demande) && !SEMVER.test(demande)) throw new Error(`version demandée « ${demande} » invalide (attendu x.y.z, patch ou minor)`);
  const [a, b, c] = dernierTag.split(".").map(Number);
  let version;
  if (demande && SEMVER.test(demande)) version = demande;
  else {
    if (!sujets.length) throw new Error(`aucun commit depuis v${dernierTag} : rien à livrer`);
    const minor = demande ? demande === "minor" : sujets.some((s) => /^Feat\b/i.test(s));
    version = minor ? `${a}.${b + 1}.0` : `${a}.${b}.${c + 1}`;
  }
  if (cmp(version, dernierTag) <= 0) throw new Error(`version ${version} non supérieure au dernier tag v${dernierTag}`);
  return version;
}

/** Erreurs transitoires (réseau, TLS, 5xx) : seules à justifier une relance. */
export const retentable = (e) => /timeout|timed out|handshake|ECONN|EOF|temporar|\b50[234]\b|could not resolve|dial tcp|connection reset/i.test(String(e?.message ?? e));

/** Relance bornée avec pause croissante (pause, 2×pause…) ; une erreur non transitoire remonte tout de suite. */
export async function avecRelance(fn, { essais = 3, pause = 2000, attendre = dormir, estRetentable = retentable } = {}) {
  for (let i = 1; ; i++) {
    try {
      return await fn();
    } catch (e) {
      if (!estRetentable(e)) throw e;
      if (i >= essais) throw new Error(`relances épuisées (${essais} essais) : ${e.message}`);
      await attendre(pause * i);
    }
  }
}

/** ATL-249 — « no checks reported » juste après l'ouverture de la PR : le workflow n'est pas encore enregistré, ce n'est pas un échec. */
export const sansCheck = (e) => /no checks reported/i.test(String(e?.message ?? e));

/**
 * Attend (relance bornée, pause croissante) que le premier check apparaisse. `lire` interroge gh sans --watch : toute autre
 * erreur (check en attente ou en échec, code 8 ou 1) prouve que des checks existent et n'est pas traitée ici.
 */
export async function attendrePremierCheck(lire, opts = {}) {
  try {
    await avecRelance(lire, { essais: 8, pause: 5000, ...opts, estRetentable: sansCheck });
  } catch (e) {
    if (sansCheck(e) || /relances épuisées/.test(e.message)) throw e;
  }
}

/** Enchaîne les étapes { nom, fait } ; s'arrête à la première qui échoue. */
export async function enchainer(etapes) {
  const faites = [];
  for (const { nom, fait } of etapes) {
    try {
      await fait();
      faites.push(nom);
    } catch (e) {
      return { ok: false, etape: nom, erreur: e.message, faites };
    }
  }
  return { ok: true, faites };
}

/** Chemins des artefacts de la configuration pour cette version. */
export const artefactsDe = (artefacts, version) => artefacts.map((a) => a.replaceAll("{version}", version));

/** Motifs de refus d'une release publiée (json de « gh release view --json isDraft,assets ») ; artefacts = ceux de la configuration. */
export function verifierRelease(j, version, artefacts) {
  const refus = [];
  if (j.isDraft) refus.push("release encore en brouillon");
  const attendus = artefactsDe(artefacts, version).map((a) => basename(a));
  const noms = (j.assets ?? []).map((a) => a.name).sort();
  if (JSON.stringify(noms) !== JSON.stringify([...attendus].sort())) refus.push(`assets ${JSON.stringify(noms)} : attendu ${JSON.stringify(attendus)}`);
  return refus;
}

/** Arguments validés : { demande, dryRun, notesFile, prFile }. */
export function lireArgs(argv) {
  const o = { demande: undefined, dryRun: false, notesFile: undefined, prFile: undefined };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a === "--dry-run") o.dryRun = true;
    else if (a === "--notes-file" || a === "--pr-file") {
      if (!argv[i + 1] || argv[i + 1].startsWith("--")) throw new Error(`${a} attend un chemin`);
      o[a === "--notes-file" ? "notesFile" : "prFile"] = argv[++i];
    } else if (a.startsWith("--") || o.demande) throw new Error(`argument inattendu « ${a} »`);
    else o.demande = a;
  }
  return o;
}

// ---------- appels shell (tableau d'arguments, jamais d'interpolation) ----------

const borner = (t, n = 15) => t.trim().split(/\r?\n/).slice(-n).join("\n");
/** Exécute une commande ; sortie bornée aux dernières lignes ; lève avec ces lignes en cas d'échec. */
function sh(cmd, args, options = {}) {
  const r = spawnSync(cmd, args, { encoding: "utf8", maxBuffer: 64 << 20, ...options });
  const sortie = `${r.stdout ?? ""}${r.stderr ?? ""}`;
  if (r.error) throw new Error(`${cmd} : ${r.error.message}`);
  if (r.status !== 0) throw new Error(`${[cmd, ...args.slice(0, 3)].join(" ")} → code ${r.status}\n${borner(sortie)}`);
  return sortie;
}
// Commandes écrites dans livraison.json (relu et fusionné par le propriétaire) : elles passent par le shell, rien n'y est interpolé.
const commande = (ligne) => sh(ligne, [], { shell: true });
const git = (...a) => sh("git", a).trim();
const gh = (...a) => avecRelance(async () => sh("gh", a));
const log = (m) => console.log(`[livrer] ${m}`);

const OUTIL_TABLEAU = join(process.env.APPDATA ?? "", "Atlas", "atlas-kanban.mjs");
const tableau = (...a) => sh("node", [OUTIL_TABLEAU, ...a]);
const TRAILER = "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>";

function preflight(dryRun, base) {
  const avert = [];
  const branche = git("branch", "--show-current");
  if (branche !== base) {
    if (!dryRun) throw new Error(`branche « ${branche} » : ${base} exigée`);
    avert.push(`branche « ${branche} » (${base} exigée en réel)`);
  }
  if (git("status", "--porcelain", "--untracked-files=no")) throw new Error(`fichiers suivis modifiés : ${base} doit être propre`);
  sh("git", ["fetch", "--quiet", "--tags", "origin", base]);
  if (git("rev-parse", "HEAD") !== git("rev-parse", `origin/${base}`)) {
    const m = `HEAD diffère de origin/${base} (synchroniser d'abord)`;
    if (dryRun) avert.push(m);
    else throw new Error(m);
  }
  const tags = git("tag", "--list", "v*").split(/\r?\n/).map((t) => t.slice(1)).filter((v) => SEMVER.test(v));
  const dernierTag = tags.sort(cmp).at(-1) ?? null;
  const sujets = git("log", dernierTag ? `v${dernierTag}..HEAD` : "HEAD", "--format=%s").split(/\r?\n/).filter(Boolean);
  return { dernierTag, sujets, avert };
}

/**
 * Configuration de la livraison. En réel : celle de la branche par défaut, rien d'autre ; si elle n'existe pas encore,
 * elle est proposée (projet reconnu), écrite, et la livraison s'arrête pour relecture. En dry-run : la copie de travail.
 */
function chargerConfig(dryRun) {
  const { defaut, contenu } = reference(sh);
  const local = existsSync(FICHIER) ? readFileSync(FICHIER, "utf8") : null;
  if (dryRun) {
    const p = local === null && proposer(".");
    if (local === null && !p) throw new Error(`${FICHIER} absent et projet non reconnu : le rédiger (voir le skill /livraison)`);
    if (p) log(`${FICHIER} absent, configuration proposée :\n${JSON.stringify(p, null, 2)}`);
    else if (local.replaceAll("\r", "") !== contenu?.replaceAll("\r", "")) log(`attention : ${FICHIER} diffère de origin/${defaut} (la version fusionnée fait foi en réel)`);
    const config = lireConfig(local ?? JSON.stringify(p));
    return { config, base: config.branche ?? defaut };
  }
  if (contenu === null) {
    if (local !== null) throw new Error(`${FICHIER} n'est pas encore sur origin/${defaut} : le faire fusionner par le propriétaire`);
    const p = proposer(".");
    if (!p) throw new Error(`${FICHIER} absent et projet non reconnu : le rédiger (voir le skill /livraison), puis le faire fusionner`);
    writeFileSync(FICHIER, `${JSON.stringify(p, null, 2)}\n`);
    throw new Error(`${FICHIER} créé : à relire, commiter et faire fusionner sur ${defaut} par le propriétaire, puis relancer`);
  }
  const config = lireConfig(contenu);
  return { config, base: config.branche ?? defaut };
}

async function main() {
  const { demande, dryRun, notesFile, prFile } = lireArgs(process.argv.slice(2));
  const { config, base } = await avecRelance(async () => chargerConfig(dryRun));
  const fichier = (f, nom) => {
    if (!f) { if (dryRun) return undefined; throw new Error(`${nom} requis (hors --dry-run)`); }
    const p = resolve(f);
    if (!existsSync(p)) throw new Error(`${nom} : fichier introuvable « ${f} »`);
    return p;
  };
  const notes = fichier(notesFile, "--notes-file");
  const corpsPr = fichier(prFile, "--pr-file");

  const { mode } = config.build;
  const ci = ciPresente(".");
  const { dernierTag, sujets, avert } = preflight(dryRun, base);
  avert.forEach((a) => log(`attention : ${a}`));
  const version = deduireVersion({ dernierTag, sujets, demande });
  log(`dernier tag v${dernierTag}, ${sujets.length} commit(s) → version ${version}`);
  const enCours = tableau("list").split(/\r?\n/).filter((l) => /^\d+\s+(doing|review)\s/.test(l));
  if (enCours.length) log(`cartes en cours (à exclure ou terminer, nommer dans la PR) :\n${enCours.join("\n")}`);
  const lire = (f) => readFileSync(f, "utf8");
  const motifs = resoudre(config.version, lire);
  const fichiers = Object.keys(motifs);

  if (dryRun) {
    for (const f of fichiers) avecVersion(f, lire(f), version, motifs); // simulation : lève si incohérent
    const anciennes = new Set(fichiers.map((f) => versionDe(f, lire(f), motifs)));
    if (anciennes.size !== 1) throw new Error(`versions incohérentes : ${[...anciennes].join(", ")}`);
    log(`DRY-RUN : bump simulé (${[...anciennes][0]} → ${version}) sur ${fichiers.join(", ")}. Étapes réelles : carte, branche release/${version}, bump, ${config.controles.length} contrôle(s), commit, push, PR, CI (si workflow), garde, fusion, tag, build (${mode}), publication. Rien n'a été écrit ni poussé.`);
    return;
  }

  const branche = `release/${version}`;
  const tag = `v${version}`;
  const ctx = {};
  const etapes = [
    { nom: "carte de livraison", fait: () => {
      const m = tableau("add", `Livraison ${version}`, "--prio", "P2").match(/[A-Z]+-(\d+)/);
      if (!m) throw new Error("numéro de carte introuvable");
      ctx.carte = m[1];
      tableau("take", ctx.carte);
    } },
    { nom: "branche et bump", fait: () => { git("switch", "-c", branche); appliquer(".", version, config); } },
    ...config.controles.map((c) => ({ nom: c, fait: () => commande(c) })),
    { nom: "commit", fait: () => { git("add", "--", ...fichiers); git("commit", "-m", `Release - ${version}`, "-m", TRAILER); } },
    { nom: "push de la branche", fait: () => gh0("push", "-u", "origin", branche) },
    { nom: "PR de release", fait: async () => {
      const url = (await gh("pr", "create", "--base", base, "--head", branche, "--title", `Release - ${version}`, "--body-file", corpsPr)).trim().split(/\r?\n/).at(-1);
      ctx.pr = url.match(/\/pull\/(\d+)/)?.[1];
      if (!ctx.pr) throw new Error(`numéro de PR introuvable dans « ${url} »`);
      log(`PR #${ctx.pr} : ${url}`);
    } },
    // ATL-313 : sans workflow, aucune CI à attendre (la garde n'exige alors aucun contrôle).
    ...(ci ? [{ nom: "CI", fait: async () => {
      await attendrePremierCheck(async () => sh("gh", ["pr", "checks", ctx.pr])); // ATL-249 : le workflow met quelques secondes à apparaître
      return avecRelance(async () => sh("gh", ["pr", "checks", ctx.pr, "--watch"]));
    } }] : []),
    { nom: "garde", fait: async () => {
      // ATL-302 — le propriétaire a pu fusionner la PR à la main : on valide alors la reprise (commit de fusion vs son parent)
      const fusionnee = async () => JSON.parse(await gh("pr", "view", ctx.pr, "--json", "state")).state === "MERGED";
      ctx.fusionnee = await fusionnee();
      let refus = await avecRelance(async () => garde(ctx.pr, { apresFusion: ctx.fusionnee }));
      if (refus.length && !ctx.fusionnee && (await fusionnee())) { // fusion survenue pendant la garde
        ctx.fusionnee = true;
        refus = garde(ctx.pr, { apresFusion: true });
      }
      if (refus.length) throw new Error(`garde : REFUS\n- ${refus.join("\n- ")}`);
    } },
    { nom: "fusion", fait: () => { if (ctx.fusionnee) return log(`PR #${ctx.pr} déjà fusionnée par le propriétaire : reprise au tag`); return gh("pr", "merge", ctx.pr, "--merge"); } },
    { nom: `sync ${base}`, fait: () => { git("switch", base); sh("git", ["pull", "--quiet", "--ff-only", "origin", base]); } },
    { nom: "tag", fait: () => { git("tag", tag); return gh0("push", "origin", tag); } },
    ...(mode === "workflow" ? [{ nom: "workflow de build", fait: async () => {
      const wf = config.build.workflow ?? "release.yml";
      let id;
      for (let i = 0; i < 10 && !id; i++) {
        id = JSON.parse(await gh("run", "list", "--workflow", wf, "--branch", tag, "--limit", "1", "--json", "databaseId"))[0]?.databaseId;
        if (!id) await dormir(5000);
      }
      if (!id) throw new Error(`aucun run ${wf} pour ${tag}`);
      await avecRelance(async () => sh("gh", ["run", "watch", String(id), "--exit-status"]));
    } }] : []),
    ...(mode === "local" ? [{ nom: "build local", fait: () => {
      commande(config.build.commande);
      const absents = artefactsDe(config.artefacts, version).filter((a) => !existsSync(a));
      if (absents.length) throw new Error(`artefact(s) absent(s) après le build : ${absents.join(", ")}`);
    } }] : []),
    { nom: "publication", fait: async () => {
      const titre = `${config.nom} ${version}`;
      if (mode === "workflow") await gh("release", "edit", tag, "--title", titre, "--notes-file", notes, "--draft=false", "--latest");
      else await gh("release", "create", tag, ...(mode === "local" ? artefactsDe(config.artefacts, version) : []), "--verify-tag", "--title", titre, "--notes-file", notes, "--latest");
      const refus = verifierRelease(JSON.parse(await gh("release", "view", tag, "--json", "isDraft,assets,url")), version, config.artefacts);
      if (refus.length) throw new Error(`vérification : ${refus.join(" ; ")}`);
      ctx.url = JSON.parse(await gh("release", "view", tag, "--json", "url")).url;
    } },
    { nom: "clôture de la carte de livraison", fait: () => tableau("done", ctx.carte, "--note", `[RESOLUTION ${new Date().toISOString().slice(0, 10)}] release ${version} publiée : ${ctx.url} (PR #${ctx.pr})`) },
  ];
  const res = await enchainer(etapes);
  if (!res.ok) {
    console.error(`[livrer] ARRÊT à l'étape « ${res.etape} » (R9) : ${res.erreur}\nfaites : ${res.faites.join(", ") || "aucune"}`);
    process.exit(1);
  }
  log(`release ${version} publiée : ${ctx.url}. Reste à l'agent : clore les cartes du lot dont la PR est MERGED, lister les cases manuelles non vérifiées.`);
}
// push git avec relance (git push n'est pas passé par gh)
const gh0 = (...a) => avecRelance(async () => sh("git", a));

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  main().catch((e) => {
    console.error(`[livrer] ARRÊT (R9) : ${e.message}`);
    process.exit(1);
  });
}
