import { describe, expect, it } from "vitest";
// @ts-expect-error types Node absents du projet (même contournement que vite.config.ts)
import { readFileSync } from "node:fs";
import mainSource from "./main.tsx?raw";

// Vitest intercepte les imports CSS : lecture directe des feuilles de style pour les contrôler.
const lireCss = (nom: string) => readFileSync(`src/styles/${nom}`, "utf8") as string;
const tokensCss = lireCss("domio-tokens.css");
const appCss = lireCss("app.css");

const lireVariables = (css: string) =>
  Object.fromEntries(
    [...css.matchAll(/--([\w-]+)\s*:\s*([^;]+);/g)].map(([, nom, valeur]) => [
      nom,
      valeur.replace(/\s+/g, " ").trim(),
    ]),
  );

const jetons = lireVariables(tokensCss);

const luminance = (hex: string) => {
  const propre = hex.replace("#", "");
  const composantes = [0, 2, 4].map((i) => parseInt(propre.slice(i, i + 2), 16) / 255);
  const [r, g, b] = composantes.map((c) =>
    c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4),
  );
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};

const contraste = (a: string, b: string) => {
  const [clair, sombre] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (clair + 0.05) / (sombre + 0.05);
};

const resoudre = (valeur: string): string => {
  const ref = valeur.match(/^var\(--([\w-]+)\)$/);
  return ref ? resoudre(jetons[ref[1]]) : valeur;
};

describe("charte graphique Domio", () => {
  it("centralise les jetons officiels du kit graphique", () => {
    expect(jetons["domio-forest"]).toBe("#315b49");
    expect(jetons["domio-sage"]).toBe("#a8b99a");
    expect(jetons["domio-amber"]).toBe("#d9b45d");
    expect(jetons["domio-terracotta"]).toBe("#c77b5a");
    expect(jetons["domio-winter-blue"]).toBe("#91aab8");
    expect(jetons["domio-ivory"]).toBe("#f4f0e6");
    expect(jetons["domio-charcoal"]).toBe("#29362f");

    expect(jetons["color-brand"]).toBe("var(--domio-forest)");
    expect(jetons["color-brand-foreground"]).toBe("#ffffff");
    expect(jetons["color-background"]).toBe("var(--domio-ivory)");
    expect(jetons["color-surface"]).toBe("#ffffff");
    expect(jetons["color-text"]).toBe("var(--domio-charcoal)");
    expect(jetons["color-text-muted"]).toBe("#65736b");
    expect(jetons["color-border"]).toBe("#dde3da");

    expect(jetons["season-spring"]).toBe("var(--domio-sage)");
    expect(jetons["season-summer"]).toBe("var(--domio-amber)");
    expect(jetons["season-autumn"]).toBe("var(--domio-terracotta)");
    expect(jetons["season-winter"]).toBe("var(--domio-winter-blue)");

    expect(jetons["font-brand"]).toBe('"Manrope", "Avenir Next", "Segoe UI", sans-serif');
    expect(jetons["font-editorial"]).toBe('"Lora", Georgia, serif');
    expect(jetons["radius-sm"]).toBe("8px");
    expect(jetons["radius-md"]).toBe("14px");
    expect(jetons["radius-lg"]).toBe("20px");
    expect(jetons["radius-xl"]).toBe("28px");

    const degrade = jetons["domio-seasonal-gradient"];
    expect(degrade).toContain("135deg");
    for (const arret of [
      "#a8b99a 0%",
      "#d9b45d 29%",
      "#c77b5a 57%",
      "#91aab8 80%",
      "#a8b99a 100%",
    ]) {
      expect(degrade).toContain(arret);
    }
  });

  it("respecte les contrastes WCAG 2.2 AA des textes", () => {
    const paires: [string, string][] = [
      ["color-text", "color-background"],
      ["color-text", "color-surface"],
      ["color-brand", "color-surface"],
      ["color-brand", "color-background"],
      ["color-brand-foreground", "color-brand"],
      ["color-text-muted", "color-surface"],
    ];
    for (const [texte, fond] of paires) {
      expect(contraste(resoudre(jetons[texte]), resoudre(jetons[fond]))).toBeGreaterThanOrEqual(
        4.5,
      );
    }
    expect(
      contraste(resoudre(jetons["color-text"]), resoudre(jetons["color-brand-foreground"])),
    ).toBeGreaterThanOrEqual(4.5);
  });

  it("n'utilise aucune couleur ni style codé en dur dans la feuille applicative", () => {
    expect(appCss).not.toMatch(/#[0-9a-f]{3,8}\b/i);
    expect(appCss).not.toMatch(/\brgba?\(/i);
    expect(appCss).not.toMatch(/\bhsla?\(/i);

    const sources = import.meta.glob("./*.tsx", {
      query: "?raw",
      import: "default",
      eager: true,
    }) as Record<string, string>;
    for (const [chemin, code] of Object.entries(sources)) {
      if (chemin.endsWith(".test.tsx")) continue;
      expect(code, chemin).not.toContain("style={");
      expect(code, chemin).not.toMatch(/#[0-9a-f]{3,8}\b/i);
    }
  });

  it("applique le style partagé à tous les écrans", () => {
    const sources = import.meta.glob("./*.tsx", {
      query: "?raw",
      import: "default",
      eager: true,
    }) as Record<string, string>;
    for (const ecran of [
      "Sauvegarde",
      "Preferences",
      "TableauDeBord",
      "Planificateur",
      "Guides",
      "Interventions",
      "Historique",
      "Proprietes",
      "Parametres",
      "Onboarding",
    ]) {
      expect(sources[`./${ecran}.tsx`], ecran).toContain('className="ecran');
    }
    for (const panneau of [
      "Composants",
      "InfosComplementaires",
      "DocumentsGarantie",
      "SuiviIntervention",
      "NiveauCompetence",
      "OnboardingTelegram",
    ]) {
      expect(sources[`./${panneau}.tsx`], panneau).toContain('className="panneau"');
    }
  });

  it("embarque les polices officielles et la feuille de style au point d'entrée", () => {
    expect(mainSource).toContain("@fontsource/manrope/latin-400.css");
    expect(mainSource).toContain("@fontsource/manrope/latin-500.css");
    expect(mainSource).toContain("@fontsource/manrope/latin-600.css");
    expect(mainSource).toContain("@fontsource/manrope/latin-700.css");
    expect(mainSource).toContain("@fontsource/lora/latin-400-italic.css");
    expect(mainSource).toContain("./styles/domio-tokens.css");
    expect(mainSource).toContain("./styles/app.css");
  });
});
