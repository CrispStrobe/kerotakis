<svelte:options namespace="svg" />

<script lang="ts">
  import type { Glassware } from "../glassware";
  import { t } from "../i18n.svelte";
  import type { SceneVessel } from "../host/EngineHost";
  import type { Effect } from "../magnitudes";
  import { wavelengthColour, wavelengthFromUnit } from "./vesselHelpers";

  let { geom, liquidH, vessel, formatReading, tempC, phReading, thermometerEffect, phProbeEffect, balanceEffect, pressureEffect, volumeEffect, conductivityEffect, calorimeterEffect, uvvisEffect }: {
    geom: Glassware;
    liquidH: number;
    vessel: SceneVessel;
    formatReading: (value: number, digits: number) => string;
    tempC: number;
    phReading: number | undefined;
    thermometerEffect: Effect | undefined;
    phProbeEffect: Effect | undefined;
    balanceEffect: Effect | undefined;
    pressureEffect: Effect | undefined;
    volumeEffect: Effect | undefined;
    conductivityEffect: Effect | undefined;
    calorimeterEffect: Effect | undefined;
    uvvisEffect: Effect | undefined;
  } = $props();
</script>

{#if thermometerEffect}
  {@const tipY = geom.by - Math.max(liquidH * 0.5, 10)}
  {@const reading = formatReading(thermometerEffect.reading ?? tempC, 1)}
  <g class="instrument thermometer-inst" aria-label={t("temperature probe: {value} °C", { value: reading })}>
    <rect class="meter-body thermometer-meter" x="14" y="2" width="25" height="19" rx="4" />
    <rect class="meter-screen" x="17" y="6" width="19" height="8" rx="1.5" />
    <text class="meter-value" x="26.5" y="12" text-anchor="middle">{reading}</text>
    <text class="meter-unit" x="26.5" y="18" text-anchor="middle">°C</text>
    <rect class="therm-stem" x="32" y="4" width="2" height={tipY - 4} rx="0.8" />
    <ellipse class="therm-bulb" cx="33" cy={tipY} rx="2.8" ry="3.2" />
    <rect class="therm-mercury" x="32.3" y={Math.max(tipY - 18, 10)} width="1.4" height={Math.min(18, tipY - 10)} rx="0.5" />
  </g>
{/if}
{#if phProbeEffect}
  {@const tipY = geom.by - Math.max(liquidH * 0.5, 10)}
  {@const measuredPh = phProbeEffect.reading ?? phReading}
  {@const reading = measuredPh === undefined ? "—" : formatReading(measuredPh, 2)}
  <g class="instrument ph-inst" aria-label={t("pH probe: {value}", { value: reading })}>
    <rect class="meter-body ph-meter" x="68" y="2" width="28" height="19" rx="4" />
    <rect class="meter-screen" x="71" y="6" width="22" height="8" rx="1.5" />
    <text class="meter-value" x="82" y="12" text-anchor="middle">{reading}</text>
    <text class="meter-unit" x="82" y="18" text-anchor="middle">pH</text>
    <rect class="probe-stem" x="64" y="4" width="2" height={tipY - 4} rx="0.8" />
    <ellipse class="probe-tip" cx="65" cy={tipY} rx="2.2" ry="3.6" />
    <path class="probe-wire" d="M65 4 C65 -1 72 -1 75 3" />
  </g>
{/if}
{#if balanceEffect}
  {@const reading = formatReading(balanceEffect.reading ?? vessel.mass_g, 2)}
  <g class="instrument balance-inst" aria-label={t("balance reading: {value} g", { value: reading })}>
    <rect class="balance-pan" x="19" y="120" width="62" height="5" rx="2.5" />
    <path class="balance-neck" d="M28 125 H72 L78 132 H22 Z" />
    <rect class="balance-body" x="16" y="131" width="68" height="8" rx="3" />
    <rect class="balance-screen" x="57" y="132.5" width="20" height="5" rx="1" />
    <text class="balance-value" x="67" y="136.4" text-anchor="middle">{reading} g</text>
    <circle class="balance-key" cx="22" cy="135" r="1.5" />
    <circle class="balance-key" cx="27" cy="135" r="1.5" />
  </g>
{/if}
{#if pressureEffect}
  {@const pressure = pressureEffect.reading ?? vessel.pressure_pa / 1000}
  {@const reading = formatReading(pressure, 1)}
  {@const needleAngle = -120 + Math.min(1, Math.max(0, pressure / 500)) * 240}
  <g class="instrument pressure-inst" aria-label={t("pressure gauge reading: {value} kPa", { value: reading })}>
    <path class="gauge-hose" d="M68 31 C61 35 60 42 57 49" />
    <circle class="gauge-case" cx="79" cy="20" r="15" />
    <path class="gauge-safe" d="M68.5 27.5 A13 13 0 1 1 89.5 27.5" />
    <path class="gauge-warning" d="M89.5 27.5 A13 13 0 0 0 92 19" />
    {#each [-120, -80, -40, 0, 40, 80, 120] as angle (angle)}
      <line class="gauge-tick" x1="79" y1="7.5" x2="79" y2="10" transform={`rotate(${angle} 79 20)`} />
    {/each}
    <line class="gauge-needle" x1="79" y1="20" x2="79" y2="10" transform={`rotate(${needleAngle} 79 20)`} />
    <circle class="gauge-pin" cx="79" cy="20" r="2" />
    <rect class="gauge-readout" x="68" y="24" width="22" height="6" rx="1.5" />
    <text class="gauge-value" x="79" y="28.4" text-anchor="middle">{reading}</text>
    <text class="gauge-unit" x="79" y="34" text-anchor="middle">kPa</text>
  </g>
{/if}
{#if volumeEffect}
  {@const volume = Math.max(0, volumeEffect.reading ?? 0)}
  {@const reading = formatReading(volume, volume < 100 ? 1 : 0)}
  {@const fraction = Math.min(1, volume / 1000)}
  {@const pistonX = 60 - fraction * 36}
  {@const handleX = pistonX - 18}
  <g class="instrument volume-inst" aria-label={t("gas volume meter reading: {value} mL", { value: reading })}>
    <path class="syringe-hose" d="M67 24 H75 C85 24 83 7 73 7 H58 Q50 7 50 14" />
    <rect class="syringe-barrel" x="20" y="14" width="47" height="20" rx="3" />
    <rect class="syringe-gas" x={pistonX} y="16" width={65 - pistonX} height="16" rx="1" />
    <line class="syringe-flange" x1="20" y1="11" x2="20" y2="37" />
    <line class="syringe-piston" x1={pistonX} y1="16" x2={pistonX} y2="32" />
    <line class="syringe-rod" x1={handleX} y1="24" x2={pistonX} y2="24" />
    <line class="syringe-handle" x1={handleX} y1="17" x2={handleX} y2="31" />
    {#each [26, 32, 38, 44, 50, 56, 62] as x, index (x)}
      <line class="syringe-tick" x1={x} y1="14" x2={x} y2={index % 2 === 0 ? 20 : 18} />
    {/each}
    <rect class="syringe-screen" x="24" y="38" width="39" height="10" rx="2" />
    <text class="syringe-value" x="43.5" y="45" text-anchor="middle">{reading} mL</text>
  </g>
{/if}
{#if conductivityEffect}
  {@const conductivity = Math.max(0, conductivityEffect.reading ?? 0)}
  {@const reading = formatReading(conductivity, conductivity < 100 ? 1 : 0)}
  {@const signal = Math.min(1, Math.log10(conductivity + 1) / 6)}
  {@const tipY = geom.by - Math.max(liquidH * 0.5, 10)}
  <g class="instrument conductivity-inst" style={`--conductivity:${signal};--conductivity-opacity:${0.25 + signal * 0.65}`} aria-label={t("modeled conductivity estimate: {value} µS/cm", { value: reading })}>
    <rect class="conductivity-meter" x="68" y="2" width="29" height="21" rx="4" />
    <rect class="conductivity-screen" x="71" y="6" width="23" height="8" rx="1.5" />
    <text class="conductivity-value" x="82.5" y="12" text-anchor="middle">≈{reading}</text>
    <text class="conductivity-unit" x="82.5" y="18" text-anchor="middle">µS/cm</text>
    <path class="conductivity-wire" d="M73 22 C68 28 65 27 64 33" />
    <rect class="conductivity-probe" x="61" y="31" width="6" height={Math.max(8, tipY - 31)} rx="2.5" />
    <line class="conductivity-electrode" x1="62.5" y1={tipY - 5} x2="62.5" y2={tipY} />
    <line class="conductivity-electrode" x1="65.5" y1={tipY - 5} x2="65.5" y2={tipY} />
  </g>
{/if}
{#if calorimeterEffect}
  {@const energy = calorimeterEffect.reading ?? 0}
  {@const reading = formatReading(energy, 2)}
  <g class="instrument calorimeter-inst" aria-label={t("calorimeter reading: {value} kJ relative to 25 °C", { value: reading })}>
    <path class="calorimeter-jacket" d={`M${Math.max(10, geom.ix - 5)} 66 L${Math.max(10, geom.ix - 5)} 128 Q50 138 ${Math.min(90, geom.ix + geom.iw + 5)} 128 L${Math.min(90, geom.ix + geom.iw + 5)} 66`} />
    <path class="calorimeter-lid" d={`M${Math.max(9, geom.ix - 6)} 66 H${Math.min(91, geom.ix + geom.iw + 6)}`} />
    <rect class="calorimeter-screen" x="34" y="121" width="32" height="9" rx="2" />
    <text class="calorimeter-value" x="50" y="127" text-anchor="middle">{energy >= 0 ? "+" : ""}{reading} kJ</text>
  </g>
{/if}
{#if uvvisEffect}
  {@const absorbance = Math.max(0, uvvisEffect.reading ?? 0)}
  {@const reading = formatReading(absorbance, 3)}
  {@const wavelength = wavelengthFromUnit(uvvisEffect.unit)}
  {@const wavelengthText = wavelength === null ? "—" : formatReading(wavelength, 0)}
  {@const beam = wavelengthColour(wavelength)}
  {@const transmittance = Math.pow(10, -absorbance)}
  <g class="instrument uvvis-inst" style={`--beam:${beam};--transmittance:${0.12 + transmittance * 0.88}`} aria-label={t("UV-Vis peak absorbance: {value} AU at {wavelength} nm", { value: reading, wavelength: wavelengthText })}>
    <rect class="uvvis-body" x="2" y="43" width="39" height="42" rx="7" />
    <path class="uvvis-lid" d="M5 54 Q21.5 43 38 54" />
    <rect class="uvvis-cuvette" x="18" y="50" width="8" height="18" rx="1" />
    <line class="uvvis-beam input" x1="6" y1="59" x2="18" y2="59" />
    <line class="uvvis-beam output" x1="26" y1="59" x2="37" y2="59" />
    <rect class="uvvis-screen" x="8" y="71" width="27" height="9" rx="2" />
    <text class="uvvis-value" x="21.5" y="76" text-anchor="middle">A {reading}</text>
    <text class="uvvis-wavelength" x="21.5" y="83" text-anchor="middle">{wavelengthText} nm</text>
  </g>
{/if}

<style>
  .instrument {
    opacity: 0;
    animation: instrument-in 0.4s ease-out forwards;
  }
  @keyframes instrument-in {
    from { opacity: 0; transform: translateY(-6px); }
    to { opacity: 1; transform: translateY(0); }
  }
  .therm-stem {
    fill: var(--edge-strong);
    opacity: 0.8;
  }
  .therm-bulb {
    fill: var(--hot, #c44);
    stroke: var(--edge-strong);
    stroke-width: 0.6;
  }
  .therm-mercury {
    fill: var(--hot, #c44);
    opacity: 0.7;
  }
  .probe-stem {
    fill: var(--dim);
    opacity: 0.8;
  }
  .probe-tip {
    fill: var(--cloud);
    stroke: var(--dim);
    stroke-width: 0.6;
  }
  .probe-wire {
    fill: none;
    stroke: var(--dim);
    stroke-width: 0.8;
  }
  .meter-body {
    fill: color-mix(in srgb, var(--instrument) 34%, var(--surface));
    stroke: var(--edge-strong);
    stroke-width: 0.8;
    filter: drop-shadow(0 1px 1px var(--shadow));
  }
  .thermometer-meter { fill: color-mix(in srgb, var(--hot) 20%, var(--surface)); }
  .ph-meter { fill: color-mix(in srgb, var(--discovery) 22%, var(--surface)); }
  .meter-screen {
    fill: color-mix(in srgb, var(--success) 18%, var(--ink));
    stroke: var(--edge-strong);
    stroke-width: 0.45;
  }
  .meter-value,
  .meter-unit {
    fill: var(--surface);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-weight: 800;
    pointer-events: none;
  }
  .meter-value { font-size: 4.5px; }
  .meter-unit { fill: var(--ink); font-size: 3.5px; }
  .balance-inst { opacity: 1; transform-origin: 50px 132px; animation: balance-settle .38s ease-out forwards; }
  .balance-pan { fill: color-mix(in srgb, var(--surface) 72%, var(--edge)); stroke: var(--edge-strong); stroke-width: .7; }
  .balance-neck { fill: color-mix(in srgb, var(--instrument) 16%, var(--surface)); stroke: var(--edge-strong); stroke-width: .7; }
  .balance-body { fill: color-mix(in srgb, var(--instrument) 28%, var(--surface)); stroke: var(--edge-strong); stroke-width: .8; }
  .balance-screen { fill: color-mix(in srgb, var(--success) 18%, var(--ink)); stroke: var(--edge-strong); stroke-width: .4; }
  .balance-value { fill: var(--surface); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 3.1px; font-weight: 850; }
  .balance-key { fill: var(--primary); }
  @keyframes balance-settle { 0% { transform: translateY(3px) scaleY(.96); } 55% { transform: translateY(-1px) scaleY(1.01); } 100% { transform: none; } }
  .pressure-inst { transform-origin: 79px 20px; }
  .gauge-hose { fill: none; stroke: var(--edge-strong); stroke-width: 2; stroke-linecap: round; }
  .gauge-case { fill: var(--surface); stroke: var(--edge-strong); stroke-width: 2; filter: drop-shadow(0 1px 1px var(--shadow)); }
  .gauge-safe, .gauge-warning { fill: none; stroke-width: 2.2; stroke-linecap: round; }
  .gauge-safe { stroke: var(--success); }
  .gauge-warning { stroke: var(--bad); }
  .gauge-tick { stroke: var(--dim); stroke-width: .7; }
  .gauge-needle { stroke: var(--hot); stroke-width: 1.5; stroke-linecap: round; transition: transform .45s cubic-bezier(.2,.8,.2,1); }
  .gauge-pin { fill: var(--hot); stroke: var(--surface); stroke-width: .7; }
  .gauge-readout { fill: color-mix(in srgb, var(--success) 18%, var(--ink)); }
  .gauge-value { fill: var(--surface); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 3.8px; font-weight: 850; }
  .gauge-unit { fill: var(--ink); font-size: 3px; font-weight: 800; }
  .volume-inst { transform-origin: 67px 24px; }
  .syringe-hose { fill: none; stroke: var(--ink); stroke-width: 1.8; stroke-linecap: round; }
  .syringe-barrel { fill: var(--surface-raised); stroke: var(--ink); stroke-width: 1.5; }
  .syringe-gas { fill: color-mix(in srgb, var(--cool) 38%, var(--surface)); transition: x .45s ease, width .45s ease; }
  .syringe-piston, .syringe-rod, .syringe-handle, .syringe-flange { stroke: var(--instrument); stroke-width: 2; stroke-linecap: round; transition: x1 .45s ease, x2 .45s ease; }
  .syringe-tick { stroke: var(--ink); stroke-width: .8; }
  .syringe-screen, .conductivity-screen { fill: color-mix(in srgb, var(--success) 18%, var(--ink)); }
  .syringe-value, .conductivity-value { fill: var(--surface); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 3.5px; font-weight: 850; }
  .syringe-value { font-size: 5px; }
  .conductivity-meter { fill: color-mix(in srgb, var(--cool) 24%, var(--surface)); stroke: var(--edge-strong); stroke-width: .8; filter: drop-shadow(0 1px 1px var(--shadow)); }
  .conductivity-unit { fill: var(--ink); font-size: 3px; font-weight: 800; }
  .conductivity-wire { fill: none; stroke: var(--dim); stroke-width: 1; }
  .conductivity-probe { fill: var(--cool); fill-opacity: var(--conductivity-opacity); stroke: var(--edge-strong); stroke-width: .7; }
  .conductivity-electrode { stroke: var(--action); stroke-width: 1; opacity: calc(.35 + var(--conductivity) * .65); }
  .calorimeter-jacket { fill: color-mix(in srgb, var(--cool) 12%, var(--surface)); fill-opacity: .88; stroke: var(--instrument); stroke-width: 2.2; }
  .calorimeter-lid { fill: none; stroke: var(--instrument); stroke-width: 2.2; stroke-linecap: round; }
  .calorimeter-screen, .uvvis-screen { fill: color-mix(in srgb, var(--success) 18%, var(--ink)); stroke: var(--edge-strong); stroke-width: .45; }
  .calorimeter-value, .uvvis-value { fill: var(--surface); font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 3.7px; font-weight: 850; }
  .uvvis-body { fill: color-mix(in srgb, var(--discovery) 20%, var(--surface)); stroke: var(--edge-strong); stroke-width: 1; filter: drop-shadow(0 1px 1px var(--shadow)); }
  .uvvis-lid { fill: color-mix(in srgb, var(--discovery) 12%, var(--surface)); stroke: var(--edge-strong); stroke-width: 1; }
  .uvvis-cuvette { fill: color-mix(in srgb, var(--glass) 72%, transparent); stroke: var(--edge-strong); stroke-width: .7; }
  .uvvis-beam { stroke: var(--beam); stroke-width: 2; stroke-linecap: round; }
  .uvvis-beam.output { opacity: var(--transmittance); }
  .uvvis-wavelength { fill: var(--ink); font-size: 3px; font-weight: 800; }
  @media (prefers-reduced-motion: reduce) {
    .instrument, .balance-inst { animation: none; opacity: 1; }
    .gauge-needle, .syringe-gas, .syringe-piston, .syringe-rod, .syringe-handle { transition: none; }
  }
</style>
