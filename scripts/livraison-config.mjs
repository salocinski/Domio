// ATL-321 — ce qui change d'un projet à l'autre est déclaré dans livraison.json (racine, suivi par git) ; le déroulé est commun.
// La livraison et la garde lisent ce fichier sur la branche par défaut du dépôt, jamais dans la PR de release.
// Sans fichier, une configuration est proposée pour les projets Tauri (ATL-313) ; les autres le rédigent à la main.
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { posix } from "node:path";

export const FICHIER = "livraison.json";
const V = String.raw`(\d+\.\d+\.\d+)`;
const echapper = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** Nom du paquet dans le texte d'un Cargo.toml (section [package]), ou null. */
export function crateDe(cargoToml) {
  return /^\[package\][^[]*?^name\s*=\s*"([^"]+)"/ms.exec(cargoToml)?.[1] ?? null;
}

// Formats reconnus par nom de fichier : des motifs dont le groupe 1 est la version (tous doivent être présents et d'accord).
const json = () => [new RegExp(`"version":\\s*"${V}"`, "d")];
const toml = () => [new RegExp(`^version\\s*=\\s*"${V}"`, "md")];
const FORMATS = {
  "package.json": json,
  "tauri.conf.json": json,
  "package-lock.json": () => [new RegExp(`^ {2}"version": "${V}"`, "md"), new RegExp(`"packages":\\s*\\{\\s*"":\\s*\\{[^{}]*?"version":\\s*"${V}"`, "d")],
  "Cargo.toml": toml,
  "pyproject.toml": toml,
  "VERSION": () => [new RegExp(`^${V}\\s*$`, "d")],
  // l'entrée du crate voisin, pas celle d'une dépendance
  "Cargo.lock": (fichier, lire) => {
    const manifeste = posix.join(posix.dirname(fichier), "Cargo.toml");
    const crate = crateDe(lire(manifeste));
    if (!crate) throw new Error(`${manifeste} : nom du paquet introuvable`);
    return [new RegExp(`name = "${echapper(crate)}"\\r?\\nversion = "${V}"`, "d")];
  },
};

/** { fichier: [motifs] } pour la liste « version » d'une configuration validée ; lire(chemin) sert au Cargo.lock. */
export const resoudre = (version, lire) =>
  Object.fromEntries(version.map((v) =>
    typeof v === "string" ? [v, FORMATS[posix.basename(v)](v, lire)] : [v.fichier, [new RegExp(v.motif, "md")]]));

const texte = (v) => typeof v === "string" && v.trim() !== "";
const relatif = (v) => texte(v) && !v.includes("\\") && !/^(\/|[a-z]:)/i.test(v) && !v.split("/").includes("..");

/** Configuration validée à partir du texte de livraison.json ; toute anomalie lève (une clé mal écrite aussi). */
export function lireConfig(contenu) {
  let c;
  try {
    c = JSON.parse(contenu);
  } catch (e) {
    throw new Error(`${FICHIER} : JSON illisible (${e.message})`);
  }
  const exiger = (ok, motif) => {
    if (!ok) throw new Error(`${FICHIER} : ${motif}`);
  };
  const cles = (o, permises, ou) => {
    exiger(o && typeof o === "object" && !Array.isArray(o), `${ou} doit être un objet`);
    const inconnues = Object.keys(o).filter((k) => !permises.includes(k));
    exiger(!inconnues.length, `clé(s) inconnue(s) dans ${ou} : ${inconnues.join(", ")}`);
  };
  cles(c, ["nom", "branche", "version", "controles", "build", "artefacts"], "la racine");
  exiger(texte(c.nom), "« nom » requis");
  exiger(c.branche === undefined || texte(c.branche), "« branche » doit être un nom de branche");
  exiger(Array.isArray(c.version) && c.version.length, "« version » : liste de fichiers requise");
  const fichiers = c.version.map((v) => {
    if (typeof v !== "string") {
      cles(v, ["fichier", "motif"], "version[]");
      exiger(texte(v.motif), "version[] : « motif » requis");
      new RegExp(v.motif); // lève sur un motif invalide
    }
    const f = typeof v === "string" ? v : v.fichier;
    exiger(relatif(f) && f !== FICHIER, `fichier de version « ${f} » refusé (chemin relatif au dépôt, hors ${FICHIER})`);
    exiger(typeof v !== "string" || Object.hasOwn(FORMATS, posix.basename(f)), `format inconnu « ${f} » : déclarer { "fichier", "motif" }`);
    return f;
  });
  exiger(new Set(fichiers).size === fichiers.length, "fichier de version en double");
  exiger(Array.isArray(c.controles) && c.controles.every(texte), "« controles » : liste de commandes requise (vide permise)");
  cles(c.build, ["mode", "commande", "workflow"], "build");
  const { mode, commande, workflow } = c.build;
  exiger(["workflow", "local", "aucun"].includes(mode), "build.mode : workflow, local ou aucun");
  exiger(mode === "local" ? texte(commande) : commande === undefined, "build.commande : requise en mode local, et là seulement");
  exiger(workflow === undefined || (mode === "workflow" && /^[\w.-]+\.ya?ml$/.test(workflow)), "build.workflow : nom d'un fichier de .github/workflows, en mode workflow");
  const artefacts = c.artefacts ?? [];
  exiger(Array.isArray(artefacts) && artefacts.every(relatif), "« artefacts » : liste de chemins relatifs");
  exiger(mode === "aucun" ? !artefacts.length : artefacts.length, "« artefacts » : requis avec un build, vide sans build");
  return { ...c, artefacts };
}

/** Configuration proposée pour le projet Tauri à `racine` (productName et nom du paquet exigés), ou null. */
export function proposer(racine = ".") {
  try {
    const nom = JSON.parse(readFileSync(`${racine}/src-tauri/tauri.conf.json`, "utf8")).productName;
    if (!texte(nom) || !crateDe(readFileSync(`${racine}/src-tauri/Cargo.toml`, "utf8"))) return null;
    const npm = JSON.parse(readFileSync(`${racine}/package.json`, "utf8")).scripts ?? {};
    const manifeste = "--quiet --manifest-path src-tauri/Cargo.toml";
    const build = existsSync(`${racine}/.github/workflows/release.yml`);
    return {
      nom,
      version: ["package.json", "src-tauri/tauri.conf.json", "src-tauri/Cargo.toml", "src-tauri/Cargo.lock"],
      controles: [
        ...Object.entries({ build: "npm --silent run build", test: "npm --silent test", lint: "npm --silent run lint" }).filter(([s]) => s in npm).map(([, c]) => c),
        `cargo clippy ${manifeste} --all-targets -- -D warnings`,
        `cargo test ${manifeste}`,
      ],
      build: { mode: build ? "workflow" : "aucun" },
      artefacts: build ? [`${nom}_{version}_x64-setup.exe`, `${nom}_{version}_x64_en-US.msi`] : [],
    };
  } catch {
    return null;
  }
}

/** Configuration du dossier courant : livraison.json, sinon la proposition Tauri (scripts lancés hors livraison). */
export function chargerLocale(racine = ".") {
  const f = `${racine}/${FICHIER}`;
  if (existsSync(f)) return lireConfig(readFileSync(f, "utf8"));
  const p = proposer(racine);
  if (!p) throw new Error(`${FICHIER} absent et projet non reconnu`);
  return p;
}

/**
 * Référence de confiance : la branche par défaut du dépôt (donnée par GitHub) et le livraison.json qu'elle porte.
 * executer(cmd, args) renvoie la sortie ou lève. { defaut, contenu } ; contenu null si le fichier n'y est pas.
 */
export function reference(executer) {
  const defaut = executer("gh", ["repo", "view", "--json", "defaultBranchRef", "-q", ".defaultBranchRef.name"]).trim();
  if (!defaut) throw new Error("branche par défaut du dépôt introuvable");
  executer("git", ["fetch", "--quiet", "origin", defaut]);
  const present = executer("git", ["ls-tree", "--name-only", `origin/${defaut}`, "--", FICHIER]).trim() !== "";
  return { defaut, contenu: present ? executer("git", ["show", `origin/${defaut}:${FICHIER}`]) : null };
}

/** Le projet a-t-il au moins un workflow GitHub ? Sans CI, la garde n'exige pas de contrôle et la livraison saute l'attente. */
export function ciPresente(racine = ".") {
  const d = `${racine}/.github/workflows`;
  return existsSync(d) && readdirSync(d).some((f) => /\.ya?ml$/.test(f));
}
