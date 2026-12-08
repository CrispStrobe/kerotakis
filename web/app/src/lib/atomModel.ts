import type { ElementInfo } from "./elements";

const FILLING_ORDER = [
  "1s", "2s", "2p", "3s", "3p", "4s", "3d", "4p", "5s", "4d", "5p", "6s",
  "4f", "5d", "6p", "7s", "5f", "6d", "7p",
] as const;
type SubshellName = typeof FILLING_ORDER[number];
type OrbitalKind = "s" | "p" | "d" | "f";
const ORBITALS: Record<OrbitalKind, number> = { s: 1, p: 3, d: 5, f: 7 };

// Deviations from the diagonal filling order in NIST SP 966 (June 2024).
// Its entries beyond hassium are theoretical configurations.
// https://www.nist.gov/system/files/documents/2024/06/25/NIST_periodictable_June24_iupac.pdf
const EXCEPTIONS: Record<number, Partial<Record<SubshellName, number>>> = {
  24: { "3d": 5, "4s": 1 },
  29: { "3d": 10, "4s": 1 },
  41: { "4d": 4, "5s": 1 },
  42: { "4d": 5, "5s": 1 },
  44: { "4d": 7, "5s": 1 },
  45: { "4d": 8, "5s": 1 },
  46: { "4d": 10, "5s": 0 },
  47: { "4d": 10, "5s": 1 },
  57: { "4f": 0, "5d": 1 },
  58: { "4f": 1, "5d": 1 },
  64: { "4f": 7, "5d": 1 },
  78: { "5d": 9, "6s": 1 },
  79: { "5d": 10, "6s": 1 },
  89: { "5f": 0, "6d": 1 },
  90: { "5f": 0, "6d": 2 },
  91: { "5f": 2, "6d": 1 },
  92: { "5f": 3, "6d": 1 },
  93: { "5f": 4, "6d": 1 },
  96: { "5f": 7, "6d": 1 },
  103: { "6d": 0, "7p": 1 },
  110: { "6d": 9, "7s": 1 },
  111: { "6d": 10, "7s": 1 },
};

interface IonConfiguration {
  label: string;
  charge: number;
  occupancy: Partial<Record<SubshellName, number>>;
}

// Introductory monatomic ion configurations. The changed occupancies follow
// OpenStax Chemistry §6.4, Electronic Structure of Atoms (Electron Configurations).
// https://openstax.org/books/chemistry/pages/6-4-electronic-structure-of-atoms-electron-configurations
const IONS: Record<string, IonConfiguration[]> = {
  Li: [{ label: "Li⁺", charge: 1, occupancy: { "2s": 0 } }],
  F: [{ label: "F⁻", charge: -1, occupancy: { "2p": 6 } }],
  Na: [{ label: "Na⁺", charge: 1, occupancy: { "3s": 0 } }],
  Mg: [{ label: "Mg²⁺", charge: 2, occupancy: { "3s": 0 } }],
  Cl: [{ label: "Cl⁻", charge: -1, occupancy: { "3p": 6 } }],
  K: [{ label: "K⁺", charge: 1, occupancy: { "4s": 0 } }],
  Ca: [{ label: "Ca²⁺", charge: 2, occupancy: { "4s": 0 } }],
  Fe: [
    { label: "Fe²⁺", charge: 2, occupancy: { "4s": 0 } },
    { label: "Fe³⁺", charge: 3, occupancy: { "3d": 5, "4s": 0 } },
  ],
};

export function ionConfigurations(element: ElementInfo): readonly IonConfiguration[] {
  return IONS[element.symbol] ?? [];
}

export function atomModel(element: ElementInfo, charge = 0) {
  const ion = ionConfigurations(element).find((candidate) => candidate.charge === charge);
  let remaining = element.z;
  const subshells = FILLING_ORDER.map((name) => {
    const n = Number(name[0]);
    const kind = name[1] as OrbitalKind;
    const orbitals = ORBITALS[kind];
    const filled = Math.min(remaining, 2 * orbitals);
    remaining -= filled;
    const electrons = ion?.occupancy[name] ?? EXCEPTIONS[element.z]?.[name] ?? filled;
    return {
      name, n, kind, electrons,
      boxes: Array.from({ length: orbitals }, (_, index) =>
        index + orbitals < electrons ? "↑↓" : index < electrons ? "↑" : ""),
    };
  }).filter((subshell) => subshell.electrons > 0)
    .sort((a, b) => a.n - b.n || ORBITALS[a.kind] - ORBITALS[b.kind]);

  const shells = Array.from({ length: subshells.at(-1)?.n ?? 0 }, (_, index) => {
    const n = index + 1;
    const electrons = subshells.filter((s) => s.n === n).reduce((sum, s) => sum + s.electrons, 0);
    return { n, electrons };
  });
  const innerTransition = element.category === "lanthanide" || element.category === "actinide";
  const transition = innerTransition || element.block === "d";
  const outer = shells[element.period - 1]?.electrons ?? 0;
  // Show nearby d/f occupancies separately. Bonding and oxidation state
  // determine which of these electrons participate for a particular metal.
  const inner = transition ? subshells.filter(({ n, kind }) =>
    (kind === "d" && n === element.period - 1)
    || (innerTransition && kind === "f" && n === element.period - 2)
  ) : [];
  return {
    subshells, shells, outer, inner, transition, predicted: element.z >= 109,
    electrons: element.z - (ion?.charge ?? 0),
    symbol: ion?.label ?? element.symbol,
  };
}

export function ionSubshellChanges(element: ElementInfo, charge: number) {
  const neutral = atomModel(element).subshells;
  const charged = atomModel(element, charge).subshells;
  return FILLING_ORDER.flatMap((name) => {
    const before = neutral.find((subshell) => subshell.name === name)?.electrons ?? 0;
    const after = charged.find((subshell) => subshell.name === name)?.electrons ?? 0;
    return before === after ? [] : [{ name, before, after }];
  });
}
