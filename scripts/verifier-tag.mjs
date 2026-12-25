// ATL-228 — contrôle, avant le build de release, que le tag poussé correspond aux versions des fichiers.
// Usage : node scripts/verifier-tag.mjs vx.y.z   (code 1 si le tag est invalide ou diffère d'un fichier)
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { versionDe } from "./bump-version.mjs";
import { chargerLocale, resoudre } from "./livraison-config.mjs";

const TAG = /^v(\d+\.\d+\.\d+)$/;

/** Version du tag si elle est celle des fichiers de version, sinon erreur. */
export function verifierTag(racine, tag) {
  const m = TAG.exec(tag);
  if (!m) throw new Error(`tag invalide « ${tag} » (attendu vx.y.z)`);
  const lire = (f) => readFileSync(`${racine}/${f}`, "utf8");
  const motifs = resoudre(chargerLocale(racine).version, lire);
  for (const f of Object.keys(motifs)) {
    const v = versionDe(f, lire(f), motifs);
    if (v !== m[1]) throw new Error(`${f} porte ${v}, le tag demande ${m[1]}`);
  }
  return m[1];
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    console.log(verifierTag(".", process.argv[2] ?? ""));
  } catch (e) {
    console.error(e.message);
    process.exit(1);
  }
}
