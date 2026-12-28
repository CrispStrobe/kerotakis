export type Wall = "pet" | "glass";
export type Station = [heightMm: number, boreMm: number];
export interface VesselProfile {
  material: Wall;
  tenths: number;
  stations: Station[];
}

/** One bounded, locale-independent command token. Height increases from
 * floor to rim. Integrate the measured wall without rescaling its bore. */
export function profileSpec({ material, tenths, stations }: VesselProfile) {
  if ((material !== "glass" && material !== "pet") ||
      !Number.isInteger(tenths) || tenths < 1 || tenths > 30 ||
      stations.length < 2 || stations.length > 12 || stations[0]![0] !== 0) return null;
  const h = stations.at(-1)![0];
  if (h < 100 || h > 300) return null;
  let sum = 0;
  for (const [i, [y, d]] of stations.entries()) {
    if (!Number.isInteger(y) || !Number.isInteger(d) || d < 12 || d > 100 || d * 119 > 94 * h) return null;
    if (i) {
      const [base, a] = stations[i - 1]!;
      if (base >= y) return null;
      sum += (y - base) * (a*a + a*d + d*d);
    }
  }
  const capacity_ml = sum * Math.PI / 12000;
  if (capacity_ml < 150 || capacity_ml > 1500) return null;
  return {
    token: ["flask", "p", material, tenths, ...stations.map(p => p.join("x"))].join("_"),
    capacity_ml, height_cm: h / 10,
    profile: stations.map(([y, d]) => [127 - 119 * y / h, 119 * d / h]),
  };
}

export function parseProfile(token: string): VesselProfile | null {
  if (token.length > 116 || !token.startsWith("flask_p_")) return null;
  const [, , material, thickness, ...rows] = token.split("_");
  if (material !== "glass" && material !== "pet") return null;
  const stations: Station[] = rows.map(row => {
    const [y, d] = row.split("x");
    return [Number(y), Number(d)];
  });
  const result: VesselProfile = { material, tenths: Number(thickness), stations };
  return profileSpec(result)?.token === token ? result : null;
}

export function profileInput(material: Wall, mm: number | undefined, text: string) {
  if (!mm || text.length > 240) return null;
  const stations: Station[] = [];
  for (const row of text.trim().split(/\r?\n/)) {
    const pair = /^\s*(\d{1,3})[ \t,;]+(\d{1,3})\s*$/.exec(row);
    if (!pair) return null;
    stations.push([Number(pair[1]), Number(pair[2])]);
  }
  return profileSpec({material, tenths: mm * 10, stations});
}
