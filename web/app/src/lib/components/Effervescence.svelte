<script lang="ts">
  import type { Glassware } from "../glassware";
  import { i18n, t } from "../i18n.svelte";
  import { bubblePeriodS } from "../magnitudes";

  let { id, glass, liquidHeight, strength, rate, running, surfaceDisturbed }: {
    id: number;
    glass: Glassware;
    liquidHeight: number;
    strength: number;
    rate?: number;
    running: boolean;
    surfaceDisturbed: boolean;
  } = $props();

  const surface = $derived(glass.by - liquidHeight);
  const count = $derived(Math.round(3 + 39 * strength));
  const visiblePeriod = $derived(rate === undefined ? undefined : bubblePeriodS(rate));
  const period = $derived(rate === undefined
    ? 2.4 - 1.65 * strength
    : Math.max(0.55, Math.min(3, (visiblePeriod ?? 1) + 2.2 * (1 - strength))));
  const ripples = $derived(surfaceDisturbed ? Math.round(1 + 6 * strength) : 0);
  const splashHeight = $derived(Math.min(surface - glass.rimY - 0.6, 2 + 11 * strength));
  const drops = $derived(surfaceDisturbed && running && strength > 0.45 && splashHeight > 1
    ? Math.round(2 + 13 * strength)
    : 0);
  const fraction = (i: number, step: number) => ((i + 1) * step) % 1;
</script>

<g
  class="gas-production"
  class:running
  clip-path={`url(#vclip-${id})`}
  data-gas-rate-mol-s={rate?.toExponential(3)}
  data-bubble-period-s={visiblePeriod?.toFixed(2)}
  data-effervescence={strength.toFixed(3)}
  data-bubble-count={count}
  aria-label={rate === undefined ? undefined : t("gas production: {rate} mol per second", {
    rate: new Intl.NumberFormat(i18n.locale, { maximumSignificantDigits: 3 }).format(rate),
  })}
>
  <clipPath id={`v-gas-liquid-${id}`}>
    <rect x={glass.ix} y={surface} width={glass.iw} height={liquidHeight} />
  </clipPath>
  <g clip-path={`url(#v-gas-liquid-${id})`}>
    {#each Array.from({ length: count }, (_, i) => i) as i (i)}
      {@const radius = Math.min(liquidHeight * 0.28, (1.05 + 2.5 * strength) * (0.46 + 0.65 * fraction(i, 0.56984029)))}
      {@const sway = 0.55 + strength * 2.5}
      {@const x = glass.ix + radius + sway + fraction(i, 0.75487766) * Math.max(0, glass.iw - 2 * (radius + sway))}
      {@const y = glass.by - radius - 0.5}
      {@const rise = Math.max(0.5, y - surface - radius * 0.65)}
      {@const speed = period * (0.75 + 0.5 * fraction(i, 0.81917251))}
      {@const phase = fraction(i, 0.61803399)}
      <g transform={`translate(${x} ${y})`}>
        <g
          class="bubble"
          style={`--rise:${rise}px;--rest:${-rise * (0.18 + 0.65 * phase)}px;--sway:${(i % 2 === 0 ? sway : -sway)}px;--speed:${speed}s;--phase:${-phase * speed}s`}
        >
          <circle r={radius} />
          <path d={`M${-radius * 0.62} ${-radius * 0.05} Q${-radius * 0.55} ${-radius * 0.7} ${radius * 0.12} ${-radius * 0.67}`} />
        </g>
      </g>
    {/each}
  </g>

  {#each Array.from({ length: ripples }, (_, i) => i) as i (i)}
    {@const fractionAcross = 0.14 + 0.72 * fraction(i, 0.75487766)}
    {@const x = glass.ix + glass.iw * fractionAcross}
    {@const radius = Math.min(glass.iw * 0.24, 2.8 + (3.4 + fraction(i, 0.61803399) * 10) * strength)}
    {@const ripplePeriod = 0.57 + (1 - strength) * 0.65 + fraction(i, 0.81917251) * 0.26}
    <g transform={`translate(${x} ${surface + (i % 3 - 1) * 0.4})`}>
      <ellipse
        class="ripple"
        rx={radius}
        ry={radius * 0.21}
        style={`--speed:${ripplePeriod}s;--phase:${-ripplePeriod * fraction(i, 0.61803399)}s`}
      />
    </g>
  {/each}

  {#each Array.from({ length: drops }, (_, i) => i) as i (i)}
    {@const x = glass.ix + glass.iw * (0.1 + 0.8 * fraction(i, 0.75487766))}
    {@const radius = 0.55 + 0.8 * fraction(i, 0.56984029)}
    {@const speed = 0.66 + 0.42 * fraction(i, 0.61803399)}
    <g transform={`translate(${x} ${surface})`}>
      <circle
        class="droplet"
        r={radius}
        style={`--throw-x:${(i % 2 === 0 ? 1 : -1) * (2 + 5.2 * fraction(i, 0.81917251))}px;--throw-y:${-splashHeight * (0.32 + 0.68 * fraction(i, 0.32471796))}px;--speed:${speed}s;--phase:${-speed * fraction(i, 0.24512233)}s`}
      />
    </g>
  {/each}
</g>

<style>
  .bubble {
    transform: translateY(var(--rest));
  }
  .bubble circle {
    fill: color-mix(in srgb, white 28%, transparent);
    stroke: color-mix(in srgb, var(--ink) 58%, var(--cool));
    stroke-width: 0.72;
  }
  .bubble path {
    fill: none;
    stroke: white;
    stroke-width: 0.48;
    stroke-linecap: round;
  }
  .running .bubble {
    animation: rise var(--speed) var(--phase) linear infinite;
  }
  .ripple {
    fill: none;
    stroke: color-mix(in srgb, var(--ink) 48%, var(--cool));
    stroke-width: 0.9;
    opacity: 0.67;
  }
  .running .ripple {
    animation: ripple var(--speed) var(--phase) ease-out infinite;
  }
  .droplet {
    fill: color-mix(in srgb, white 72%, var(--cool));
    stroke: color-mix(in srgb, var(--ink) 44%, var(--cool));
    stroke-width: 0.5;
    animation: pop var(--speed) var(--phase) cubic-bezier(.33,.2,.56,.78) infinite;
  }
  @keyframes rise {
    0% { opacity: 0; transform: translate(0, 0) scale(.5); }
    13% { opacity: 1; }
    52% { transform: translate(var(--sway), calc(-.5 * var(--rise))) scale(.82); }
    89% { opacity: 1; }
    100% { opacity: 0; transform: translate(0, calc(-1 * var(--rise))); }
  }
  @keyframes ripple {
    0% { opacity: 0; transform: scale(.2); }
    16% { opacity: .8; }
    100% { opacity: 0; transform: scale(1.15); }
  }
  @keyframes pop {
    0%, 96%, 100% { opacity: 0; transform: translate(0, 0); }
    15%, 50% { opacity: .93; }
    46% { transform: translate(var(--throw-x), var(--throw-y)); }
    87% { opacity: .66; transform: translate(calc(1.7 * var(--throw-x)), -1px) scale(.72); }
  }
  @media (prefers-reduced-motion: reduce) {
    .running .bubble,
    .running .ripple { animation: none; }
    .droplet { display: none; }
  }
</style>
