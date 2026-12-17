import { render } from "@testing-library/react";
import { expect, it } from "vitest";
import LogoDomio from "./LogoDomio";

/** Boîte englobante d'un chemin M/L/l/H/V/z en coordonnées absolues ou relatives. */
function boite(d: string) {
  const xs: number[] = [];
  const ys: number[] = [];
  let x = 0;
  let y = 0;
  for (const [, cmd, args] of d.matchAll(/([MLlHVz])([^MLlHVz]*)/g)) {
    const n = args.match(/-?\d*\.?\d+/g)?.map(Number) ?? [];
    if (cmd === "M" || cmd === "L") [x, y] = [n[0], n[1]];
    else if (cmd === "l") [x, y] = [x + n[0], y + n[1]];
    else if (cmd === "H") x = n[0];
    else if (cmd === "V") y = n[0];
    if (cmd !== "z") {
      xs.push(x);
      ys.push(y);
    }
    if (cmd === "M") {
      // « M10 15.5 16 10 » : les paires suivantes sont des lignes absolues.
      for (let i = 2; i + 1 < n.length; i += 2) {
        xs.push(n[i]);
        ys.push(n[i + 1]);
        [x, y] = [n[i], n[i + 1]];
      }
    }
  }
  return {
    cx: (Math.min(...xs) + Math.max(...xs)) / 2,
    cy: (Math.min(...ys) + Math.max(...ys)) / 2,
  };
}

it("la maison est centrée sur l'anneau (centre 16,16), à moins d'un point optique près", () => {
  const { container } = render(<LogoDomio />);
  const { cx, cy } = boite(container.querySelector("path")!.getAttribute("d")!);
  expect(cx).toBe(16);
  expect(Math.abs(cy - 16)).toBeLessThanOrEqual(0.6);
});

it("chaque logo affiché a son propre dégradé", () => {
  const { container } = render(
    <>
      <LogoDomio />
      <LogoDomio />
    </>,
  );
  const ids = [...container.querySelectorAll("linearGradient")].map((g) => g.id);
  expect(new Set(ids).size).toBe(2);
  expect(container.querySelector("circle")!.getAttribute("stroke")).toBe(`url(#${ids[0]})`);
});
