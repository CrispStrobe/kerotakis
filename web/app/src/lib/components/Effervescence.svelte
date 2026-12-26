<script lang="ts">
  import type { Glassware } from "../glassware";
  import { i18n, t } from "../i18n.svelte";
  import { profileFor } from "../fx/glassProfile";
  import { riseSpeed } from "../fx/wetProfile";
  import { bubblePeriodS } from "../magnitudes";
  import { bubbleTracks, surfacePop } from "./bubbleTracks";
  import { scatter } from "./vesselHelpers";

  let { id, glass, surface, bed, strength, rate, running, surfaceDisturbed = false, mode = "fizz", count }: {
    id: number;
    glass: Glassware;
    surface: number;
    bed: number;
    strength: number;
    rate?: number;
    running: boolean;
    surfaceDisturbed?: boolean;
    mode?: "fizz" | "ferment" | "absorb";
    count?: number;
  } = $props();

  const walls = $derived(profileFor(glass));
  const liquidClip = $derived(`v-${mode === "fizz" ? "gas" : mode}-liquid-${id}`);
  const visiblePeriod = $derived(rate === undefined ? undefined : bubblePeriodS(rate));
  const period = $derived.by(() => {
    if (mode === "absorb") return 2.4;
    if (mode === "ferment") return visiblePeriod ?? 1;
    return visiblePeriod === undefined ? 2.4 - 1.65 * strength
      : Math.max(.55, Math.min(3, visiblePeriod + 2.2 * (1 - strength)));
  });
  const ripples = $derived(surfaceDisturbed && mode === "fizz" ? Math.round(1 + 6 * strength) : 0);
  const drops = $derived(running && strength > .45 ? Math.round(ripples * strength) : 0);
  const tracks = $derived(bubbleTracks(walls, surface, bed, strength, count ?? Math.round(3 + 39 * strength))
    .map((track, i) => {
      // One fizz track represents a site releasing a bead and waiting for
      // it to surface. Add the trip through the actual liquid to the cadence.
      // Fermentation already reports an interval for the entire cycle.
      const speed = mode === "fizz"
        ? period * (.75 + .5 * scatter(i, 4)) + track.rise / riseSpeed(track.radius)
        : period;
      return { ...track, clock: `--speed:${speed}s;--phase:${-track.phase * speed}s` };
    }));
</script>

<g
  class={mode === "absorb" ? "gas-absorption" : "gas-production"}
  data-gas-motion={mode}
  class:running
  clip-path={`url(#vclip-${id})`}
  data-gas-rate-mol-s={rate?.toExponential(3)}
  data-bubble-period-s={visiblePeriod?.toFixed(2)}
  data-effervescence={mode === "fizz" ? strength.toFixed(3) : undefined}
  data-bubble-count={tracks.length}
  aria-label={mode !== "fizz" || rate === undefined ? undefined : t("gas production: {rate} mol per second", {
    rate: new Intl.NumberFormat(i18n.locale, { maximumSignificantDigits: 3 }).format(rate),
  })}
>
  <clipPath id={liquidClip}>
    <rect x={glass.ix} y={surface} width={glass.iw} height={Math.max(0, bed - surface)} />
  </clipPath>
  <g clip-path={`url(#${liquidClip})`}>
    {#each tracks as { x, y, radius, motion, clock }, i (i)}
      <g transform={`translate(${x} ${y})`} data-bubble-track={i} style={clock}>
        <g class="bubble" style={motion}>
          <circle r={radius} />
          <path d={`M${-radius * 0.62} ${-radius * 0.05} Q${-radius * 0.55} ${-radius * 0.7} ${radius * 0.12} ${-radius * 0.67}`} />
        </g>
      </g>
    {/each}
  </g>

  <!-- Every surface effect uses the x position and clock of its own bubble. -->
  {#each tracks.slice(0, ripples) as track, i (i)}
    {@const pop = surfacePop(walls, surface, track.x, track.radius, strength, i)}
    <g transform={`translate(${track.x} ${surface})`} data-surface-track={i} style={track.clock}>
      <ellipse class="ripple" rx={pop.ripple} ry={pop.ripple * .21} />
      {#if i < drops && pop.height > 0}
        <circle class="droplet" r={pop.drop}
          style={`--throw-x:${pop.drift}px;--throw-y:${-pop.height}px`} />
      {/if}
    </g>
  {/each}
</g>

<style>
  .bubble {
    transform: translate(var(--rest-x), var(--rest));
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
  /* Absorption follows the same wet path backwards, shrinking with depth. */
  .gas-absorption .bubble { animation-direction: reverse; }
  .gas-absorption .bubble circle { stroke: var(--instrument); }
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
    animation: pop var(--speed) var(--phase) linear infinite;
  }
  :global(.fx-gas) .gas-production .bubble,
  :global(.fx-gas) .gas-production .ripple,
  :global(.fx-gas) .gas-production .droplet,
  :global(.awaiting-pour) .running .bubble,
  :global(.awaiting-pour) .running .ripple,
  :global(.awaiting-pour) .running .droplet { animation-play-state: paused; }
  @keyframes rise {
    0% { opacity: 0; transform: translate(var(--x0), 0) scale(.5); }
    13% { opacity: 1; }
    22% { transform: translate(var(--x1), calc(-.25 * var(--rise))) scale(.68); }
    40% { transform: translate(var(--x2), calc(-.5 * var(--rise))) scale(.82); }
    58% { transform: translate(var(--x3), calc(-.75 * var(--rise))) scale(.94); }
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
    82% { opacity: .94; transform: translate(calc(.25 * var(--throw-x)), calc(.75 * var(--throw-y))); }
    88% { opacity: .88; transform: translate(calc(.5 * var(--throw-x)), var(--throw-y)); }
    96% { opacity: .63; transform: translate(calc(.833 * var(--throw-x)), calc(.556 * var(--throw-y))); }
    100% { opacity: 0; transform: translateX(var(--throw-x)) scale(.7); }
  }
  @media (prefers-reduced-motion: reduce) {
    .running .bubble,
    .running .ripple { animation: none; }
    .droplet { display: none; }
  }
</style>
