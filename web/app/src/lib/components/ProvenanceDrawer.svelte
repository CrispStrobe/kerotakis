<script lang="ts">
  /**
   * ProvenanceReport carries the engine's decisions for this step.
   * The explanations below describe what each model can do in general.
   *
   * Registers (GUI-090's rule): lv1 gets the one line a learner can act on
   * — who answered, on what data. lv2 and lv3 get the whole chain, the
   * datasets with their literature sources, the validity notes and the
   * refusals. The honesty items are shown at EVERY register: a gap in the
   * model is not an advanced topic.
   */
  import { t } from "../i18n.svelte";
  import { engineText } from "../engineText";
  import type { ProvenanceReport, ProvenanceRoute } from "../provenance";

  let {
    report,
    register = "lv1",
    showFullDetails = false,
    onclose,
  }: {
    report: ProvenanceReport;
    register?: string;
    showFullDetails?: boolean;
    onclose: () => void;
  } = $props();

  let expanded = $state(false);
  const detailed = $derived(showFullDetails || register !== "lv1" || expanded);
  const contributions = $derived([...new Set(report.routes
    .filter((route) => route.outcome === "answered" && route.eventCount > 0)
    .map((route) => route.kind))]);

  /**
   * `NotModelledCause`, as words. The kebab id is what a reader groups by
   * and is not English, so it cannot be handed to the dictionary directly
   * — `t("no-solver")` would render the tag. Each label is the one-line
   * meaning the variant's own doc comment gives it in `ops.rs`.
   */
  const CAUSE_LABELS: Record<string, string> = {
    "no-solution": "no aqueous solution has been characterised",
    "nothing-to-act-on": "the vessel does not hold what this needs",
    "no-solver": "no wired solver covers this state",
    "rate-not-modelled": "the chemistry is right and its speed is not modelled",
    "model-boundary": "a model was asked outside the range it is fitted for",
    "no-reviewed-datum": "the registry carries no reviewed value for this",
    "phase-not-in-registry": "this lab's registry is missing a phase the databases know",
    "not-speciated": "no shipped database can speciate this substance",
    "no-transport-path": "no modelled route between where the matter is and where the question looks",
    "boundary-mismatch": "the vessel's boundary cannot do what this needs",
    "not-parameterised": "no curated row for this, and the general case is not derivable",
    "not-in-any-database": "no shipped thermodynamic database defines this at all",
    "unclassified": "recorded before the bench classified its refusals",
  };
  const causeLabel = (cause: string) => t(CAUSE_LABELS[cause] ?? "unclassified reason");

  /** One word per outcome, plus the solver's own sentence where it gave one. */
  function outcomeWord(route: ProvenanceRoute): string {
    if (route.outcome === "answered") return t("answered");
    if (route.outcome === "failed") return t("failed");
    return route.reason ? t("declined") : t("not applicable");
  }

  const SOLVER_COPY: Readonly<Record<string, readonly [string, string]>> = {
    "mixing-v0": [
      "Mixing and temperature",
      "Tracks the physical mixing of liquids, including whether they form layers and how a temperature-controlled bath affects the mixture.",
    ],
    "curated-reactions": [
      "Documented reactions",
      "Checks whether the ingredients match a specific reaction recorded in the lab and applies its known products.",
    ],
    "reaction-families": [
      "Reaction families",
      "Looks for a shared reaction pattern that can predict products for several related substances.",
    ],
    "phase-routes": [
      "Documented phase changes",
      "Applies specific phase changes known for a substance, such as a solid turning directly into gas or a crystal binding or releasing water.",
    ],
    "headspace-partition": [
      "Vapour above the liquid",
      "Calculates how supported volatile substances divide between the liquid and the gas above it.",
    ],
    "nonaqueous-curated": [
      "Reactions outside water",
      "Checks a list of supported reactions in dry mixtures and non-water solvents, including specific reactions between solids.",
    ],
    "heat-of-mixing": [
      "Heat of mixing",
      "Estimates how much heat liquids release or absorb during mixing when data for that mixture are available.",
    ],
    "cea-thermal": [
      "High-temperature equilibrium",
      "Uses thermodynamic data to estimate the equilibrium products and temperature of supported hot reactions, including some types of combustion.",
    ],
    "curated-combustion": [
      "Documented combustion",
      "Applies documented combustion reactions to supported fuels and oxidisers in the vessel.",
    ],
    "phase-coupled": [
      "Phases and dissolved chemistry",
      "Recalculates the liquid composition as solvent freezes, melts or changes phase, since the dissolved concentrations can change with it.",
    ],
    "corrosion": [
      "Corrosion",
      "Checks whether a metal can corrode in its surroundings and estimates the effects for supported metal and liquid combinations.",
    ],
    "adsorption": [
      "Binding to surfaces",
      "Estimates how much of a dissolved substance binds to a solid surface, such as activated carbon, when data are available for the pair.",
    ],
    "honesty": [
      "Model limits",
      "Reports missing data and unsupported conditions so the bench can show when a result is unavailable.",
    ],
    "phreeqc-aqueous": [
      "Chemistry in water",
      "Uses a thermodynamic database to work out pH, dissolved forms of substances and which minerals can dissolve or precipitate.",
    ],
    "phreeqc-aqueous (shipped results)": [
      "Packaged water chemistry",
      "Looks for a previously computed water-chemistry result that matches this vessel.",
    ],
    "states": [
      "Changes of state",
      "Tracks phase changes such as freezing, melting and vaporisation as the vessel gains or loses heat.",
    ],
  };

  const answered = $derived(report.routes.filter((route) => route.outcome === "answered").length);

  /**
   * lv1's whole answer, composed here rather than in the template so the
   * sentence is one translatable unit per shape — a German reader gets a
   * sentence a translator wrote, not three fragments concatenated in
   * English word order.
   */
  const headlineText = $derived.by(() => {
    const headline = report.headline;
    if (!headline) {
      return report.routes.length > 0
        ? t("no solver answered this step")
        : t("the bench recorded no routing for this step");
    }
    return headline.dataset
      ? t("answered by {solver} using {dataset}", {
          solver: headline.solver,
          dataset: headline.dataset,
        })
      : t("answered by {solver}", { solver: headline.solver });
  });

  const declinedText = $derived.by(() => {
    const headline = report.headline;
    if (!headline || headline.declined <= 0) return null;
    return t("{declined} of {asked} solvers had nothing to add", {
      declined: headline.declined,
      asked: report.routes.length,
    });
  });
</script>

<div
  class="scrim"
  role="presentation"
  onclick={onclose}
  onkeydown={(event) => {
    if (event.key !== "Escape") return;
    event.stopPropagation();
    onclose();
  }}
>
  <dialog
    open
    class="provenance-drawer"
    aria-modal="true"
    aria-labelledby="provenance-drawer-title"
    onclick={(event) => event.stopPropagation()}
  >
    <header>
      <span class="mark" aria-hidden="true">⌖</span>
      <span class="titles">
        <small>{t("provenance")}{report.vessel === undefined ? "" : ` · v${report.vessel + 1}`}</small>
        <h2 id="provenance-drawer-title">{t("where this answer came from")}</h2>
      </span>
      <button class="icon-close" aria-label={t("close")} title={t("close")} onclick={onclose}>×</button>
    </header>

    <div class="body">
      <!-- The opening line at every register shows
           who answered, on what data, and how many were asked and had
           nothing to add. -->
      <p class="headline">
        {headlineText}
        {#if declinedText}<span class="aside">{declinedText}</span>{/if}
      </p>

      <!-- A refusal is shown at every register. It is the one thing a
           reader must not have to open a detail view to find out. -->
      {#if report.gaps.length > 0}
        <section aria-labelledby="provenance-gaps">
          <h3 id="provenance-gaps">{t("what the bench did not model")}</h3>
          <ul class="gaps">
            {#each report.gaps as gap, index (`${gap.cause}-${index}`)}
              <li>
                <p>{engineText(gap.what)}</p>
                <small>{causeLabel(gap.cause)}</small>
              </li>
            {/each}
          </ul>
        </section>
      {/if}

      {#if report.validity.length > 0}
        <section aria-labelledby="provenance-validity">
          <h3 id="provenance-validity">{t("where the numbers hold")}</h3>
          <ul class="validity">
            {#each report.validity as bound, index (`${bound.instrument ?? "reading"}-${index}`)}
              <li>
                {#if bound.instrument}<code>{bound.instrument}</code>{/if}
                <p>{engineText(bound.note)}</p>
              </li>
            {/each}
          </ul>
        </section>
      {/if}
      {#if contributions.length}
        <p class="basis">{t("Basis of the result")} · {contributions.map((kind) => t(kind)).join(" + ")}</p>
      {/if}
      {#if register === "lv1" && !showFullDetails && (report.routes.length || report.sources.length)}
        <button class="expand" type="button" aria-expanded={expanded} onclick={() => expanded = !expanded}>
          {t("the solver chain")}
        </button>
      {/if}
      {#if detailed}
        <section aria-labelledby="provenance-chain">
          <h3 id="provenance-chain">
            {t("the solver chain")}
            <span class="tally">{t("{answered} of {asked} answered", { answered, asked: report.routes.length })}</span>
          </h3>
          {#if report.routes.length === 0}
            <p class="empty">{t("the bench recorded no routing for this step")}</p>
          {:else}
            <ol class="chain">
              {#each report.routes as route, index (`${route.solver}-${index}`)}
                {@const copy = SOLVER_COPY[route.solver]}
                {@const name = copy ? t(copy[0]) : route.solver}
                <li data-outcome={route.outcome}>
                  <details class="solver-detail">
                    <summary class="route-head" aria-label={`${t("About {solver}", { solver: name })} · ${outcomeWord(route)}`}>
                      <strong>{name}</strong>
                      <b>{outcomeWord(route)}</b>
                      <span class="solver-info" aria-hidden="true">ⓘ</span>
                    </summary>
                    <div class="route-detail">
                      {#if copy}<p>{t(copy[1])}</p>{:else}<p>{t("No explanation is available for this solver.")}</p>{/if}
                      <div class="route-meta">
                        <code>{route.solver}</code>
                        <span class="kind" data-confidence={route.kind}>{t(route.kind)}</span>
                        {#if route.outcome === "answered" && route.eventCount > 0}
                          <small>{t("{count} events", { count: route.eventCount })}</small>
                        {/if}
                      </div>
                      {#if route.reason && route.outcome !== "failed"}
                        <p class="reason">{engineText(route.reason)}</p>
                      {/if}
                    </div>
                  </details>
                  {#if route.reason && route.outcome === "failed"}
                    <p class="reason">{engineText(route.reason)}</p>
                  {/if}
                </li>
              {/each}
            </ol>
          {/if}
        </section>

        {#if report.sources.length > 0}
          <section aria-labelledby="provenance-data">
            <h3 id="provenance-data">{t("data and models")}</h3>
            <ul class="sources">
              {#each report.sources as source, index (`${source.engine}-${index}`)}
                <li>
                  {#if source.engine}<strong>{source.engine}</strong>{/if}
                  {#if source.dataset}<code>{source.dataset}</code>{/if}
                  {#if source.carried}
                    <!-- The aqueous routing event fires when the routing
                         CHANGES, so most steps restate nothing. Saying so is
                         the difference between "this is where this step's
                         numbers came from" and "this is where this beaker's
                         numbers come from, still". -->
                    <span class="carried">{t("stated on an earlier step, still standing")}</span>
                  {/if}
                  {#if source.model}<p class="model">{engineText(source.model)}</p>{/if}
                  {#if source.routing}<p class="routing">{engineText(source.routing)}</p>{/if}
                  {#if source.datasetSources.length > 0}
                    <details>
                      <summary>{t("the dataset's own sources")}</summary>
                      <ul class="citations">
                        {#each source.datasetSources as citation (citation)}
                          <li>{citation}</li>
                        {/each}
                      </ul>
                    </details>
                  {/if}
                </li>
              {/each}
            </ul>
          </section>
        {/if}

      {/if}
    </div>
  </dialog>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: grid;
    justify-items: end;
    align-items: stretch;
    padding: 0;
    background: var(--scrim);
  }
  /* Right-hand drawer: full height, its own scroll region, and never wider
     than the viewport it hangs in. `100dvh` rather than `100vh` so a phone's
     collapsing address bar does not leave the close button off-screen. */
  .provenance-drawer {
    position: relative;
    width: min(27rem, 100vw);
    max-width: 100vw;
    height: 100%;
    max-height: 100dvh;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    border: 0;
    border-left: 1px solid var(--edge);
    color: var(--ink);
    background: var(--surface);
    box-shadow: -24px 0 70px var(--overlay-shadow);
  }
  header {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: calc(env(safe-area-inset-top) + 0.7rem) 0.85rem 0.7rem;
    border-bottom: 1px solid var(--edge);
  }
  .mark { width: 28px; height: 28px; flex: none; display: grid; place-items: center; border-radius: 9px; color: var(--on-accent); background: var(--action); font-weight: 900; }
  .titles { min-width: 0; display: flex; flex: 1; flex-direction: column; }
  .titles small { overflow: hidden; color: var(--dim); font-size: .55rem; font-weight: 800; letter-spacing: .1em; text-overflow: ellipsis; text-transform: uppercase; white-space: nowrap; }
  h2 { margin: 0; font-size: .95rem; overflow-wrap: anywhere; }
  /* `min-height: 0` is what makes the drawer's height budget bite: without
     it the flex child grows to its content and the panel scrolls the page
     instead of itself. */
  .body { min-height: 0; padding: 0 .85rem calc(env(safe-area-inset-bottom) + 1rem); overflow-y: auto; overscroll-behavior: contain; }
  h3 { display: flex; flex-wrap: wrap; align-items: baseline; gap: .4rem; margin: 1rem 0 .35rem; color: var(--dim); font-size: .58rem; font-weight: 850; letter-spacing: .09em; text-transform: uppercase; }
  .tally { color: var(--dim); font-size: .55rem; font-weight: 700; letter-spacing: .04em; text-transform: none; }
  .headline { margin: .85rem 0 0; font-size: .84rem; line-height: 1.45; overflow-wrap: anywhere; }
  .headline .aside { display: block; margin-top: .2rem; color: var(--dim); font-size: .7rem; }
  .basis { font-size: .78rem; font-weight: 650; }
  .expand { min-height: 44px; padding: 0 .8rem; color: var(--ink); background: var(--surface);
    border: 1px solid var(--dim); border-radius: .5rem; cursor: pointer; }
  .empty { margin: .6rem 0 0; color: var(--dim); font-size: .72rem; line-height: 1.4; }
  ul, ol { margin: 0; padding: 0; list-style: none; }
  .chain li,
  .sources li,
  .validity li,
  .gaps li {
    min-height: 44px;
    display: flex;
    flex-direction: column;
    gap: .18rem;
    justify-content: center;
    padding: .45rem .55rem;
    margin-top: .3rem;
    border: 1px solid var(--edge);
    border-radius: 10px;
    background: var(--surface-raised);
    overflow-wrap: anywhere;
  }
  .chain li { min-height: 0; padding-block: 0; }
  .chain li > .reason { padding-block-end: .45rem; }
  .solver-detail .route-head { min-height: 44px; display: flex; align-items: center; gap: .4rem; list-style: none; }
  .route-head::-webkit-details-marker { display: none; }
  .route-head strong { flex: 1; min-width: 0; color: var(--ink); font-size: .76rem; }
  .solver-info { flex: none; display: grid; place-items: center; width: 23px; height: 23px; border: 1px solid var(--edge); border-radius: 6px; color: var(--ink); font-size: .82rem; }
  .solver-detail[open] .solver-info { color: var(--on-accent); background: var(--action); }
  .route-detail { display: grid; gap: .35rem; padding: 0 .1rem .55rem; }
  .route-detail p { margin: 0; font-size: .72rem; line-height: 1.4; }
  .route-meta { display: flex; flex-wrap: wrap; align-items: center; gap: .35rem; }
  code { font-family: ui-monospace, SFMono-Regular, monospace; font-size: .7rem; }
  .kind { padding: .05rem .3rem; border: 1px solid color-mix(in srgb, var(--ink) 28%, transparent); border-radius: 6px; color: var(--dim); font-size: .58rem; font-weight: 750; text-transform: uppercase; }
  .route-head b { font-size: .6rem; font-weight: 800; }
  [data-outcome="answered"] .route-head b { color: var(--success); }
  [data-outcome="declined"] .route-head b { color: var(--dim); }
  [data-outcome="failed"] .route-head b { color: var(--danger); }
  [data-outcome="answered"] { border-color: color-mix(in srgb, var(--success) 38%, var(--edge)); }
  [data-outcome="failed"] { border-color: color-mix(in srgb, var(--danger) 45%, var(--edge)); }
  .reason, .model, .routing, .validity p, .gaps p { margin: 0; font-size: .72rem; line-height: 1.4; }
  .reason, .model, .routing { color: var(--dim); }
  .gaps li { border-left: 3px solid var(--warning); }
  .gaps small, .chain small { color: var(--dim); font-size: .62rem; }
  .sources strong { font-size: .76rem; }
  .carried { align-self: start; color: var(--dim); font-size: .6rem; font-weight: 750; text-transform: uppercase; letter-spacing: .04em; }
  details summary { min-height: 30px; display: flex; align-items: center; color: var(--dim); font-size: .62rem; font-weight: 750; cursor: pointer; }
  .citations li { min-height: 0; display: block; margin: 0; padding: .1rem 0 .1rem .6rem; border: 0; border-left: 2px solid var(--edge); border-radius: 0; background: none; color: var(--dim); font-size: .66rem; line-height: 1.35; }
  /* Full-bleed on a phone. The scrim already carries no padding, so there
     is nothing to zero here — a padded scrim under a 100vw panel is what
     widens the page and trips the overflow gate. */
  @media (max-width: 30rem) {
    .provenance-drawer { width: 100vw; border-left: 0; }
  }
</style>
