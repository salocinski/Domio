// ATL-216, ATL-321 — change la version dans les fichiers déclarés par livraison.json (ATLAS : docs/VERIFICATION_RELEASE.md §2).
// Usage : node scripts/bump-version.mjs x.y.z   (n'écrit rien si un fichier est incohérent ou ne change pas)
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { chargerLocale, resoudre } from "./livraison-config.mjs";

const SEMVER = /^\d+\.\d+\.\d+$/;

/** Position de la version pour chaque motif du fichier (motifs = résultat de resoudre). */
const positions = (fichier, texte, motifs) =>
  motifs[fichier].map((re) => {
    const m = re.exec(texte);
    if (!SEMVER.test(m?.[1] ?? "")) throw new Error(`${fichier} : version introuvable`);
    return m.indices[1];
  });

/** Version portée par un fichier, ou erreur si un motif est absent ou si ses occurrences divergent. */
export function versionDe(fichier, texte, motifs) {
  const vues = new Set(positions(fichier, texte, motifs).map(([a, b]) => texte.slice(a, b)));
  if (vues.size !== 1) throw new Error(`${fichier} : versions incohérentes (${[...vues].join(", ")})`);
  return [...vues][0];
}

/** Texte du fichier avec la nouvelle version, et rien d'autre de changé. */
export function avecVersion(fichier, texte, version, motifs) {
  versionDe(fichier, texte, motifs);
  return positions(fichier, texte, motifs)
    .sort(([a], [b]) => b - a) // de la fin vers le début : les positions restantes ne bougent pas
    .reduce((t, [a, b]) => t.slice(0, a) + version + t.slice(b), texte);
}

/** Contrôle puis écrit les fichiers de version (racine = dossier du dépôt). Renvoie l'ancienne version. */
export function appliquer(racine, version, config = chargerLocale(racine)) {
  if (!SEMVER.test(version)) throw new Error(`version invalide « ${version} » (attendu x.y.z)`);
  const lire = (f) => readFileSync(`${racine}/${f}`, "utf8");
  const motifs = resoudre(config.version, lire);
  const textes = Object.fromEntries(Object.keys(motifs).map((f) => [f, lire(f)]));
  const anciennes = new Set(Object.entries(textes).map(([f, t]) => versionDe(f, t, motifs)));
  if (anciennes.size !== 1) throw new Error(`versions incohérentes entre les fichiers : ${[...anciennes].join(", ")}`);
  const [ancienne] = anciennes;
  if (ancienne === version) throw new Error(`la version ${version} est déjà celle des fichiers`);
  // tout est calculé avant la première écriture
  const nouveaux = Object.entries(textes).map(([f, t]) => [f, avecVersion(f, t, version, motifs)]);
  for (const [f, t] of nouveaux) writeFileSync(`${racine}/${f}`, t);
  return ancienne;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    const v = process.argv[2] ?? "";
    console.log(`${appliquer(".", v)} → ${v}`);
  } catch (e) {
    console.error(e.message);
    process.exit(1);
  }
}
