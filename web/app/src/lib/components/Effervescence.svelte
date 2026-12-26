<script lang="ts">
  import type { Glassware } from "../glassware";
  import { i18n, t } from "../i18n.svelte";
  import { profileFor } from "../fx/glassProfile";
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

  const walls = $derived(profileFor(glass));
  const surface = $derived(glass.by - liquidHeight);
  const count = $derived(Math.round(3 + 39 * strength));
  const visiblePeriod = $derived(rate === undefined ? undefined : bubblePeriodS(rate));
  const period = $derived(rate === undefined
    ? 2.4 - 1.65 * strength
    : Math.max(0.55, Math.min(3, (visiblePeriod ?? 1) + 2.2 * (1 - strength))));
  const ripples = $derived(surfaceDisturbed ? Math.round(1 + 6 * strength) : 0);
  const splashHeight = $derived(Math.min(surface - glass.rimY - 0.6, 2 + 11 * strength));
  const drops = $derived(surfaceDisturbed && running && strength > 0.45 && splashHeight > 1
    ? Math.round(ripples * strength)
    : 0);
  const fraction = (i: number, step: number) => ((i + 1) * step) % 1;
  const tracks = $derived(Array.from({ length: count }, (_, i) => {
    const radius = Math.min(liquidHeight * 0.28, (.82 + 1.3 * strength) * (0.46 + 0.65 * fraction(i, 0.41421356)));
    const sway = .55 + strength * 2.5;
    const margin = radius + sway;
    // A track reaching a neck must still be inside the glass at the top.
    const span = walls.right(surface) - walls.left(surface);
    const x = 50 + (fraction(i, 0.75487766) - .5) * Math.max(0, span - 2 * margin);
    const y = glass.by - radius - .5;
    const rise = Math.max(.5, y - surface - radius * .36);
    const speed = period * (.75 + .5 * fraction(i, 0.81917251));
    const phase = fraction(i, 0.56984029);
    return { x, y, radius, rise, sway, phase, speed, clock: `--speed:${speed}s;--phase:${-phase * speed}s` };
  }));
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
    {#each tracks as { x, y, radius, rise, sway, phase, clock }, i (i)}
      <g transform={`translate(${x} ${y})`} data-bubble-track={i} style={clock}>
        <g
          class="bubble"
          style={`--rise:${rise}px;--rest:${-rise * (.18 + .65 * phase)}px;--sway:${i % 2 === 0 ? sway : -sway}px`}
        >
          <circle r={radius} />
          <path d={`M${-radius * 0.62} ${-radius * 0.05} Q${-radius * 0.55} ${-radius * 0.7} ${radius * 0.12} ${-radius * 0.67}`} />
        </g>
      </g>
    {/each}
  </g>

  <!-- Every surface effect uses the x position and clock of its own bubble. -->
  {#each tracks.slice(0, ripples) as track, i (i)}
    {@const radius = Math.min(glass.iw * .24, track.radius * (2.1 + strength * 2.2))}
    <g transform={`translate(${track.x} ${surface})`} data-surface-track={i} style={track.clock}>
      <ellipse class="ripple" rx={radius} ry={radius * .21} />
      {#if i < drops}
        {@const direction = Math.sign(50 - track.x)}
        {@const reach = strength * (3 + 8 * fraction(i, 0.81917251))}
        <circle class="droplet" r={track.radius * .34}
          style={`--throw-x:${direction * reach}px;--throw-y:${-splashHeight * (.32 + .68 * fraction(i, 0.32471796))}px`} />
      {/if}
    </g>
  {/each}
</g>

<style>
  .bubble {
    transform: translateY(var(--rest));
  }
  .bubble circle {
    fill: color-mix(in srgb, white 28%, transparent);
    stroke: color-mix(in srgb, var(--ink) 33%, var(--cool));
    stroke-width: 0.31;
    stroke-opacity: .68;
  }
  .bubble path {
    fill: none;
    stroke: white;
    stroke-width: 0.31;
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
    36% { transform: translate(var(--sway), calc(-.53 * var(--rise))) scale(.82); }
    76% { opacity: 1; transform: translate(0, calc(-1 * var(--rise))); }
    81%, 100% { opacity: 0; transform: translate(0, calc(-1 * var(--rise))); }
  }
  @keyframes ripple {
    0%, 74% { opacity: 0; transform: scale(.26); }
    80% { opacity: .86; transform: scale(.46); }
    100% { opacity: 0; transform: scale(1.28); }
  }
  @keyframes pop {
    0%, 76% { opacity: 0; transform: translate(0, 0); }
    82% { opacity: .94; transform: translate(calc(.23 * var(--throw-x)), calc(.7 * var(--throw-y))); }
    88% { opacity: .88; transform: translate(calc(.5 * var(--throw-x)), var(--throw-y)); }
    96% { opacity: .63; transform: translate(calc(.84 * var(--throw-x)), calc(.53 * var(--throw-y))); }
    100% { opacity: 0; transform: translateX(var(--throw-x)) scale(.7); }
  }
  @media (prefers-reduced-motion: reduce) {
    .running .bubble,
    .running .ripple { animation: none; }
    .droplet { display: none; }
  }
</style>
