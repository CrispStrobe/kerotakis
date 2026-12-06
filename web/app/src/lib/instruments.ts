/** Shared instrument names, shelf portraits, and readout symbols. */
export type InstrumentSpec = {
  token: string;
  label: string;
  /** The measurement symbol used in compact readouts. */
  glyph: string;
  /** Portrait in ToolIcon.svelte. */
  icon: string;
  purpose: string;
};

export const INSTRUMENTS: InstrumentSpec[] = [
  { token: "smell", label: "safe waft", glyph: "≋", icon: "waft", purpose: "check headspace odour safely" },
  { token: "thermometer", label: "thermometer", glyph: "🌡", icon: "thermometer", purpose: "measure sample temperature" },
  { token: "ph", label: "pH meter", glyph: "pH", icon: "ph-meter", purpose: "measure aqueous acidity" },
  { token: "balance", label: "balance", glyph: "⚖", icon: "balance", purpose: "measure total material mass" },
  { token: "volume", label: "gas volume meter", glyph: "mL", icon: "gas-syringe", purpose: "measure sealed gas volume" },
  { token: "conductivity", label: "conductivity meter", glyph: "⚡", icon: "conductivity", purpose: "estimate ionic conductivity" },
  { token: "pressure", label: "pressure gauge", glyph: "bar", icon: "manometer", purpose: "measure headspace pressure" },
  { token: "calorimeter", label: "calorimeter", glyph: "kJ", icon: "calorimeter", purpose: "measure enthalpy relative to 25 °C" },
  { token: "uvvis", label: "UV-Vis", glyph: "λ", icon: "spectrophotometer", purpose: "measure an absorbance spectrum" },
  { token: "eyes", label: "look closely", glyph: "🔍", icon: "magnifier", purpose: "inspect visible appearance" },
  { token: "chromatograph", label: "chromatograph", glyph: "Rf", icon: "chromatography-jar", purpose: "separate and compare components" },
  { token: "geiger", label: "Geiger counter", glyph: "Bq", icon: "geiger-counter", purpose: "measure radioactive activity" },
];

export const instrumentVerb = (token: string) => `measure:${token}`;

export function instrumentCommand(vessel: number, token: string): string {
  const target = `v${vessel + 1}`;
  if (token === "chromatograph") return `chromatograph ${target}`;
  if (token === "smell") return `smell ${target}`;
  return `measure ${target} ${token}`;
}
