/** Browser-level UX invariants: layout, accessible controls, touch size and reduced motion. */
import { serve, browser, waitFor } from "./lib/headless.mjs";
import { readFile } from "node:fs/promises";
import { join } from "node:path";

const PAYLOAD = process.argv[2];
if (!PAYLOAD) {
  console.error("usage: node tools/test-ux-quality.mjs <payload-dir>");
  process.exit(2);
}

let failures = 0;
const check = (name, ok, detail = "") => {
  console.log(`   ${ok ? "ok  " : "FAIL"}  ${name}${detail ? `  ${detail}` : ""}`);
  if (!ok) failures++;
};

const { server, origin } = await serve(PAYLOAD);
const page = await browser();

const viewport = (width, height) => page.cdp.send("Emulation.setDeviceMetricsOverride", {
  width, height, deviceScaleFactor: 1, mobile: width < 700,
}, page.sessionId);

/** The deployment enters the bench directly, so there is nothing to press:
 * waiting for the stage IS the entry. The mode is whichever laboratory was
 * last stood in, which is why callers set `kerotakis.mode.v1` first. */
const openBench = async () => {
  await waitFor(page, `document.querySelector('main .bench-pane')`, { timeout: 60000 });
  return waitFor(page, `document.querySelector('main')`, { timeout: 20000 });
};

/** GUI-102: one cupboard, reached from the dock, the MESSEN row and the shelf
 * pane. Three surfaces used to list overlapping equipment; this asserts the
 * survivor exists, groups what it holds, and names every item. */
const openCupboard = async () => {
  await page.evaluate(`(() => {
    const button = [...document.querySelectorAll('button')].find((item) =>
      /Geräteschrank|equipment cabinet/i.test(
        [item.textContent, item.getAttribute('title'), item.getAttribute('aria-label')]
          .filter(Boolean).join(' ')));
    button?.click();
  })()`);
  return waitFor(page, `document.querySelector('dialog.cupboard')`, { timeout: 20000 });
};

const cupboardAudit = () => page.evaluate(`(() => {
  const panel = document.querySelector('dialog.cupboard');
  if (!panel) return JSON.stringify({ catalogue: 0, shelves: 0, items: 0, unnamed: 1, info: 0, viewportOverflow: 0, locked: 0, tally: 0, kitNames: 0, setsChip: 1, unexplainedShelves: 1, drawn: 0, lettered: 0, blankPortraits: 1, smallInfo: 1, infoOverDrawing: 1, infoOverName: 1, drawingShare: 0, tile: '', portrait: '', looseDrawings: 1, smallDrawings: 1, letterShare: 0, unlevelRows: 1 });
  const items = [...panel.querySelectorAll('button.item')];
  const visible = items.filter((item) => item.offsetParent);
  const rect = panel.getBoundingClientRect();
  // The catalogue size is on the dialog rather than read out of the header
  // fraction, because since GUI-103 the fraction is printed only while
  // something is still locked — in Sandbox every tool is reachable and
  // "34/34" would be a fact rather than progress. The denominator itself is
  // progression-independent: it counts what a learner can EVER have, which
  // is why it can be asserted at all. The number of RENDERED items is not,
  // because a Story learner is shown what they have earned.
  //
  // Split rather than match: this whole function is a template literal, so a
  // regex written here loses its backslashes on the way to the browser — an
  // escaped slash arrives as a bare one and closes the literal early.
  const shelves = [...panel.querySelectorAll('section.shelf')];
  return JSON.stringify({
    catalogue: Number(panel.getAttribute('data-catalogue') || 0),
    shelves: shelves.length,
    unexplainedShelves: shelves.filter((shelf) => !(shelf.querySelector('h3')?.getAttribute('title') || '').trim()).length,
    items: items.length,
    unnamed: items.filter((item) => !(item.textContent.trim() || item.getAttribute('aria-label'))).length,
    info: panel.querySelectorAll('button.info-toggle').length,
    // GUI-109. A portrait is an inline SVG or the instrument's own
    // notation; what it must never be is NOTHING, which is what a name
    // with no path in ToolIcon renders as. Counted here because an empty
    // box on a shelf looks like a design choice from the outside.
    drawn: items.filter((item) => item.querySelector('.item-render svg')).length,
    lettered: items.filter((item) => item.querySelector('.item-render .glyph')).length,
    blankPortraits: items.filter((item) => {
      const render = item.querySelector('.item-render');
      return !render || (!render.querySelector('svg') && !render.textContent.trim());
    }).length,
    // GUI-110. The (i) shrank to a 19 px mark in the tile's corner; its
    // BUTTON did not shrink, and must still clear the 44 px touch floor.
    smallInfo: [...panel.querySelectorAll('button.info-toggle')]
      .filter((item) => item.offsetParent)
      .filter((item) => {
        const box = item.getBoundingClientRect();
        return box.width < 44 || box.height < 44;
      }).length,
    // And the 44 px square it kept must not sit over the drawing, or the
    // hit area was bought with the tile's own.
    infoOverDrawing: [...panel.querySelectorAll('.slot')].filter((slot) => {
      const info = slot.querySelector('button.info-toggle');
      const render = slot.querySelector('.item-render');
      if (!info || !render || !info.offsetParent) return false;
      const a = info.getBoundingClientRect();
      const b = render.getBoundingClientRect();
      return a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1;
    }).length,
    // And it must not sit over the NAME either. GUI-115 moved the name up
    // into the plate the (i) shares, so the plate's right padding is the
    // only thing keeping the two apart; without this the name would creep
    // under the mark the first time the font changed.
    infoOverName: [...panel.querySelectorAll('.slot')].filter((slot) => {
      const info = slot.querySelector('button.info-toggle');
      const name = slot.querySelector('.item-name');
      if (!info || !name || !info.offsetParent) return false;
      const a = info.getBoundingClientRect();
      const b = name.getBoundingClientRect();
      return a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1;
    }).length,
    /* GUI-115 — THE assertion this item exists for.
     *
     * The drawing was right and too small to be what you saw: a 34 x 34
     * portrait on a 118 x 84 tile is 11.7% of it, and the other 88% was
     * the name and the padding round it. Nothing in the suite could tell
     * that from a cupboard of pictures, because every other fact about
     * the tile — it is drawn, it is named, it explains itself — was
     * already true. Share of the tile is the fact that was not.
     *
     * Measured off '.item-render', which is square and which the drawing
     * fills exactly ('looseDrawings' below is what holds that), so this
     * is the picture's own area and not a padded box around it.
     */
    drawingShare: (() => {
      const shares = visible.map((item) => {
        const tile = item.getBoundingClientRect();
        const port = item.querySelector('.item-render');
        if (!port || tile.width < 1 || tile.height < 1) return 0;
        const box = port.getBoundingClientRect();
        return (box.width * box.height) / (tile.width * tile.height) * 100;
      });
      return shares.length === 0 ? 0 : Math.round(Math.min(...shares) * 10) / 10;
    })(),
    tile: (() => {
      const box = visible[0]?.getBoundingClientRect();
      return box ? Math.round(box.width) + 'x' + Math.round(box.height) : '';
    })(),
    portrait: (() => {
      const box = visible[0]?.querySelector('.item-render')?.getBoundingClientRect();
      return box ? Math.round(box.width) + 'x' + Math.round(box.height) : '';
    })(),
    // A big box with a small picture centred in it would pass the share
    // above and be exactly the defect again. 'ToolIcon' is an 18x18
    // viewBox in a square box, so the painted extent IS the box — unless
    // someone gives the svg a width again, which this catches.
    looseDrawings: visible.filter((item) => {
      const svg = item.querySelector('.item-render svg');
      const port = item.querySelector('.item-render');
      if (!svg || !port) return false;
      const a = svg.getBoundingClientRect();
      const b = port.getBoundingClientRect();
      return b.width < 1 || (a.width * a.height) / (b.width * b.height) < 0.96;
    }).length,
    // Absolute size, not only share: a tile that shrank would keep its
    // share while the drawing became unreadable.
    smallDrawings: visible.filter((item) => {
      const box = item.querySelector('.item-render')?.getBoundingClientRect();
      return !box || Math.min(box.width, box.height) < 72;
    }).length,
    // pH and Bq stay letters, deliberately (GUI-109), so they cannot be
    // held to the drawings' rule — but they must grow with the
    // compartment, or two tiles in thirty-four read as a mistake.
    letterShare: (() => {
      const shares = [...panel.querySelectorAll('.item-render .glyph')].map((glyph) => {
        const port = glyph.parentElement.getBoundingClientRect();
        return port.height < 1 ? 0 : glyph.getBoundingClientRect().height / port.height * 100;
      });
      return shares.length === 0 ? 0 : Math.round(Math.min(...shares));
    })(),
    // Things standing where you would reach for them: within one row of a
    // shelf every device's feet are on the same line, however many lines
    // its name ran to.
    unlevelRows: (() => {
      const rows = new Map();
      for (const item of visible) {
        const top = Math.round(item.getBoundingClientRect().top);
        const foot = item.querySelector('.item-render')?.getBoundingClientRect().bottom;
        if (foot === undefined) continue;
        const key = item.closest('.shelf-items') ? [...panel.querySelectorAll('.shelf-items')].indexOf(item.closest('.shelf-items')) + ':' + top : 'x:' + top;
        if (!rows.has(key)) rows.set(key, []);
        rows.get(key).push(foot);
      }
      return [...rows.values()].filter((feet) => Math.max(...feet) - Math.min(...feet) > 2).length;
    })(),
    locked: items.filter((item) => item.classList.contains('locked')).length,
    tally: panel.querySelector('header b') ? 1 : 0,
    // GUI-111: the candle has one slot and one name — the laboratory one.
    // The kit vocabulary is still reachable, but from the search box and
    // the (i) panel, never as a second label on the wall.
    kitNames: items.filter((item) => /candle and wick|Kerze und Docht/.test(item.textContent)).length,
    setsChip: panel.querySelectorAll('button.sets-chip').length,
    viewportOverflow: Math.max(0, rect.right - document.documentElement.clientWidth, -rect.left),
  });
})()`);

/**
 * GUI-111: the kit vocabulary, from the search box.
 *
 * The *Experimentierkästen* chip is gone — it was a whole-cupboard switch
 * that renamed five slots — and the owner's condition for removing it was
 * that no feature went with it. The kit names are in the filter's haystack,
 * so typing one still finds the tool it named. Typed into the real input,
 * because the haystack is assembled in the component and a unit test over
 * the matcher would not notice the component feeding it the wrong strings.
 */
const filterCupboard = async (term) => {
  await page.evaluate(`(() => {
    const input = document.querySelector('dialog.cupboard .equipment-search input');
    if (!input) return;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, ${JSON.stringify(term)});
    input.dispatchEvent(new Event("input", { bubbles: true }));
  })()`);
  await settle();
  return JSON.parse(await page.evaluate(`JSON.stringify(
    [...document.querySelectorAll('dialog.cupboard button.item')]
      .map((item) => (item.querySelector('.item-name')?.textContent || '').trim())
  )`));
};

/** GUI-103: the MESSEN strip is four recents plus the cupboard door, and it
 * never repeats the three readings the vessel dock carries. */
const openStrip = async () => {
  await page.evaluate(`(() => {
    const button = [...document.querySelectorAll('button')].find((item) =>
      /Messgeräte|measurement tools/i.test(
        [item.textContent, item.getAttribute('title'), item.getAttribute('aria-label')]
          .filter(Boolean).join(' ')));
    button?.click();
  })()`);
  return waitFor(page, `document.querySelector('.instrument-tray button')`, { timeout: 20000 });
};

const stripAudit = () => page.evaluate(`(() => {
  const tray = document.querySelector('.instrument-tray');
  if (!tray) return JSON.stringify({ instruments: 0, doors: 0, repeated: 1 });
  const buttons = [...tray.querySelectorAll('button')];
  const tokens = buttons.map((item) => item.getAttribute('data-token')).filter(Boolean);
  return JSON.stringify({
    instruments: tokens.length,
    doors: buttons.filter((item) => item.classList.contains('cupboard-door')).length,
    repeated: tokens.filter((token) => ['eyes', 'thermometer', 'ph'].includes(token)).length,
  });
})()`);

/** Two frames and a tick: enough for a reflow and the shell's own
 * re-render to land before anything is measured. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 300));

/** GUI-475, owner: "'Alle Geräte' overlays on top of the Messen pieces".
 * The door was `position: sticky; right: 0` in a scrolling flex row, which
 * pins it to the scrollport and lets the instrument pills travel beneath
 * it. Boxes rather than styles: whatever the CSS says, two buttons in one
 * row must not share pixels. */
const trayAudit = () => page.evaluate(`(() => {
  const tray = document.querySelector('.instrument-tray');
  if (!tray) return JSON.stringify({ present: false, buttons: 0, overlaps: [], small: [] });
  const named = (button) => (button.getAttribute('aria-label') || button.getAttribute('title') || button.textContent || '').trim();
  const boxes = [...tray.querySelectorAll('button')]
    .filter((button) => button.offsetParent)
    .map((button) => ({ name: named(button), box: button.getBoundingClientRect() }));
  const overlaps = [];
  for (let i = 0; i < boxes.length; i++) {
    for (let j = i + 1; j < boxes.length; j++) {
      const a = boxes[i].box;
      const b = boxes[j].box;
      const shared = Math.min(a.right, b.right) - Math.max(a.left, b.left);
      const stacked = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
      if (shared > 1 && stacked > 1) overlaps.push(boxes[i].name + ' over ' + boxes[j].name);
    }
  }
  return JSON.stringify({
    present: true,
    buttons: boxes.length,
    overlaps,
    small: boxes.filter((item) => item.box.width < 43.5 || item.box.height < 43.5).map((item) => item.name),
  });
})()`);

/** GUI-053 again, owner: "there is not enough screen space for the Missions
 * below the map". The concept map is two surfaces — the graph and the
 * activities affiliated with the selected concept — and the second one is
 * what a reader opened the panel for. It is reached from the utilities
 * drawer; "Karte" is it, "Weltkarte" is the world map, so the label is
 * matched whole rather than by substring. */
const openConceptMap = async () => {
  const wanted = ["map", "karte"];
  const present = () => page.evaluate(`Boolean([...document.querySelectorAll('button.tool')].find((item) =>
    ${JSON.stringify(wanted)}.includes((item.textContent || "").trim().toLocaleLowerCase())))`);
  if (!(await present())) {
    await page.evaluate(`document.querySelector('button.utility-toggle')?.click()`);
    await waitFor(page, `document.querySelector('.utility-drawer')`, { timeout: 5000 });
  }
  // The codex export is fetched independently of the bench, and the button
  // is deliberately absent until it lands. Clicking before then races the
  // filesystem rather than testing a layout.
  await waitFor(page, `[...document.querySelectorAll('button.tool')].some((item) =>
    ${JSON.stringify(wanted)}.includes((item.textContent || "").trim().toLocaleLowerCase()))`,
    { timeout: 30000 });
  await page.evaluate(`(() => {
    const button = [...document.querySelectorAll('button.tool')].find((item) =>
      ${JSON.stringify(wanted)}.includes((item.textContent || "").trim().toLocaleLowerCase()));
    button?.click();
  })()`);
  return waitFor(page, `document.querySelector('dialog.map')`, { timeout: 20000 });
};

/** Choose the concept with the most entries behind it — the one whose
 * activity list is long enough for "below the fold" to mean anything. */
const pickBusiestConcept = async () => {
  const chosen = await page.evaluate(`(() => {
    const panel = document.querySelector('dialog.map');
    const nodes = [...(panel?.querySelectorAll('button.node') ?? [])];
    if (nodes.length === 0) return "";
    const count = (button) => Number((button.querySelector('small')?.textContent || "0").trim());
    const best = nodes.reduce((a, b) => (count(b) > count(a) ? b : a));
    best.click();
    return (best.textContent || "").trim();
  })()`);
  await waitFor(page, `document.querySelectorAll('dialog.map .teach li').length >= 3`, { timeout: 10000 });
  return chosen;
};

/** The activities, measured after being scrolled to: a list whose tail can
 * be reached is the whole claim, and a panel that simply grew past the
 * screen would fail it at the last row rather than the first. */
const conceptMapAudit = () => page.evaluate(`(() => {
  const panel = document.querySelector('dialog.map');
  if (!panel) return JSON.stringify({ present: false });
  const doc = document.documentElement;
  const outside = (box) => box
    ? Math.max(0, box.right - doc.clientWidth, -box.left, box.bottom - doc.clientHeight, -box.top)
    : 0;
  const teach = panel.querySelector('.teach');
  const items = [...(teach?.querySelectorAll('li') ?? [])];
  items[items.length - 1]?.scrollIntoView({ block: 'end', inline: 'nearest' });
  const tail = items[items.length - 1]?.getBoundingClientRect();
  const head = panel.querySelector('header');
  return JSON.stringify({
    present: true,
    compact: panel.classList.contains('compact'),
    items: items.length,
    lockedBadges: panel.querySelectorAll('.ready.locked').length,
    teachWidth: teach ? Math.round(teach.getBoundingClientRect().width) : 0,
    panelOutside: Math.round(outside(panel.getBoundingClientRect())),
    headerOutside: Math.round(outside(head?.getBoundingClientRect())),
    close: Boolean(panel.querySelector('header button.icon-close')),
    tailOutside: Math.round(outside(tail)),
  });
})()`);

/** GUI-472: the workstation strip is an overlay ON the stage, so it has to
 * stay inside the viewport at every width it is offered at. The panel it
 * replaced was a three-column grid whose middle column held the assembly;
 * the assembly now annotates the vessel and the strip is one row, but a
 * strip that hangs off a 390 px screen is the same bug wearing less. */
const openApparatus = async (action) => {
  // The dock button is disabled while the session is busy, and a click on a
  // disabled button is a silent no-op — so wait for it to be clickable
  // rather than clicking once and asking why nothing opened.
  const ready = await waitFor(page,
    `(() => { const b = document.querySelector('.actions button[data-action="${action}"]'); return Boolean(b) && !b.disabled; })()`,
    { timeout: 30000 });
  if (!ready) return false;
  await page.evaluate(`document.querySelector('.actions button[data-action="${action}"]')?.click()`);
  return waitFor(page, `document.querySelector('section.apparatus')`, { timeout: 20000 });
};

/** GUI-114: the bench has a top, and everything on it stands on that top.
 *
 * The owner: "it is counterintuitive that we can have devices floating not
 * on a desk". The markup already carried a `.work-surface` and a
 * `.vessel-position`, but neither drew a surface — `.work-surface` is a
 * bare positioning box and `.bench` painted its counter as a 2.6 rem lip
 * along the bottom of the scroll area, so every vessel stood in the
 * transparent band between the wall and that lip.
 *
 * This is geometry, so it belongs here and not in a component test: every
 * test in `web/app` renders through `svelte/server`, which produces markup
 * and measures nothing. Elements are matched on their own class, never on
 * visible text.
 */

/** The bench pane is a shell that exists before the engine has produced a
 * scene: `.work-surface` is inside `{#if scene}`, so `openBench` returning
 * means the PANE is up, not that there is any glassware on it. Measuring
 * at that moment reports "no surface, 0 vessels" and blames the layout for
 * a wasm round trip that has not finished. Wait for a vessel actually
 * standing somewhere before measuring where it stands. */
const benchStandsReady = () => waitFor(page,
  `Boolean(document.querySelector('.work-surface .vessel-position .bench-footing'))`,
  { timeout: 60000 });

/** Put the bench in a known state before measuring it: at least one piece
 * of glassware, standing. The audits in this file share one page, and what
 * an earlier one left behind is not a precondition anything here may rely
 * on — the same lesson #674 learned about the shelf's chips. If the scene
 * has no vessel, add one through the bench's own `+`. */
const ensureGlassware = async () => {
  await waitFor(page, `Boolean(document.querySelector('.work-surface'))`, { timeout: 60000 });
  const already = await page.evaluate(
    `Boolean(document.querySelector('.work-surface .vessel-position'))`);
  if (already !== true && already !== "true") {
    await page.evaluate(`document.querySelector('.bench .add-vessel button.plus')?.click()`);
    await settle();
    await page.evaluate(`document.querySelector('.bench .add-vessel button.kind')?.click()`);
  }
  return benchStandsReady();
};

const benchSurfaceAudit = () => page.evaluate(`(() => {
  const pane = document.querySelector('main .bench-pane');
  // Say WHICH precondition failed. A bare surface:false is a mystery; "the
  // pane is not on screen" and "the scene has not arrived" are diagnoses.
  const paneBox = pane?.getBoundingClientRect() ?? null;
  const paneShown = Boolean(paneBox) && paneBox.width > 0 && paneBox.height > 0;
  const surface = document.querySelector('.work-surface');
  const deck = document.querySelector('.work-surface .bench-deck');
  if (!surface || !deck) return JSON.stringify({
    paneShown,
    scene: Boolean(surface),
    surface: Boolean(surface),
    deck: false,
    stood: [],
    machines: [],
    floating: [],
  });
  const surfaceBox = surface.getBoundingClientRect();
  const deckBox = deck.getBoundingClientRect();
  const stood = [...document.querySelectorAll('.work-surface .vessel-position')].map((slot) => {
    // The drawing, not the figure: the caption sits below the glass, so a
    // figure's own box bottom is not where the glassware ends.
    const drawing = slot.querySelector('.vessel .glassbtn svg');
    const footing = slot.querySelector('.bench-footing');
    if (!drawing || !footing) return { name: slot.getAttribute('aria-label') || '?', footing: Boolean(footing) };
    const art = drawing.getBoundingClientRect();
    const foot = footing.getBoundingClientRect();
    const centre = foot.top + foot.height / 2;
    return {
      name: slot.getAttribute('aria-label') || '?',
      footing: true,
      // On the bench top: the contact patch is inside the drawn counter.
      onDeck: foot.top >= deckBox.top - 2 && foot.bottom <= deckBox.bottom + 2,
      // At the FOOT of the drawing, not hovering in the middle of it.
      atBase: centre >= art.top + art.height * 0.78,
      // And under it: a contact patch off to one side is not a contact.
      under: foot.left < art.right && foot.right > art.left,
      above: Math.round(deckBox.top - foot.top),
    };
  });
  const machines = [...document.querySelectorAll('.work-surface .apparatus-position')].map((slot) => {
    const footing = slot.querySelector('.bench-footing');
    if (!footing) return { name: slot.getAttribute('aria-label') || '?', footing: false };
    const foot = footing.getBoundingClientRect();
    return {
      name: (slot.getAttribute('aria-label') || '?').slice(0, 40),
      footing: true,
      onDeck: foot.top >= deckBox.top - 2 && foot.bottom <= deckBox.bottom + 2,
    };
  });
  return JSON.stringify({
    paneShown,
    scene: true,
    surface: true,
    deck: true,
    // The counter reaches the front of the bench and the full width the
    // vessels are placed across — at 320 px that width is the surface's
    // own scroll width, not the viewport's.
    full: Math.round(deckBox.width) >= Math.round(surfaceBox.width) - 1
      && deckBox.bottom >= surfaceBox.bottom - 1,
    // There is still a wall above it: a deck flush with the top of the
    // surface would be a repaint, not a bench.
    wall: Math.round(deckBox.top - surfaceBox.top),
    surfaceHeight: Math.round(surfaceBox.height),
    stood,
    machines,
    floating: stood.filter((item) => !item.footing || !item.onDeck || !item.atBase || !item.under)
      .concat(machines.filter((item) => !item.footing || !item.onDeck))
      .map((item) => item.name),
  });
})()`);

/** GUI-122. The bench pane is a scroller now, and the whole of the ruling
 * is about what a reader LOSES by scrolling it, so this reads the pane at
 * both extremes of its own scroll in one pass: what is on screen with it
 * untouched, and what is on screen with it run to the bottom.
 *
 * `regime` is passed in and printed rather than sniffed. `#ux-text-zoom`
 * is injected on one line of this file and removed hundreds of lines
 * below it, and #697 put a whole table of measurements inside that
 * bracket without saying which side of it they came from. The root font
 * size comes back with every reading so the log states the regime even if
 * a caller mislabels it.
 *
 * Every element is found by selector, never by its text: the dock's
 * buttons are translated and #674 is the standing lesson about matching a
 * control on a substring of whatever it renders today. */
const benchScrollAudit = (regime) => page.evaluate(`(() => {
  const pane = document.querySelector('main .bench-pane');
  const label = ${JSON.stringify(regime)};
  if (!pane) return JSON.stringify({ regime: label, present: false });
  const stage = pane.querySelector('.bench');
  const dock = pane.querySelector('section.dock');
  const equation = pane.querySelector('p.equation');
  const vessel = pane.querySelector('.work-surface .vessel-position');
  const restore = pane.scrollTop;
  const read = () => {
    const box = pane.getBoundingClientRect();
    const slice = (el) => {
      if (!el) return null;
      const r = el.getBoundingClientRect();
      return {
        height: Math.round(r.height),
        visible: Math.round(Math.max(0,
          Math.min(r.bottom, box.bottom) - Math.max(r.top, box.top))),
      };
    };
    return { stage: slice(stage), dock: slice(dock), equation: slice(equation), vessel: slice(vessel) };
  };
  pane.scrollTop = 0;
  const atTop = read();
  pane.scrollTop = pane.scrollHeight;
  const ranTo = Math.round(pane.scrollTop);
  const atBottom = read();
  // The stage has a scroller of its own, and has had since GUI-114: the
  // work surface carries a 42 rem minimum and at 200% text zoom it is
  // taller than the 384 px floor the stage stands on. So "is the vessel
  // reachable" is a question about TWO scrollers, and it is asked by
  // driving the inner one with the outer one at the top -- which is the
  // reader's own gesture, and the only honest way to answer it.
  pane.scrollTop = 0;
  let reached = null;
  if (stage && vessel) {
    const kept = stage.scrollTop;
    stage.scrollTop = kept
      + (vessel.getBoundingClientRect().top - stage.getBoundingClientRect().top) - 8;
    reached = read().vessel;
    stage.scrollTop = kept;
  }
  pane.scrollTop = restore;
  const style = getComputedStyle(pane);
  return JSON.stringify({
    regime: label,
    present: true,
    root: getComputedStyle(document.documentElement).fontSize,
    viewportHeight: window.innerHeight,
    overflowY: style.overflowY,
    clientHeight: pane.clientHeight,
    scrollHeight: pane.scrollHeight,
    overflow: pane.scrollHeight - pane.clientHeight,
    ranTo,
    hasStage: Boolean(stage),
    hasDock: Boolean(dock),
    hasVessel: Boolean(vessel),
    atTop,
    atBottom,
    reached,
  });
})()`);

/** GUI-473: the pour chooser stands with the vessel it pours out of. It was
 * a banner between the top bar and the stage, which is the one place it
 * could not be: it named two vessels drawn below it and pushed them down by
 * its own height to do it. */
const pourAudit = () => page.evaluate(`(() => {
  const overlay = document.querySelector('.pour-overlay');
  if (!overlay) return JSON.stringify({ present: false });
  const rect = overlay.getBoundingClientRect();
  const surface = document.querySelector('.work-surface')?.getBoundingClientRect() ?? null;
  return JSON.stringify({
    present: true,
    banner: Boolean(document.querySelector('.transfer-banner:not(.mix-banner)')),
    onStage: Boolean(surface)
      && rect.top >= surface.top - 1 && rect.bottom <= surface.bottom + 1
      && rect.left >= surface.left - 1 && rect.right <= surface.right + 1,
    fractions: overlay.querySelectorAll('.fractions button').length,
    highlighted: document.querySelectorAll('.vessel.transfer-target').length,
    viewportOverflow: Math.max(0, rect.right - document.documentElement.clientWidth, -rect.left),
  });
})()`);

const apparatusAudit = () => page.evaluate(`(() => {
  const panel = document.querySelector('section.apparatus');
  if (!panel) return JSON.stringify({ present: false });
  const rect = panel.getBoundingClientRect();
  return JSON.stringify({
    present: true,
    strip: Boolean(panel.querySelector('.strip')),
    info: Boolean(panel.querySelector('button.info-toggle')),
    close: Boolean(panel.querySelector('button.icon-close')),
    run: Boolean(panel.querySelector('button.run')),
    viewportOverflow: Math.max(0, rect.right - document.documentElement.clientWidth, -rect.left),
    below: Math.max(0, rect.bottom - document.documentElement.clientHeight),
    height: rect.height,
  });
})()`);

/** GUI, owner: "Feststoff", "Flüssigkeit" and "Gas" drawn over the reagent
 * rows, unreadable or cut off. The shelf's two chip groups share one
 * horizontal scroller, and a horizontal scroller is a scroll container in
 * BOTH axes — so its automatic minimum height is zero, and as a flex item
 * of the shelf column it was shrunk in proportion with a list thousands of
 * pixels tall. Measured at 390 px it stood 5 px tall around 23 px chips.
 *
 * Boxes rather than styles, and the same shape as `trayAudit` above: a
 * chip that is clipped by its own rail, or that shares pixels with a
 * bottle, is the bug whatever the CSS says. */
const shelfFilterAudit = () => page.evaluate(`(() => {
  const rail = document.querySelector('nav.shelf-pane .filter-rail');
  if (!rail) return JSON.stringify({ present: false });
  const chips = [...rail.querySelectorAll('button')].filter((chip) => chip.offsetParent);
  const railBox = rail.getBoundingClientRect();
  const rows = [...document.querySelectorAll('nav.shelf-pane ul li')]
    .filter((row) => row.offsetParent).slice(0, 12);
  const overlaps = [];
  for (const chip of chips) {
    const box = chip.getBoundingClientRect();
    for (const row of rows) {
      const other = row.getBoundingClientRect();
      const shared = Math.min(box.right, other.right) - Math.max(box.left, other.left);
      const stacked = Math.min(box.bottom, other.bottom) - Math.max(box.top, other.top);
      if (shared > 1 && stacked > 1) {
        overlaps.push(chip.textContent.trim() + ' over ' + (row.textContent || '').trim().slice(0, 24));
      }
    }
  }
  return JSON.stringify({
    present: true,
    chips: chips.length,
    // One row: the rail scrolls sideways rather than growing downwards.
    rows: new Set(chips.map((chip) => Math.round(chip.getBoundingClientRect().top))).size,
    small: chips.filter((chip) => chip.getBoundingClientRect().height < 43.5).map((chip) => chip.textContent.trim()),
    // Cut off: the rail is shorter than what it holds, in either axis.
    clipped: chips.filter((chip) => {
      const box = chip.getBoundingClientRect();
      return box.top < railBox.top - 1 || box.bottom > railBox.bottom + 1;
    }).map((chip) => chip.textContent.trim()),
    railHeight: Math.round(railBox.height),
    overlaps: overlaps.slice(0, 6),
  });
})()`);

/** WORLD-003, owner: a Story gate firing in Sandbox, with a sentence
 * offering the permanent stock "after 0 completed missions". Sandbox gates
 * nothing — no bottle wears a lock there, and the sentence under an opened
 * row never counts a milestone of zero.
 *
 * The row has to be OPENED and then left alone for a frame: the note only
 * exists for an open row, and the shell re-renders on a later tick than
 * the click. Reading it in the same breath reads the DOM before the
 * component has answered, which passes whatever the component says. */
const openFirstShelfRow = () => page.evaluate(`(() => {
  const row = [...document.querySelectorAll('nav.shelf-pane ul li')].find((item) => item.offsetParent);
  row?.querySelector('button.species')?.click();
  return Boolean(row);
})()`);

const shelfGateAudit = () => page.evaluate(`(() => {
  const pane = document.querySelector('nav.shelf-pane');
  if (!pane) return JSON.stringify({ present: false });
  return JSON.stringify({
    present: true,
    rows: [...pane.querySelectorAll('ul li')].filter((row) => row.offsetParent).length,
    locked: pane.querySelectorAll('button.species.locked').length,
    // The progression note only. An empty bottle wears the same class with
    // depleted-note beside it, and that one is a fact about the ledger
    // rather than a gate: it is allowed to be there in any mode.
    notes: [...pane.querySelectorAll('.stock-lock:not(.depleted-note)')].map((note) => note.textContent.trim()),
    // Proof the row actually expanded: every arm of that branch renders
    // one of these, so zero means the click did nothing and the audit
    // would have passed on an empty shelf.
    opened: pane.querySelectorAll('form.amounts, .stock-lock').length,
  });
})()`);

const layoutAudit = () => page.evaluate(`(() => {
  const visible = (element) => {
    const style = getComputedStyle(element);
    const rect = element.getBoundingClientRect();
    return style.display !== "none" && style.visibility !== "hidden" && rect.width > 0 && rect.height > 0;
  };
  const rect = (selector) => {
    const element = document.querySelector(selector);
    return element && visible(element) ? element.getBoundingClientRect().toJSON() : null;
  };
  const unnamed = [...document.querySelectorAll('button')].filter((button) =>
    visible(button) && !(button.getAttribute('aria-label') || button.getAttribute('title') || button.textContent.trim()));
  const duplicateIds = [...document.querySelectorAll('[id]')]
    .map((element) => element.id).filter((id, index, ids) => ids.indexOf(id) !== index);
  return JSON.stringify({
    bodyOverflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
    cabinet: rect('nav.shelf-pane'), bench: rect('.bench-pane'), journal: rect('main > aside'),
    unnamed: unnamed.length, duplicateIds: [...new Set(duplicateIds)],
  });
})()`);

const mobileTabs = () => page.evaluate(`JSON.stringify(
  [...document.querySelectorAll('.tabs button')].filter((button) => button.offsetParent)
    .map((button) => ({
      name: button.textContent.trim(),
      width: button.getBoundingClientRect().width,
      height: button.getBoundingClientRect().height,
    }))
)`);

const chooseMobilePane = async (index) => {
  await page.evaluate(`(() => {
    const buttons = [...document.querySelectorAll('.tabs button')].filter((button) => button.offsetParent);
    buttons[${index}]?.click();
  })()`);
  await new Promise((resolve) => setTimeout(resolve, 50));
  return JSON.parse(await layoutAudit());
};

/** GUI-052: the provenance drawer, reached from the overflow menu. It has to
 * open with no result on the bench too — a reader asking "who computed
 * this?" before pressing anything gets an honest "nothing routed yet"
 * rather than a control that does not respond. */
const openProvenance = async () => {
  const hasButton = await page.evaluate(`Boolean([...document.querySelectorAll('button.tool')].find((item) =>
    /provenance|herkunft/i.test(item.textContent || "")))`);
  if (!hasButton) {
    await page.evaluate(`document.querySelector('button.utility-toggle')?.click()`);
    await waitFor(page, `document.querySelector('.utility-drawer')`, { timeout: 5000 });
  }
  await page.evaluate(`(() => {
    const button = [...document.querySelectorAll('button.tool')].find((item) =>
      /provenance|herkunft/i.test(item.textContent || ""));
    button?.click();
  })()`);
  return waitFor(page, `document.querySelector('dialog.provenance-drawer')`, { timeout: 5000 });
};

const provenanceAudit = () => page.evaluate(`(() => {
  const panel = document.querySelector('dialog.provenance-drawer');
  if (!panel) return JSON.stringify({ present: false });
  const rect = panel.getBoundingClientRect();
  return JSON.stringify({
    present: true,
    viewportOverflow: Math.max(0, rect.right - document.documentElement.clientWidth, -rect.left),
    below: Math.max(0, rect.bottom - document.documentElement.clientHeight),
    width: rect.width,
    // The one close affordance the whole bench shares.
    close: Boolean(panel.querySelector('button.icon-close')),
    // A drawer with no heading is a box; the heading is what says which
    // question it answers.
    titled: Boolean(panel.querySelector('h2')?.textContent.trim()),
    // It must always say something, even with nothing routed yet.
    said: (panel.querySelector('.headline')?.textContent || '').trim().length,
  });
})()`);

const openPeriodicTable = async () => {
  const hasButton = await page.evaluate(`Boolean([...document.querySelectorAll('button.tool')].find((item) =>
    /elements|elemente/i.test(item.textContent || "")))`);
  if (!hasButton) {
    await page.evaluate(`document.querySelector('button.utility-toggle')?.click()`);
    await waitFor(page, `document.querySelector('.utility-drawer')`, { timeout: 5000 });
  }
  await page.evaluate(`(() => {
    const button = [...document.querySelectorAll('button.tool')].find((item) =>
      /elements|elemente/i.test(item.textContent || ""));
    button?.click();
  })()`);
  return waitFor(page, `document.querySelector('dialog.table-panel')`, { timeout: 5000 });
};

const clickButtonContaining = async (text) => page.evaluate(`(() => {
  const needle = ${JSON.stringify(text)}.toLocaleLowerCase();
  const button = [...document.querySelectorAll('button')].find((item) =>
    item.offsetParent && (item.textContent || "").toLocaleLowerCase().includes(needle));
  button?.click();
  return Boolean(button);
})()`);

/** One real-browser journey over persisted learning state. The scoped legacy
 * keys are a supported bootstrap input; using them before app boot exercises
 * migration and keeps test-only switches out of the product. */
const learningProgressJourney = async () => {
  await page.goto(`${origin}/privacy.html`);
  await page.evaluate(`(() => {
    localStorage.clear();
    localStorage.setItem("kerotakis.mode.v1", "story");
    localStorage.setItem("kero.mode.story.kero.missions.done.v1", JSON.stringify(["kitchen-hot-and-cold-packs"]));
    localStorage.setItem("kero.mode.story.kero.codex.done.v1", JSON.stringify(["hot-pack", "cold-pack"]));
  })()`);
  await page.goto(`${origin}/app/`);
  // The world map is a destination now, not a doorway: the brand mark is
  // the route a reader takes to it, so the journey takes the same one.
  await waitFor(page, `document.querySelector('button.brand')`, { timeout: 60000 });
  await page.evaluate(`document.querySelector('button.brand')?.click()`);
  await waitFor(page, `document.querySelector('.story-destination .destination-meta')?.textContent.includes('missions') && !document.querySelector('.story-destination .destination-meta')?.textContent.includes('arriving')`, { timeout: 60000 });

  check("the Mission Board opens with seeded progress", await clickButtonContaining("Mission Board")
    && await waitFor(page, `document.querySelector('dialog.story-map')`, { timeout: 5000 }));
  const story = JSON.parse(await page.evaluate(`(() => {
    const dialog = document.querySelector('dialog.story-map');
    const next = dialog?.querySelector('button.next-investigation strong')?.textContent?.trim() || "";
    const selected = dialog?.querySelector('button.district[aria-pressed="true"]');
    return JSON.stringify({ next, selected: selected?.textContent?.trim() || "" });
  })()`));
  check("Story exposes its Next investigation and selected district", Boolean(story.next && story.selected), `${story.selected}: ${story.next}`);
  check("the Experiment Library opens from the Mission Board", await page.evaluate(`(() => {
    const button = [...document.querySelectorAll('dialog.story-map footer button')]
      .find((item) => /experiment library/i.test(item.textContent || ""));
    button?.click(); return Boolean(button);
  })()`)
    && await waitFor(page, `document.querySelector('dialog.panel .progress-filters')`, { timeout: 5000 }));
  await waitFor(page, `document.querySelectorAll('dialog.panel article .completion').length > 0`, { timeout: 5000 });
  const experimentInitial = JSON.parse(await page.evaluate(`(() => {
    const group = document.querySelector('dialog.panel .progress-filters');
    return JSON.stringify({ name: group?.getAttribute('aria-label'), selected: group?.querySelectorAll('button[aria-pressed="true"]').length });
  })()`));
  check("Experiment completion filters expose one accessible selected state", Boolean(experimentInitial.name) && experimentInitial.selected === 1);
  await page.evaluate(`document.querySelector('dialog.panel .progress-filters button:last-child')?.click()`);
  // Wait for the list to have actually narrowed, not merely to be long
  // enough: with one surface the unfiltered list is every entry, so a
  // count alone is satisfied before the filter has been applied at all.
  await waitFor(page, `(() => {
    const rows = [...document.querySelectorAll('dialog.panel article .completion')];
    return rows.length >= 2 && rows.every((row) => /completed/i.test(row.textContent || ""));
  })()`, { timeout: 5000 });
  const experiments = JSON.parse(await page.evaluate(`(() => {
    const group = document.querySelector('dialog.panel .progress-filters');
    const rows = [...document.querySelectorAll('dialog.panel article .completion')].filter((item) => item.offsetParent);
    return JSON.stringify({ pressed: group?.querySelector('button[aria-pressed="true"]')?.textContent?.trim(), rows: rows.length, allComplete: rows.every((row) => /completed/i.test(row.textContent || "")) });
  })()`));
  check("Experiment completed filter shows only completed rows", /completed/i.test(experiments.pressed || "") && experiments.rows >= 2 && experiments.allComplete, `${experiments.rows} rows`);
  await page.evaluate(`document.querySelector('dialog.panel button.icon-close')?.click()`);
  await waitFor(page, `!document.querySelector('dialog.panel')`, { timeout: 5000 });

  await page.evaluate(`document.querySelector('button.brand')?.click()`);
  await waitFor(page, `document.querySelector('button.kids-node')`, { timeout: 5000 });
  await waitFor(page, `!document.querySelector('button.kids-node small')?.textContent.includes('syncing')`, { timeout: 60000 });
  // The second home-screen door opens the SAME catalogue pre-filtered to
  // the first level, so the walk widens it back to everything before
  // looking for a card that sits at another level. One surface, one list.
  check("the catalogue opens from the second home door", await page.evaluate(`(() => { const button = document.querySelector('button.kids-node'); button?.click(); return Boolean(button); })()`)
    && await waitFor(page, `document.querySelector('dialog #catalog-title')`, { timeout: 5000 }));
  await page.evaluate(`document.querySelector('dialog .chips.levels button')?.click()`);
  // The list is a WINDOW: only the rows near the viewport are in the DOM,
  // so a card partway down the library is not there to be found by title
  // until something brings it there. Ask for it the way a reader does —
  // the box greps titles and descriptions alike — rather than widening the
  // assertion to whichever card happens to be drawn.
  await page.evaluate(`(() => {
    const box = document.querySelector('dialog input.filter');
    if (!box) return;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")
      .set.call(box, "Hot pack and cold pack");
    box.dispatchEvent(new Event("input", { bubbles: true }));
  })()`);
  await waitFor(page, `[...document.querySelectorAll('dialog article h2')].some((item) => /Hot pack and cold pack/i.test(item.textContent || ""))`, { timeout: 5000 });
  const kids = JSON.parse(await page.evaluate(`(() => {
    const cards = [...document.querySelectorAll('dialog article')];
    const card = cards.find((item) => /Hot pack and cold pack/i.test(item.querySelector('h2')?.textContent || ""));
    const chips = document.querySelector('dialog .chips.levels');
    return JSON.stringify({
      progress: card?.querySelector('.learning-progress')?.getAttribute('data-progress'),
      count: card?.querySelector('.learning-progress strong')?.textContent?.trim(),
      replayLesson: /replay guided lesson/i.test(card?.textContent || ""),
      replayCodex: (card?.textContent?.match(/replay Codex investigation/gi) || []).length,
      selected: chips?.querySelectorAll('button[aria-pressed="true"]').length,
    });
  })()`));
  check("the card reports all linked learning and Replay actions", kids.progress === "all" && kids.count === "3/3" && kids.replayLesson && kids.replayCodex === 2, `${kids.progress} ${kids.count}`);
  check("level chips expose one accessible selected state", kids.selected === 1, `${kids.selected} selected`);
  /* GUI-121. The catalogue is a dialog with cards in it, and it is open
   * right here with a known card matched — so this is where it can be
   * read. Both regimes, and the zoomed one is bracketed in FIVE lines
   * rather than three hundred and seventy: the injection, the reading,
   * the removal. GUI-108's table of measurements is the standing lesson
   * about a zoom bracket long enough to forget you are inside it. */
  await sweepLegibility("catalogue", "1440 px");
  await page.evaluate(`(() => {
    const style = document.createElement("style");
    style.id = "ux-text-zoom";
    style.textContent = "html { font-size: 200% !important; } body { font-size: 200% !important; }";
    document.head.append(style);
  })()`);
  await sweepLegibility("catalogue", "200% text zoom");
  await page.evaluate(`document.getElementById('ux-text-zoom')?.remove()`);
  await settle();
  await page.evaluate(`document.querySelector('dialog header button[aria-label="close"]')?.click()`);
};

/**
 * GUI-126: while a script runs, the catalogue is a caption at the foot of
 * the screen and not a lid on top of it.
 *
 * Measured before the change, in Chrome, against the deployed engine: at
 * 1440x900 the running panel was 250 px and read as a caption; on a
 * 390x844 phone it was 390 px — 46% of the viewport and 39% of the stage;
 * and at **200% text zoom it was 713 px of 900, covering 100% of the
 * stage**. That last reading is the owner's report in numbers.
 *
 * Every element is found by selector and the entry by `data-id`, never by
 * its text: this audit runs in whatever language the shell is in. Each
 * stage of the walk is reported, so a failure names where it stopped
 * rather than arriving as one dead boolean.
 */
/**
 * Sweep the width, do not sample it (GUI-133).
 *
 * GUI-123's defect lived at a shelf-pane width CI produced and the
 * author's box did not: two honest runs of the same check, on the same
 * commit, disagreed — the field measured 139.7 px here and 211 there at
 * the SAME 1440 px viewport. Four sampled viewports cannot answer a
 * question about a continuum, and the viewport was never the variable:
 * the pane was.
 *
 * So this constrains the container directly and walks its own range. It
 * is cheap because the layout reflows without re-navigating: open the
 * amount form once, then resize the pane under it.
 *
 * Proven to fail on the defect rather than merely passing on the fix. With
 * GUI-123 reverted the sweep reports the clip at a 160 px pane — a width
 * no sampled viewport produces on that machine — and it also separates
 * which half of that fix was load-bearing: with the spin buttons hidden
 * but no floor the value still fits at 43 px, and with the spinners back
 * it does not.
 */
const PANE_SWEEP_WIDTHS = [160, 180, 200, 207, 220, 240, 260, 280, 300, 340, 380, 420];

const clippedControls = () => page.evaluate(`(() => {
  const NO_TEXT = new Set(["checkbox","radio","range","color","file","image","hidden"]);
  const out = [];
  for (const el of document.querySelectorAll("input, textarea, select")) {
    const tag = el.tagName.toLowerCase();
    const type = tag === "input" ? (el.getAttribute("type") || "text").toLowerCase() : tag;
    if (NO_TEXT.has(type)) continue;
    if (el.getClientRects().length === 0) continue;
    if (!el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) continue;
    const value = tag === "select"
      ? (el.selectedOptions && el.selectedOptions[0] ? el.selectedOptions[0].textContent.trim() : "")
      : String(el.value || "");
    // The same rule GUI-123's legibility pass uses: a value the browser
    // reports as cut off, short enough that there was nothing to cut.
    if (!value || value.length > 6) continue;
    const cutOff = tag === "select"
      ? el.getBoundingClientRect().width + 0.5 < el.scrollWidth
      : el.scrollWidth > el.clientWidth + 0.5;
    if (!cutOff) continue;
    out.push({ what: tag + "[" + type + "]", value, w: Math.round(el.getBoundingClientRect().width) });
  }
  return JSON.stringify(out);
})()`);

const sweepPaneWidths = async () => {
  const opened = await openAmountForm();
  if (!opened) return { opened: false, widths: 0, clipped: [], narrowest: null };
  const clipped = [];
  let narrowest = null;
  for (const width of PANE_SWEEP_WIDTHS) {
    await page.evaluate(`(() => {
      let style = document.getElementById("pane-width-sweep");
      if (!style) { style = document.createElement("style"); style.id = "pane-width-sweep"; document.head.append(style); }
      style.textContent = "nav.shelf-pane { width: ${width}px !important; min-width: ${width}px !important; "
        + "max-width: ${width}px !important; flex: none !important; }";
    })()`);
    await settle();
    const field = Number(await page.evaluate(`(() => { const e = document.querySelector(".stepper input");
      return e ? String(Math.round(e.getBoundingClientRect().width)) : "0"; })()`));
    if (field > 0 && (narrowest === null || field < narrowest)) narrowest = field;
    for (const entry of JSON.parse(await clippedControls())) clipped.push({ width, ...entry });
  }
  await page.evaluate(`document.getElementById("pane-width-sweep")?.remove()`);
  await settle();
  return { opened: true, widths: PANE_SWEEP_WIDTHS.length, clipped, narrowest };
};

/** The experiment catalogue, reached the way a learner reaches it in
 *  Sandbox: through the utilities drawer. Matched whole rather than by
 *  substring, for the reason `openConceptMap` gives. */
const openExperimentCatalogue = async () => {
  const wanted = ["experiments", "experimente"];
  const present = () => page.evaluate(`Boolean([...document.querySelectorAll('button.tool')].find((item) =>
    ${JSON.stringify(wanted)}.includes((item.textContent || "").trim().toLocaleLowerCase())))`);
  if (!(await present())) {
    await page.evaluate(`document.querySelector('button.utility-toggle')?.click()`);
    await waitFor(page, `document.querySelector('.utility-drawer')`, { timeout: 5000 });
  }
  const there = await waitFor(page, `[...document.querySelectorAll('button.tool')].some((item) =>
    ${JSON.stringify(wanted)}.includes((item.textContent || "").trim().toLocaleLowerCase()))`,
    { timeout: 30000 });
  if (!there) return false;
  await page.evaluate(`(() => {
    const button = [...document.querySelectorAll('button.tool')].find((item) =>
      ${JSON.stringify(wanted)}.includes((item.textContent || "").trim().toLocaleLowerCase()));
    button?.click();
  })()`);
  return waitFor(page, `document.querySelectorAll('dialog.panel article[data-id]').length > 0`, { timeout: 20000 });
};

const startAStepByStepRun = async () => {
  const opened = await page.evaluate(`(() => {
    const entry = [...document.querySelectorAll('dialog.panel article[data-id]')]
      .find((item) => item.offsetParent);
    entry?.querySelector('button')?.click();
    return Boolean(entry);
  })()`);
  if (!opened) return { stage: "no entry to open" };
  await settle();
  // The entry view has tabs and the run lives behind the last of them.
  const tabbed = await page.evaluate(`(() => {
    const tabs = [...document.querySelectorAll('dialog.panel nav.tabs button')];
    tabs[tabs.length - 1]?.click();
    return tabs.length;
  })()`);
  await settle();
  // Some entries gate the run on a prediction; answering any option opens
  // it. The second pace chip is "step by step".
  await page.evaluate(`(() => {
    document.querySelector('dialog.panel .predict button.option')?.click();
    document.querySelectorAll('dialog.panel .pace button')[1]?.click();
  })()`);
  await settle();
  const pressed = await page.evaluate(`(() => {
    const go = [...document.querySelectorAll('dialog.panel button.go')]
      .filter((item) => !item.classList.contains('dock-next') && item.offsetParent && !item.disabled);
    go[0]?.click();
    return go.length;
  })()`);
  await settle();
  // A bench with work on it asks what to do with it first; clearing is the
  // answer that makes the run reproducible.
  await page.evaluate(`(() => {
    const decide = [...document.querySelectorAll('dialog.panel button.go')]
      .filter((item) => !item.classList.contains('dock-next') && item.offsetParent);
    if (decide.length > 1) decide[0].click();
  })()`);
  const running = await waitFor(page, `document.querySelector('dialog.panel.running .dock.waiting')`, { timeout: 40000 });
  return { stage: running ? "running" : "never reached a step", tabs: tabbed, go: pressed };
};

const runningCaptionAudit = () => page.evaluate(`(() => {
  const panel = document.querySelector('dialog.panel.running');
  if (!panel) return JSON.stringify({ running: false });
  // The same two boxes benchScrollAudit measures, by the same selectors.
  const stage = document.querySelector('main .bench-pane .bench');
  const vessel = document.querySelector('.work-surface .vessel-position');
  const controls = panel.querySelector('.dock-controls');
  const account = panel.querySelector('.dock-account');
  const vh = window.innerHeight;
  const box = panel.getBoundingClientRect();
  const c = controls?.getBoundingClientRect();
  const coveredPct = (el) => {
    if (!el) return null;
    const a = el.getBoundingClientRect();
    const overlap = Math.max(0, Math.min(a.bottom, box.bottom) - Math.max(a.top, box.top));
    return a.height ? Math.round((overlap / a.height) * 100) : 0;
  };
  // GUI-130: the run aligns the glass to the top of the caption, and the
  // pane reserves the caption's height at its foot. Do what the run does
  // before measuring, so this asks what a learner actually sees.
  document.querySelector('.work-surface .vessel-position')?.scrollIntoView({ block: 'end' });
  const paneReserve = parseFloat(getComputedStyle(
    document.querySelector('main .bench-pane')).paddingBottom) || 0;
  return JSON.stringify({
    running: true,
    paneReserve: Math.round(paneReserve),
    reserveMatchesCaption: Math.abs(paneReserve - box.height) <= 2,
    rootFontPx: Math.round(parseFloat(getComputedStyle(document.documentElement).fontSize)),
    panelPx: Math.round(box.height),
    viewportPx: vh,
    panelPct: Math.round((box.height / vh) * 100),
    stageCoveredPct: coveredPct(stage),
    // The bottom of the glass is where the liquid, the foam and the
    // bubbles are drawn, and it is the half a bottom-anchored caption
    // takes first.
    vesselCoveredPct: coveredPct(vessel),
    // The press a learner repeats has to be on screen and inside the
    // caption: a capped panel that scrolls its own buttons away is a run
    // nobody can continue.
    controlsOnScreen: Boolean(c && c.top >= 0 && c.bottom <= vh + 1 && c.height > 0),
    controlsInsidePanel: Boolean(c && c.bottom <= box.bottom + 1),
    // What gives way is the account, and it must be able to.
    accountScrolls: Boolean(account && getComputedStyle(account).overflowY === 'auto'),
  });
})()`);

/**
 * Stop the run, close the catalogue, and put the bench back.
 *
 * The bench is shared state for every check after this one, and the entry
 * this audit opens is whichever sorted first — which may be a script that
 * works in two vessels. Leaving that behind made "the bench holds exactly
 * one vessel to measure", three hundred lines below, fail on a bench this
 * audit had furnished.
 */
const stopTheRun = async () => {
  await page.evaluate(`(() => {
    const buttons = [...document.querySelectorAll('dialog.panel.running .dock-controls button.stop')];
    buttons[buttons.length - 1]?.click();
  })()`);
  await settle();
  await page.evaluate(`document.querySelector('dialog.panel button.icon-close')?.click()`);
  await settle();
  await page.evaluate(`document.querySelector('button.clear-toggle')?.click()`);
  await settle();
  await page.evaluate(`document.querySelector('button.clear-yes')?.click()`);
  await waitFor(page, `!document.querySelector('.work-surface .vessel-position')`, { timeout: 20000 });
};

const periodicAudit = () => page.evaluate(`(() => {
  const panel = document.querySelector('dialog.table-panel');
  const options = [...(panel?.querySelectorAll('[role="option"]') || [])];
  const symbols = options.map((option) => option.querySelector('.sym')?.textContent?.trim());
  return JSON.stringify({
    options: options.length,
    symbols,
    unnamed: options.filter((option) => !option.getAttribute('aria-label')).length,
    panelOverflow: panel ? panel.scrollWidth - panel.clientWidth : null,
    viewportOverflow: document.documentElement.scrollWidth - document.documentElement.clientWidth,
    animations: panel?.getAnimations({ subtree: true }).filter((animation) => animation.playState === 'running').length ?? 0,
  });
})()`);

/* -- GUI-121: text that is meant to be read must have a box to read it in --
 *
 * The class of defect GUI-120 turned out to be an instance of.
 *
 * In the latest-result card, at 200% text zoom, four explicit grid tracks
 * held a 32 px tick, a 165 px ΔT badge and 90 px of icons in a 263 px row,
 * so `minmax(0, 1fr)` resolved the name column to ZERO and `.operation`'s
 * own `max-width: 100%; overflow: hidden` clipped the operation name and
 * the reaction class out of existence. The card's entire answer to *what
 * just happened* was not painted, at the accessibility setting this suite
 * exists to test — and NOTHING here could see it, because a card with no
 * legible content is exactly as tall as a card with some. Every height,
 * overlap and share assertion in this file passed on that card.
 *
 * So the assertion is not about the card. It is about the class: content
 * squeezed to nothing by rem-sized furniture beside it, in a container
 * that is itself perfectly healthy. Stated generally:
 *
 *     an element that carries text a reader is meant to read must have a
 *     box that text can be painted in — at every regime this suite drives.
 *
 * WHAT COUNTS AS "MEANT TO BE READ". An element with non-whitespace text
 * in its OWN child text nodes. Own text, not `textContent`: otherwise
 * every ancestor up to `<body>` carries the same string and a single
 * defect is reported thirty times, at thirty different boxes, only one of
 * which is the one that failed.
 *
 * WHAT IS DELIBERATELY EXCLUDED, each counted and printed so that a
 * shrinking sample cannot quietly empty this check:
 *
 *   ariaHidden  `aria-hidden="true"` on the element or any ancestor. A
 *               decorative tick, a `·` separator, a duplicated glyph: the
 *               app has already said this text is not to be read.
 *   srOnly      `.sr-only` / `.visually-hidden` on the element or any
 *               ancestor. Being a 1 px box with `clip-path: inset(50%)`
 *               is the POINT of that class — it is what GUI-120 turned
 *               the card's eyebrow into.
 *   noBox       No box at all (`getClientRects()` is empty): `display:
 *               none`, `[hidden]`, a closed `<details>`, an unopened
 *               `<dialog>`. Not painted, and deliberately so. This is the
 *               collapsed-disclosure case, and it is why the sweep opens
 *               each surface before measuring it rather than trawling the
 *               whole document once.
 *   invisible   `checkVisibility()` says no: `visibility: hidden`,
 *               `opacity: 0`, `content-visibility: hidden`.
 *   nested      A descendant of something already reported. The outermost
 *               offender is the one that describes the defect.
 *
 * WHAT IS NOT EXCLUDED, and why it is not a false positive: a scroll
 * container. `overflow: auto` and `overflow: scroll` are NOT treated as
 * clips here, so text scrolled out of the journal's feed, the catalogue's
 * window or a chip rail is never reported — it is one gesture from the
 * reader. Only `overflow: hidden` and `overflow: clip` clip, because
 * those a reader cannot undo. The viewport is not a clip either: an
 * element pushed off the page is what the `viewportOverflow` and
 * `bodyOverflow` checks above already measure, and treating it as one
 * here would report the `position: absolute; left: -9999px` idiom as a
 * defect every time it appeared.
 *
 * TWO TIERS, because "zero" and "unreadable" are different failures:
 *
 *   blank     the visible box is 0 in either axis. Nothing of this text
 *             reaches the screen. This is GUI-120's `.operation`.
 *   squeezed  the visible box survives but is narrower than one em with
 *             more than one character to paint, or shorter than half an
 *             em. Not even one character of it can be read.
 *
 * FORM CONTROLS (GUI-123). Everything above reads TEXT NODES, and an
 * `<input>` has none: its value and its placeholder are painted by the
 * control itself. So the whole net passed over them, and `Shelf.svelte`
 * has carried a standing comment since the stepper was built — *"the
 * number field was measured at 33px — too narrow to edit in"* — which is
 * this defect, written down at the scene and unreachable by the check.
 *
 * The ruling says a value a reader typed, painted too small to read, is
 * the same defect as a heading painted at zero. It also warns that
 * **placeholders legitimately truncate**, so one threshold for both would
 * cry wolf. They get different ones:
 *
 *   a VALUE is squeezed when it does not fit its own control AND it is
 *     short — six characters or fewer. `scrollWidth > clientWidth` on an
 *     input is the browser saying the content is cut off; for a sentence
 *     that is ordinary, because the caret scrolls it and this file's own
 *     rule is that a scroller is not a clip. For "1000" in a 33 px box it
 *     is the defect the ruling named.
 *   a PLACEHOLDER is only ever reported BLANK. A hint cut short is a hint,
 *     and the reader has lost nothing they put there themselves.
 *
 * Both are reported blank on the same terms as text: a box that is zero
 * in an axis paints nothing, whatever is in it.
 *
 * Controls with no painted text are excluded and counted (`noText`):
 * checkbox, radio, range, color, file, image and hidden. A `<select>` IS
 * measured, through its selected option's label, because a unit chip
 * reading "mL" clipped to "m" is the same defect wearing a different tag.
 */
const legibility = {
  surfaces: [],
  blank: [],
  squeezed: [],
  regimes: new Set(),
  controls: [],
  excluded: { ariaHidden: 0, srOnly: 0, srIdiom: 0, noBox: 0, invisible: 0, nested: 0, noText: 0 },
};

/** One measurement of one open surface, in whichever regime the caller is in.
 *
 * `regime` is passed in and printed rather than sniffed, because THAT is
 * GUI-120's second lesson: `#ux-text-zoom` is injected on one line of this
 * file and removed over 300 lines below it, and GUI-108's whole table of
 * measurements sat inside that bracket without saying so. The root font
 * size comes back with every reading so the log states which regime it was
 * taken in even if a caller mislabels it. */
const legibilityProbe = (surface, regime) => page.evaluate(`(() => {
  const SKIP = new Set(["SCRIPT", "STYLE", "TEMPLATE", "OPTION", "NOSCRIPT", "SELECT", "TITLE"]);
  const found = { sampled: 0, controls: 0, blank: [], squeezed: [],
    excluded: { ariaHidden: 0, srOnly: 0, srIdiom: 0, noBox: 0, invisible: 0, nested: 0, noText: 0 } };
  const reported = [];
  // Svelte's scoping hash is not a name: it changes whenever a
  // component's CSS changes, so a signature carrying one could never be
  // matched on and a report carrying one is noise.
  const describe = (el) => {
    const classes = typeof el.className === "string"
      ? el.className.trim().split(" ").filter(Boolean)
        .filter((name) => name.slice(0, 7) !== "svelte-").slice(0, 2) : [];
    return el.tagName.toLowerCase() + (el.id ? "#" + el.id : "")
      + (classes.length ? "." + classes.join(".") : "");
  };
  // Own text nodes only. See the comment above: textContent would report
  // one defect at every ancestor of it.
  const ownText = (el) => {
    let text = "";
    for (const node of el.childNodes) if (node.nodeType === 3) text += node.nodeValue;
    return text.trim();
  };
  const screenReaderOnly = (el) => {
    let node = el;
    while (node && node !== document.body) {
      if (node.classList && (node.classList.contains("sr-only")
        || node.classList.contains("visually-hidden"))) return true;
      node = node.parentElement;
    }
    return false;
  };
  // The box a reader can actually see: the element's own box, cut down by
  // every ancestor clip BETWEEN it and the first ancestor that scrolls.
  // The element's own overflow never clips itself, so the walk starts at
  // the parent.
  //
  // The scroller rule is the whole difference between a defect and a
  // list. overflow auto and scroll are not clips: what lies outside them
  // is one gesture from the reader. And once an axis has a scroller, no
  // ancestor ABOVE it may clip in that axis either -- otherwise a row
  // below the fold of the cabinet's own .groups scroller is cut to zero
  // height by the .shelf-pane overflow: hidden three levels up, and every
  // bottle the reader has not scrolled to yet is reported as invisible.
  // That reading is what the first run of this sweep produced: 1117 of
  // them on one surface.
  //
  // Nothing in this script may contain a backtick: it is inside the
  // template literal that carries it to the page.
  const visibleBox = (el) => {
    const rect = el.getBoundingClientRect();
    let left = rect.left, top = rect.top, right = rect.right, bottom = rect.bottom;
    let clippedBy = "";
    let scrollsX = false, scrollsY = false;
    let node = el.parentElement;
    while (node && node !== document.documentElement) {
      const style = getComputedStyle(node);
      const reachableX = style.overflowX === "auto" || style.overflowX === "scroll";
      const reachableY = style.overflowY === "auto" || style.overflowY === "scroll";
      const clipsX = !scrollsX && (style.overflowX === "hidden" || style.overflowX === "clip");
      const clipsY = !scrollsY && (style.overflowY === "hidden" || style.overflowY === "clip");
      if (clipsX || clipsY) {
        const box = node.getBoundingClientRect();
        const was = left + "/" + top + "/" + right + "/" + bottom;
        if (clipsX) { left = Math.max(left, box.left); right = Math.min(right, box.right); }
        if (clipsY) { top = Math.max(top, box.top); bottom = Math.min(bottom, box.bottom); }
        if (!clippedBy && was !== left + "/" + top + "/" + right + "/" + bottom) clippedBy = describe(node);
      }
      if (reachableX) scrollsX = true;
      if (reachableY) scrollsY = true;
      node = node.parentElement;
    }
    return { own: rect, width: Math.max(0, right - left), height: Math.max(0, bottom - top), clippedBy };
  };
  const round = (value) => Math.round(value * 10) / 10;

  for (const el of document.body.querySelectorAll("*")) {
    if (SKIP.has(el.tagName)) continue;
    const text = ownText(el);
    if (!text) continue;
    if (el.closest('[aria-hidden="true"]')) { found.excluded.ariaHidden += 1; continue; }
    if (screenReaderOnly(el)) { found.excluded.srOnly += 1; continue; }
    // The same intent written inline rather than as a class: a 1 px
    // absolutely positioned box with clip-path: inset(50%). Vessel's
    // .observation-status is one, and it is a live region -- announced,
    // never painted, exactly as designed.
    const own = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    if (own.width <= 2 && own.height <= 2 && style.position === "absolute"
      && (style.clipPath !== "none" || style.overflow === "hidden")) {
      found.excluded.srIdiom += 1; continue;
    }
    if (el.getClientRects().length === 0) { found.excluded.noBox += 1; continue; }
    if (!el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) {
      found.excluded.invisible += 1; continue;
    }
    found.sampled += 1;
    const box = visibleBox(el);
    const em = parseFloat(style.fontSize) || 16;
    const blank = box.width <= 0.5 || box.height <= 0.5;
    // Squeezed is measured against what the text NEEDS, not against an
    // absolute floor. A 22 px box holding a two-letter element symbol at
    // a 23 px font paints all of it and is not squeezed; a 20 px box
    // holding 200 px of German compound noun paints not one character of
    // it and is. So the bar is the SMALLER of one em and the content's
    // own width -- a short string is allowed to be short.
    const needsWidth = Math.min(em, el.scrollWidth);
    const needsHeight = Math.min(em * 0.5, el.scrollHeight);
    const squeezed = !blank
      && ((box.width + 0.5 < needsWidth && text.length > 1) || box.height + 0.5 < needsHeight);
    if (!blank && !squeezed) continue;
    if (reported.some((other) => other.contains(el))) { found.excluded.nested += 1; continue; }
    reported.push(el);
    const parent = el.parentElement;
    const parentBox = parent ? parent.getBoundingClientRect() : { width: 0, height: 0 };
    (blank ? found.blank : found.squeezed).push({
      surface: ${JSON.stringify(surface)},
      regime: ${JSON.stringify(regime)},
      element: describe(el),
      text: text.slice(0, 44),
      width: round(box.width), height: round(box.height),
      ownWidth: round(box.own.width), ownHeight: round(box.own.height),
      clippedBy: box.clippedBy,
      parent: parent ? describe(parent) : "",
      parentWidth: round(parentBox.width), parentHeight: round(parentBox.height),
      em: round(em),
    });
  }
  // GUI-123: the same question asked of the controls, whose text is not
  // in a text node. Deliberately a second pass rather than a branch in
  // the loop above: the thresholds differ, and folding two rules into one
  // walk is how the looser of them ends up applied to both.
  const NO_TEXT = new Set(["checkbox", "radio", "range", "color", "file", "image", "hidden"]);
  for (const el of document.body.querySelectorAll("input, textarea, select")) {
    const tag = el.tagName.toLowerCase();
    const type = tag === "input" ? (el.getAttribute("type") || "text").toLowerCase() : tag;
    if (NO_TEXT.has(type)) { found.excluded.noText += 1; continue; }
    if (el.closest('[aria-hidden="true"]')) { found.excluded.ariaHidden += 1; continue; }
    if (screenReaderOnly(el)) { found.excluded.srOnly += 1; continue; }
    if (el.getClientRects().length === 0) { found.excluded.noBox += 1; continue; }
    if (!el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true })) {
      found.excluded.invisible += 1; continue;
    }
    // A select paints its selected option; an input paints its value, or
    // its placeholder when it has none.
    const value = tag === "select"
      ? (el.selectedOptions && el.selectedOptions[0] ? el.selectedOptions[0].textContent.trim() : "")
      : String(el.value || "");
    const hint = tag === "select" ? "" : String(el.getAttribute("placeholder") || "");
    const painted = value || hint;
    if (!painted) { found.excluded.noText += 1; continue; }
    found.controls += 1;
    const box = visibleBox(el);
    const style = getComputedStyle(el);
    const em = parseFloat(style.fontSize) || 16;
    const blank = box.width <= 0.5 || box.height <= 0.5;
    // The strict rule, and only for a value the reader put there: the
    // browser says the content is cut off, and the content is short
    // enough that there was nothing to cut. A select cannot scroll its
    // own label, so an overflowing one is cut off outright.
    const cutOff = tag === "select"
      ? box.width + 0.5 < el.scrollWidth
      : el.scrollWidth > el.clientWidth + 0.5;
    const squeezed = !blank && Boolean(value) && value.length <= 6 && cutOff;
    if (!blank && !squeezed) continue;
    const parent = el.parentElement;
    const parentBox = parent ? parent.getBoundingClientRect() : { width: 0, height: 0 };
    (blank ? found.blank : found.squeezed).push({
      surface: ${JSON.stringify(surface)},
      regime: ${JSON.stringify(regime)},
      element: describe(el) + "[" + type + "]",
      // Say WHICH rule fired: a blank placeholder and a clipped value are
      // different findings and a reader of the log needs to know which.
      text: (value ? "value " : "placeholder ") + JSON.stringify(painted.slice(0, 30)),
      width: round(box.width), height: round(box.height),
      ownWidth: round(box.own.width), ownHeight: round(box.own.height),
      clippedBy: box.clippedBy,
      parent: parent ? describe(parent) : "",
      parentWidth: round(parentBox.width), parentHeight: round(parentBox.height),
      em: round(em),
    });
  }
  found.root = getComputedStyle(document.documentElement).fontSize;
  return JSON.stringify(found);
})()`);

/**
 * Expand a bottle's amount form before sweeping the cabinet (GUI-123).
 *
 * Without this the control sweep reads the search box and the two dials
 * and nothing else: the stepper — the one control this repo has a
 * standing comment about, *"the number field was measured at 33px — too
 * narrow to edit in"* — is behind a disclosure and was never in the
 * sample. A net that does not reach the thing it was written for is a net
 * that passes.
 *
 * Tolerant on purpose: the cabinet is not open at every call site, and a
 * sweep that threw here would take the surfaces after it down with it.
 * Returns whether the form is on screen, so a caller can say so.
 */
const openAmountForm = async () => {
  await page.evaluate(`(() => {
    if (document.querySelector('.stepper input')) return;
    const bottle = [...document.querySelectorAll('nav.shelf-pane ul li button.species')]
      .find((item) => item.offsetParent);
    bottle?.click();
  })()`);
  await settle();
  return Boolean(await page.evaluate(`Boolean(document.querySelector('.stepper input'))`));
};

/** Measure one surface and fold it into the run's tally, printing the
 * reading as it goes so a CI log says where every offender was found. */
const sweepLegibility = async (surface, regime) => {
  await settle();
  const found = JSON.parse(await legibilityProbe(surface, regime));
  legibility.surfaces.push({ surface, regime, sampled: found.sampled, controls: found.controls, root: found.root });
  legibility.controls.push(found.controls);
  legibility.regimes.add(regime);
  for (const entry of found.blank) legibility.blank.push(entry);
  for (const entry of found.squeezed) legibility.squeezed.push(entry);
  for (const key of Object.keys(legibility.excluded)) legibility.excluded[key] += found.excluded[key];
  console.log(`   ..    legibility · ${regime} · ${surface}: ${found.sampled} read `
    + `+ ${found.controls} control(s) at a ${found.root} root, `
    + `${found.blank.length} blank, ${found.squeezed.length} squeezed`);
  for (const entry of found.blank.concat(found.squeezed)) {
    console.log(`          ${entry.element} "${entry.text}" `
      + `visible ${entry.width}x${entry.height} of own ${entry.ownWidth}x${entry.ownHeight} `
      + `(em ${entry.em}${entry.clippedBy ? `, clipped by ${entry.clippedBy}` : ""}) `
      + `in ${entry.parent} ${entry.parentWidth}x${entry.parentHeight}`);
  }
  return found;
};

/* Standing exceptions to the legibility assertion: elements this sweep
 * reports as painted at zero, named by PRECISE SELECTOR and regime rather
 * than by any text they happen to render, and guarded from both
 * directions — a new zero outside this list fails the sweep, and an entry
 * in it that stops reproducing fails it too.
 *
 * It is empty, and that is a result rather than a default. GUI-121 filled
 * it with the three instances it could not close: `span.selection-copy`
 * and `div.more-actions` under `div.bench-pane`, and `p.tally` under
 * `nav.shelf-pane`. All three were the same finding — at 200% text zoom a
 * pane's column of children is taller than the pane, the pane clips with
 * `overflow: hidden`, and what falls out the bottom sits under no
 * scroller at all, so it is not below a fold, it is gone.
 *
 * GUI-122 answered it the way the owner ruled: the pane scrolls. Both
 * panes now carry `overflow: hidden auto`, and a scroller is not a clip —
 * `visibleBox` above stops cutting at an ancestor once an axis of it is
 * reachable, which is the same rule that keeps every unscrolled bottle in
 * the cabinet from being reported invisible. The checks that the stage
 * stays on screen while it scrolls are up in the 200% block, not here:
 * this list is about what is PAINTED, and that ruling is about what is
 * reachable.
 */
const KNOWN_OPEN = [];
const knownOpen = (entry) => KNOWN_OPEN.find((known) =>
  known.regime === entry.regime
  && (known.parent === undefined || known.parent === entry.parent)
  && (known.element === undefined || known.element === entry.element));

const legibilityDetail = (entries) => entries.slice(0, 8).map((entry) =>
  `${entry.regime} · ${entry.surface} · ${entry.element} "${entry.text}" `
  + `${entry.width}x${entry.height} in ${entry.parent} ${entry.parentWidth}x${entry.parentHeight}`
  + `${entry.clippedBy ? ` clipped by ${entry.clippedBy}` : ""}`).join("  |  ");

/**
 * Two things a screenshot shows at a glance and no other check here asked:
 * is anything lying on top of a control, and can the words be read against
 * what is behind them.
 *
 * The imprint used to float over the corner and took the middle of the
 * phone's journal tab with it; vessel names were dim ink on a coloured
 * counter at 1.3:1; pour's icon was white on white because a more specific
 * rule had taken its background away.
 */
const legibilityAudit = () => page.evaluate(`(() => {
  const pixel = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  const rgba = (css) => {
    pixel.clearRect(0, 0, 1, 1);
    pixel.fillStyle = css;
    pixel.fillRect(0, 0, 1, 1);
    const [r, g, b, a] = pixel.getImageData(0, 0, 1, 1).data;
    return [r, g, b, a / 255];
  };
  const over = (top, ground) => [0, 1, 2].map((i) => top[i] * top[3] + ground * (1 - top[3]));
  const luminance = (c) => c.slice(0, 3).map((v) => v / 255)
    .map((v) => v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
    .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
  const ratio = (a, b) => {
    const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
    return (hi + 0.05) / (lo + 0.05);
  };
  // The ground under a translucent plate is a drawing, so take the worse of
  // black and white; under a gradient, take its worst stop.
  const worst = (element, plate) => {
    if (!element || !plate) return 0;
    const ink = rgba(getComputedStyle(element).color);
    const style = getComputedStyle(plate);
    const stops = style.backgroundImage.match(/(?:rgba?|color|oklab|oklch|hsla?)\\([^()]*\\)/g);
    return Math.min(...(stops ?? [style.backgroundColor]).flatMap((css) => {
      const fill = rgba(css);
      return [0, 255].map((ground) => ratio(ink, over(fill, ground)));
    }));
  };
  const imprint = document.querySelector('body > .imprint a, body > a[href*="impressum"]');
  const box = imprint?.getBoundingClientRect();
  const covered = [...document.querySelectorAll('button, a[href], input, select')].filter((control) => {
    if (control === imprint) return false;
    const r = control.getBoundingClientRect();
    return box && r.width > 0 && r.height > 0
      && r.left < box.right && r.right > box.left && r.top < box.bottom - 0.5 && r.bottom > box.top + 0.5;
  }).map((control) => (control.getAttribute('aria-label') || control.textContent).trim().slice(0, 40));
  return JSON.stringify({
    imprint: box ? { bottom: box.bottom, height: box.height, right: box.right } : null,
    width: innerWidth, height: innerHeight, covered,
    names: [...document.querySelectorAll('.vessel .label')].map((label) => worst(label, label)),
    pour: worst(document.querySelector('.actions .pour .icon'), document.querySelector('.actions .pour')),
    // GUI-136. The counter as the room paints it, and what stands on it.
    ...(() => {
      const deck = document.querySelector('.bench-deck');
      const bench = document.querySelector('.bench');
      const glass = document.querySelector('.vessel path.glass');
      if (!deck || !bench || !glass) return { glass: 0, gutter: -1, chosen: 'none' };
      const probe = document.createElement('i');
      probe.style.color = 'var(--deck-top-colour)';
      deck.append(probe);
      const counter = rgba(getComputedStyle(probe).color);
      probe.remove();
      const [d, b] = [deck.getBoundingClientRect(), bench.getBoundingClientRect()];
      const chosen = document.querySelector('.vessel.selected');
      return {
        glass: ratio(rgba(getComputedStyle(glass).stroke), counter),
        gutter: Math.max(d.left - b.left, b.right - d.right),
        chosen: chosen ? String(rgba(getComputedStyle(chosen).backgroundColor)[3]) : 'none',
      };
    })(),
  });
})()`);
const checkLegibility = async (where) => {
  const seen = JSON.parse(await legibilityAudit());
  check(`the imprint is whole on screen (${where})`,
    Boolean(seen.imprint) && seen.imprint.height >= 14 && seen.imprint.bottom <= seen.height + 0.5
      && seen.imprint.right <= seen.width + 0.5, JSON.stringify(seen.imprint));
  check(`and it lies on top of no control (${where})`, Boolean(seen.imprint) && seen.covered.length === 0, seen.covered.join(", "));
  check(`every vessel's name reads at 4.5:1 or better (${where})`,
    seen.names.length > 0 && seen.names.every((value) => value >= 4.5),
    seen.names.map((value) => value.toFixed(2)).join(", "));
  check(`pour's icon reads at 3:1 or better on its button (${where})`, seen.pour >= 3, seen.pour.toFixed(2));
  check(`the glass outline reads at 3:1 or better on the counter (${where})`, seen.glass >= 3, seen.glass.toFixed(2));
  // One pixel each side is the bench pane's own border.
  check(`the counter runs to both edges of the bench (${where})`, seen.gutter >= 0 && seen.gutter <= 2, `${seen.gutter}px`);
  check(`the chosen vessel does not cover the counter behind it (${where})`, seen.chosen === "0", `background alpha ${seen.chosen}`);
};

try {
  await viewport(1440, 900);
  await learningProgressJourney();
  // The journey above left this browser in Story; the rest of the audit is
  // the unlocked bench, chosen the way the shell itself remembers it.
  await page.evaluate(`localStorage.setItem("kerotakis.mode.v1", "sandbox")`);
  await page.goto(`${origin}/app/`);
  check("the desktop bench opens", await openBench());

  /* -- GUI-114: apparatus stands on something ---------------------------- */
  const benchStood = await ensureGlassware();
  await settle();
  const benchTop = JSON.parse(await benchSurfaceAudit());
  check("the bench pane is on screen with a scene on it",
    benchStood && benchTop.paneShown === true && benchTop.scene === true,
    JSON.stringify({ waited: benchStood, paneShown: benchTop.paneShown, scene: benchTop.scene }));
  check("the bench draws a work surface under its objects",
    benchTop.surface && benchTop.deck, JSON.stringify({ surface: benchTop.surface, deck: benchTop.deck }));
  check("the work surface reaches the front and the full width of the bench",
    benchTop.full === true, JSON.stringify({ full: benchTop.full, surfaceHeight: benchTop.surfaceHeight }));
  check("there is wall above the counter, not counter to the ceiling",
    benchTop.wall > 24, `${benchTop.wall}px of wall`);
  // GUI-121, first vantage point. The desktop bench, the shelf pane and the
  // journal are all mounted here: one reading covers the three surfaces the
  // app opens on.
  check("the amount form is open where the sweep can read its field (1440 px)",
    await openAmountForm());
  await sweepLegibility("bench, cabinet and journal", "1440 px");

  /* -- GUI-133: sweep the pane's width rather than sampling viewports -- */
  const paneSweep = await sweepPaneWidths();
  check("the pane-width sweep opened the form it is about",
    paneSweep.opened && paneSweep.widths >= 10, JSON.stringify({ opened: paneSweep.opened, widths: paneSweep.widths }));
  check("no control clips its own value at any pane width",
    paneSweep.clipped.length === 0,
    paneSweep.clipped.map((c) => `${c.width}px pane → ${c.what} "${c.value}" in ${c.w}px`).join("  |  ")
      || `${paneSweep.widths} widths, narrowest field ${paneSweep.narrowest}px`);

  /* -- GUI-126: the run is the experiment, and the caption is a caption -- */
  if (await openExperimentCatalogue()) {
    const started = await startAStepByStepRun();
    check("a catalogue entry runs step by step on the visible bench",
      started.stage === "running", JSON.stringify(started));
    if (started.stage === "running") {
      // Both regimes in one bracket of five lines, and each reading says
      // which one it came from — GUI-108's standing lesson about a zoom
      // bracket long enough to forget you are inside it.
      for (const regime of ["1440 px", "200% text zoom"]) {
        if (regime !== "1440 px") {
          await page.evaluate(`(() => {
            const style = document.createElement("style");
            style.id = "ux-text-zoom";
            style.textContent = "html { font-size: 200% !important; } body { font-size: 200% !important; }";
            document.head.append(style);
          })()`);
          await settle();
        }
        const caption = JSON.parse(await runningCaptionAudit());
        const said = `${regime}: ${caption.panelPx}px of ${caption.viewportPx} (${caption.panelPct}%), `
          + `stage ${caption.stageCoveredPct}% covered, vessel ${caption.vesselCoveredPct}% covered, `
          + `root ${caption.rootFontPx}px`;
        // A third of the screen, with the 9rem floor the cap carries for
        // the zoomed case: 288px of 900 is 32%, so 40 is the bound that
        // holds in both regimes and still fails the 79% this replaces.
        check(`the running caption takes at most 40% of the screen (${regime})`,
          caption.running === true && caption.panelPct <= 40, said);
        check(`the stage is not wholly behind the caption (${regime})`,
          caption.stageCoveredPct !== null && caption.stageCoveredPct < 80, said);
        // GUI-130 moved this from "keeps half" to "is essentially clear".
        // Measured after the change: 0% at 1440x900 and on a 390x844
        // phone, 1% at a 32 px root — where before it was 21%, and 59%
        // when the alignment used `block: "nearest"`. 15 leaves room for
        // a pixel of border and nowhere near enough for a regression.
        check(`the glass is clear of the caption (${regime})`,
          caption.vesselCoveredPct !== null && caption.vesselCoveredPct < 15,
          `${regime}: vessel ${caption.vesselCoveredPct}% covered`);
        check(`the bench pane reserves the caption's height at its foot (${regime})`,
          caption.reserveMatchesCaption === true,
          `${regime}: reserve ${caption.paneReserve}px against a ${caption.panelPx}px caption`);
        check(`the run's controls are on screen and inside the caption (${regime})`,
          caption.controlsOnScreen === true && caption.controlsInsidePanel === true,
          JSON.stringify({ onScreen: caption.controlsOnScreen, inside: caption.controlsInsidePanel }));
        check(`what gives way is the account, not the controls (${regime})`,
          caption.accountScrolls === true, `accountScrolls=${caption.accountScrolls}`);
      }
      await page.evaluate(`document.getElementById('ux-text-zoom')?.remove()`);
      await settle();
    }
    await stopTheRun();
  } else {
    check("the experiment catalogue opens from the utilities drawer", false);
  }
  await ensureGlassware();
  await settle();
  // The precondition, said out loud: an empty bench proves nothing about
  // what standing on it looks like.
  check("the bench has glassware to stand on it", (benchTop.stood ?? []).length > 0,
    `${(benchTop.stood ?? []).length} vessel(s)`);
  check("every vessel rests on the work surface rather than floating over it",
    (benchTop.floating ?? []).length === 0 && (benchTop.stood ?? []).length > 0,
    JSON.stringify(benchTop.stood ?? []));

  /* -- GUI-122: the pane scrolls, and at 100% it has nothing to scroll --
   *
   * The ruling's cost is a scrollbar this pane does not have at 100%, so
   * the first thing asserted about the change is that 100% is unchanged.
   * This reading is taken at 1440 px with no `#ux-text-zoom` in the
   * document, and it says so: the zoomed reading of the same pane is
   * several hundred lines below, under "200% text zoom".
   *
   * The precondition is its own check. A pane with no dock in it fits
   * trivially, and "fits" would then be a fact about an empty pane
   * rather than about the layout — which is the shape of mystery a bare
   * `false` three steps downstream costs four debugging cycles.
   */
  const benchScrolls100 = JSON.parse(await benchScrollAudit("1440 px"));
  check("the bench pane is measurable, with a stage, a vessel and a dock in it",
    benchScrolls100.present && benchScrolls100.hasStage && benchScrolls100.hasVessel
      && benchScrolls100.hasDock,
    JSON.stringify(benchScrolls100));
  check("at 100% the bench pane's column still fits inside the pane",
    benchScrolls100.overflow <= 1,
    `${benchScrolls100.overflow}px over ${benchScrolls100.clientHeight}px at a ${benchScrolls100.root} root`);
  check("at 100% the dock is whole on screen with nothing to scroll",
    (benchScrolls100.atTop.dock?.visible ?? 0) >= (benchScrolls100.atTop.dock?.height ?? 1) - 1
      && benchScrolls100.ranTo <= 1,
    JSON.stringify({ dock: benchScrolls100.atTop.dock, ranTo: benchScrolls100.ranTo }));
  const entry = JSON.parse(await page.evaluate(`JSON.stringify({
    chooser: Boolean(document.querySelector('dialog.world')),
    console: Boolean(document.querySelector('form.bar')),
    mapRoute: Boolean(document.querySelector('button.brand')),
  })`));
  check("the deployment lands on the bench, not on a chooser", entry.chooser === false);
  check("the command line is off until it is asked for", entry.console === false);
  check("the world map stays one press away", entry.mapRoute === true);
  const header = JSON.parse(await page.evaluate(`(() => {
    const dial = document.querySelector('.dial select');
    const locale = document.querySelector('.locale select');
    const selected = (element) => element?.options[element.selectedIndex]?.textContent?.trim() ?? "";
    return JSON.stringify({
      levels: dial?.options.length ?? 0,
      dialButtons: document.querySelectorAll('.dial button').length,
      dialWidth: dial?.getBoundingClientRect().width ?? 0,
      dialShows: selected(dial),
      localeShows: selected(locale),
      localeName: locale?.getAttribute('aria-label') ?? "",
    });
  })()`));
  check("the register is one compact control holding all three levels",
    header.levels === 3 && header.dialButtons === 0 && header.dialWidth <= 180,
    `${header.levels} levels, ${Math.round(header.dialWidth)}px`);
  const wasTheme = await page.evaluate(`document.documentElement.getAttribute('data-theme')`);
  for (const theme of ["light", "dark", "contrast"]) {
    await page.evaluate(`document.documentElement.setAttribute('data-theme', '${theme}')`);
    await settle();
    await checkLegibility(`desktop, ${theme}`);
  }
  await page.evaluate(wasTheme === null
    ? `document.documentElement.removeAttribute('data-theme')`
    : `document.documentElement.setAttribute('data-theme', ${JSON.stringify(wasTheme)})`);
  check("the register names only the level it is on", /^lv[123]/.test(header.dialShows), header.dialShows);
  check("the language switcher shows a code and still names the language",
    /^[A-Z]{2}$/.test(header.localeShows) && /English|Deutsch/.test(header.localeName),
    `${header.localeShows} — ${header.localeName}`);
  await waitFor(page, `document.querySelector('.observation-status')?.textContent?.trim().length > 0`, { timeout: 60000 });
  const observationStatus = JSON.parse(await page.evaluate(`(() => {
    const status = document.querySelector('.observation-status');
    return JSON.stringify({ live: status?.getAttribute('aria-live'), atomic: status?.getAttribute('aria-atomic'), words: status?.textContent?.trim().length || 0 });
  })()`));
  check("vessel observations have one polite atomic live status", observationStatus.live === "polite" && observationStatus.atomic === "true" && observationStatus.words > 0);
  const desktop = JSON.parse(await layoutAudit());
  check("desktop has no page-level horizontal overflow", desktop.bodyOverflow <= 1, `${desktop.bodyOverflow}px`);
  check("desktop cabinet, bench, and journal are present", Boolean(desktop.cabinet && desktop.bench && desktop.journal));
  if (desktop.cabinet && desktop.bench && desktop.journal) {
    check("desktop panels do not overlap", desktop.cabinet.right <= desktop.bench.left + 1 && desktop.bench.right <= desktop.journal.left + 1);
  }
  /* -- GUI-094: one vessel, and the room it is standing in ---------------
   *
   * Measured on the deployed bench before this check existed: a lone
   * beaker drew at 150 x 210 inside a 1024 x 779 pane — 3.9% of the room
   * it had to itself — because `clamp(64px, 14vw, svgW)` threw away the
   * 224 px that 14vw offered at a 1600 px window and stopped at the
   * glassware constant.
   *
   * That number is also the answer to "why do the effects not look like
   * anything": foam, spill and steam are all drawn to the engine's own
   * quantities, inside a picture too small for any of it to read. So the
   * assertion is a share of the pane, not a pixel size — a pixel size
   * would pass on a phone and fail on a monitor while meaning the same
   * thing.
   *
   * The floor is deliberately well under what the change produces. This
   * guards against the cap coming back, not against a particular design.
   */
  const soloVessel = JSON.parse(await page.evaluate(`(() => {
    const pane = document.querySelector('.bench-pane') || document.querySelector('.bench');
    const vessels = [...document.querySelectorAll('.vessel')];
    const svg = vessels.length === 1 ? vessels[0].querySelector('svg') : null;
    if (!pane || vessels.length !== 1 || !svg) {
      return JSON.stringify({ pane: Boolean(pane), vessels: vessels.length, svg: Boolean(svg) });
    }
    const p = pane.getBoundingClientRect();
    const v = svg.getBoundingClientRect();
    return JSON.stringify({
      pane: true, vessels: 1, svg: true,
      vesselW: Math.round(v.width), vesselH: Math.round(v.height),
      paneW: Math.round(p.width), paneH: Math.round(p.height),
      sharePercent: +((v.width * v.height) / (p.width * p.height) * 100).toFixed(1),
      insidePane: v.left >= p.left - 1 && v.right <= p.right + 1 && v.bottom <= p.bottom + 1,
    });
  })()`));
  // The precondition is its own check: one vessel, or this measures nothing.
  check("the bench holds exactly one vessel to measure",
    soloVessel.vessels === 1 && soloVessel.svg === true, JSON.stringify(soloVessel));
  if (soloVessel.vessels === 1 && soloVessel.svg) {
    check("a vessel alone on the bench is drawn at the size of the bench",
      soloVessel.sharePercent >= 8,
      `${soloVessel.sharePercent}% of the pane (${soloVessel.vesselW}x${soloVessel.vesselH} of ${soloVessel.paneW}x${soloVessel.paneH})`);
    check("and it still fits inside the bench it stands on", soloVessel.insidePane,
      JSON.stringify(soloVessel));
  }

  /* -- GUI-118: glass reads as glass at both sizes and in both themes ----
   *
   * #689 gave a lone vessel 257x360 where it had 150x210. Everything in
   * that picture was tuned for the small one. The drawing is a fixed
   * viewBox scaled by CSS, so nothing geometric breaks; what CAN break is
   * the paint, and the two ways it breaks silently are a gradient whose
   * stops never resolve (a token typo paints the glass flat black) and a
   * colour fixed in the markup that only suits one theme. Each
   * precondition below is its own check, because "glass is wrong" three
   * steps downstream tells the next reader nothing.
   */
  const glassAudit = () => page.evaluate(`(() => {
    const svg = document.querySelector('.vessel svg');
    if (!svg) return JSON.stringify({ svg: false });
    const painted = svg.querySelector('path[fill^="url(#vglass"]');
    const stops = [...svg.querySelectorAll('linearGradient[id^="vglass"] > stop')];
    const colours = stops.map((stop) => getComputedStyle(stop).stopColor);
    const box = svg.getBoundingClientRect();
    return JSON.stringify({
      svg: true,
      painted: Boolean(painted),
      stops: stops.length,
      distinct: [...new Set(colours)].length,
      black: colours.filter((colour) => colour === 'rgb(0, 0, 0)').length,
      width: Math.round(box.width),
      height: Math.round(box.height),
    });
  })()`);
  const glass = JSON.parse(await glassAudit());
  check("a vessel is on the bench to inspect its glass", glass.svg === true, JSON.stringify(glass));
  if (glass.svg) {
    check("the glass body is painted with the curvature gradient, not a flat fill",
      glass.painted === true, JSON.stringify(glass));
    check("the curvature gradient is sampled finely enough to survive the larger vessel",
      glass.stops >= 9, `${glass.stops} stops at ${glass.width}x${glass.height}`);
    check("every glass stop resolves to a real colour, so no token has gone missing",
      glass.black === 0 && glass.distinct >= 2,
      `${glass.distinct} distinct, ${glass.black} unresolved`);
  }
  const glassTokens = JSON.parse(await page.evaluate(`(() => {
    const root = document.documentElement;
    const previous = root.getAttribute('data-theme');
    const read = () => ['--glass-wall', '--glass-core', '--glass-depth']
      .map((name) => getComputedStyle(root).getPropertyValue(name).trim());
    const light = read();
    root.setAttribute('data-theme', 'dark');
    const dark = read();
    root.setAttribute('data-theme', 'contrast');
    const contrast = read();
    if (previous === null) root.removeAttribute('data-theme'); else root.setAttribute('data-theme', previous);
    return JSON.stringify({ light, dark, contrast });
  })()`));
  check("the glass tokens are defined on the default theme",
    glassTokens.light.every((value) => value.length > 0), JSON.stringify(glassTokens.light));
  check("the dark bench gets its own glass, not the light bench's",
    glassTokens.dark.every((value) => value.length > 0)
      && glassTokens.dark.join("|") !== glassTokens.light.join("|"),
    JSON.stringify(glassTokens.dark));
  check("the high-contrast bench gets its own glass too",
    glassTokens.contrast.every((value) => value.length > 0)
      && glassTokens.contrast.join("|") !== glassTokens.light.join("|"),
    JSON.stringify(glassTokens.contrast));

  /* -- GUI-119: the mark for a colour the model could not finish -------
   *
   * `Appearance.spectral_gaps` names the species the engine could not
   * give an optical contribution to. It reached the prose and not the
   * picture, so a vessel whose colour is admittedly incomplete was drawn
   * as confidently as one that is whole.
   *
   * The mark is a hatch. Whether a hatch is DRAWN is the component
   * tests' business — they run it in both directions, gap and no gap.
   * What only a browser can answer is whether the hatch is legible where
   * it lands: it is authored in the fixed viewBox's own units, and a
   * pitch that reads at 257 px can be a flat grey wash at 64 px. So the
   * tile is measured at the real drawn scale, and the two strokes are
   * read as the browser resolves them.
   *
   * Each precondition is its own named check.
   */
  const hatchAudit = () => page.evaluate(`(() => {
    const svg = document.querySelector('.vessel svg');
    const pattern = svg?.querySelector('pattern[id^="vgap"]');
    if (!svg || !pattern) return JSON.stringify({ svg: Boolean(svg), pattern: false });
    const box = svg.getBoundingClientRect();
    // One viewBox unit in CSS pixels. Every length in the drawing is in
    // these, so this is the only conversion the audit needs.
    const unit = box.width / 100;
    const strokes = ['.gap-hatch-under', '.gap-hatch-over'].map((selector) => {
      const path = pattern.querySelector(selector);
      if (!path) return { missing: true };
      const style = getComputedStyle(path);
      return {
        colour: style.stroke,
        width: parseFloat(style.strokeWidth) || 0,
        opacity: parseFloat(style.opacity) || 0,
      };
    });
    return JSON.stringify({
      svg: true,
      pattern: true,
      vesselWidth: Math.round(box.width),
      tilePx: +(Number(pattern.getAttribute('width')) * unit).toFixed(2),
      strokePx: +(strokes[0].width * unit).toFixed(2),
      strokes,
    });
  })()`);
  const hatch = JSON.parse(await hatchAudit());
  check("the vessel on the bench defines the incomplete-colour hatch",
    hatch.svg === true && hatch.pattern === true, JSON.stringify(hatch));
  if (hatch.pattern) {
    // "Resolves" here cannot mean "is not black": --glass-depth IS black
    // on the dark bench, deliberately. A stroke has gone missing when it
    // is absent or fully transparent.
    check("both hatch strokes exist and resolve to a paintable colour",
      hatch.strokes.every((stroke) =>
        !stroke.missing && /^rgb/.test(stroke.colour) && !/,\s*0\)$/.test(stroke.colour)),
      JSON.stringify(hatch.strokes));
    // A single-tone hatch disappears against half the colours the engine
    // can compute. The pair is the whole reason it reads on any liquid.
    check("the two strokes are different colours, so the hatch reads on any liquid",
      hatch.strokes[0].colour !== hatch.strokes[1].colour, JSON.stringify(hatch.strokes));
    // THE honesty assertion, and the one a well-meaning redesign breaks:
    // the mark must carry no hue. A tinted hatch is a colour claim for
    // exactly the species the engine said it could not compute one for.
    // Chroma in absolute channel terms, not saturation: --glass-depth is a
    // near-black ink with a faint blue cast (10,28,44 on the light bench),
    // which is numerically SATURATED and perceptually neutral. What must
    // never appear here is a real hue — a warning amber is 165 apart, a
    // danger red 135, and any tint borrowed from a species further still.
    const achromatic = (colour) => {
      const parts = (colour.match(/[\d.]+/g) ?? []).slice(0, 3).map(Number);
      return parts.length === 3 && Math.max(...parts) - Math.min(...parts) <= 45;
    };
    check("neither stroke carries a hue, so no colour is invented for the gap",
      hatch.strokes.every((stroke) => achromatic(stroke.colour)),
      JSON.stringify(hatch.strokes.map((stroke) => stroke.colour)));
    check("the hatch is faint enough to leave the computed colour legible under it",
      hatch.strokes.every((stroke) => stroke.opacity > 0 && stroke.opacity < 0.6),
      JSON.stringify(hatch.strokes.map((stroke) => stroke.opacity)));
    check("the hatch tile reads as a texture on the lone vessel, not one flat wash",
      hatch.tilePx >= 8 && hatch.strokePx >= 1.5,
      `${hatch.tilePx}px tile, ${hatch.strokePx}px stroke at ${hatch.vesselWidth}px wide`);
  }
  const hatchTokens = JSON.parse(await page.evaluate(`(() => {
    const root = document.documentElement;
    const previous = root.getAttribute('data-theme');
    const read = () => ['--glass-depth', '--glass-specular']
      .map((name) => getComputedStyle(root).getPropertyValue(name).trim());
    const light = read();
    root.setAttribute('data-theme', 'dark');
    const dark = read();
    root.setAttribute('data-theme', 'contrast');
    const contrast = read();
    if (previous === null) root.removeAttribute('data-theme'); else root.setAttribute('data-theme', previous);
    return JSON.stringify({ light, dark, contrast });
  })()`));
  check("every bench defines both hatch tokens, so the mark never goes missing",
    [hatchTokens.light, hatchTokens.dark, hatchTokens.contrast]
      .every((pair) => pair.length === 2 && pair.every((value) => value.length > 0)),
    JSON.stringify(hatchTokens));

  // The same vessel at the size a phone never leaves, and the size a
  // second vessel on the desktop bench falls back to. Measured here
  // rather than in the phone pass because here a vessel is provably on
  // the bench; a narrower viewport is the only difference.
  await viewport(390, 844);
  await settle();
  const smallGlass = JSON.parse(await glassAudit());
  check("the same vessel is still on the bench at 390 px", smallGlass.svg === true, JSON.stringify(smallGlass));
  await checkLegibility("phone");
  if (smallGlass.svg && glass.svg) {
    check("the narrow bench draws the vessel smaller, not the same size",
      smallGlass.width < glass.width, `${smallGlass.width}px vs ${glass.width}px`);
    check("and the small vessel is the same gradient-painted glass, not a flat block",
      smallGlass.painted === true && smallGlass.stops >= 9 && smallGlass.black === 0,
      JSON.stringify(smallGlass));
  }
  /* GUI-119, the harder half of the same question. The vessel here is at
   * the floor of `clamp(64px, …)` — the size a phone never leaves, and
   * the size a second vessel on the desktop bench falls back to. A hatch
   * that reads on the 257 px lone vessel and turns to flat grey here has
   * failed at exactly the size most learners see it. */
  const smallHatch = JSON.parse(await hatchAudit());
  check("the small vessel carries the same hatch definition", smallHatch.pattern === true,
    JSON.stringify(smallHatch));
  if (smallHatch.pattern && hatch.pattern) {
    check("the hatch is in viewBox units, so it shrinks with the vessel instead of re-tiling",
      smallHatch.tilePx < hatch.tilePx,
      `${smallHatch.tilePx}px at ${smallHatch.vesselWidth}px vs ${hatch.tilePx}px at ${hatch.vesselWidth}px`);
    // The floor. Below roughly four pixels of pitch the stripes fuse and
    // the mark stops being a hatch; below one pixel of stroke it stops
    // being visible at all.
    check("and it is still a hatch at the smallest size the bench ever draws",
      smallHatch.tilePx >= 4 && smallHatch.strokePx >= 0.9,
      `${smallHatch.tilePx}px tile, ${smallHatch.strokePx}px stroke at ${smallHatch.vesselWidth}px wide`);
  }
  await viewport(1440, 900);
  await settle();

  check("visible buttons have an accessible name", desktop.unnamed === 0, `${desktop.unnamed} unnamed`);
  check("the rendered page has no duplicate ids", desktop.duplicateIds.length === 0, desktop.duplicateIds.join(", "));

  // A collapsed side panel used to keep a 44 px column open to say nothing,
  // and then to keep the whole panel one hover away from covering the stage.
  // Collapsed now means gone: a floating chevron at the screen edge, the
  // stage taking the rest, and nothing that can reappear under the pointer.
  await page.evaluate(`(() => {
    document.querySelector('nav.shelf-pane .panel-collapse')?.click();
    document.querySelector('main > aside .panel-collapse')?.click();
  })()`);
  await new Promise((resolve) => setTimeout(resolve, 300));
  const collapsed = JSON.parse(await layoutAudit());
  check("a collapsed panel is a chevron at the edge, not a column",
    Boolean(collapsed.cabinet && collapsed.journal)
      && collapsed.cabinet.width <= 40 && collapsed.journal.width <= 40,
    `${Math.round(collapsed.cabinet?.width ?? -1)}px / ${Math.round(collapsed.journal?.width ?? -1)}px`);
  check("the bench stage takes the freed width",
    collapsed.bench.width > desktop.bench.width + 150,
    `${Math.round(desktop.bench.width)}px → ${Math.round(collapsed.bench.width)}px`);
  check("collapsing keeps every control named and the page unscrolled",
    collapsed.unnamed === 0 && collapsed.bodyOverflow <= 1, `${collapsed.unnamed} unnamed`);
  // The regression this replaces: the panel used to sit in the document,
  // invisible, and a hover or a stray focus put it back over the bench. It
  // must now be out of the layout entirely, and stay out when hovered and
  // when the chevron itself takes focus.
  const hidden = JSON.parse(await page.evaluate(`(() => {
    const measure = (paneSelector) => {
      const body = document.querySelector(paneSelector + ' .pane-body');
      if (!body) return { present: false, laidOut: false, shown: false };
      const style = getComputedStyle(body);
      const rect = body.getBoundingClientRect();
      return {
        present: true,
        laidOut: rect.width > 0 && rect.height > 0,
        shown: style.display !== "none" && style.visibility === "visible",
      };
    };
    const rail = document.querySelector('nav.shelf-pane button.pane-rail');
    rail?.focus();
    return JSON.stringify({
      rail: Boolean(rail),
      named: Boolean(rail?.getAttribute('aria-label')),
      expanded: rail?.getAttribute('aria-expanded'),
      focused: document.activeElement === rail,
      railWidth: rail?.getBoundingClientRect().width ?? 0,
      cabinet: measure('nav.shelf-pane'),
      journal: measure('main > aside'),
      focusables: [...document.querySelectorAll('nav.shelf-pane .pane-body button, main > aside .pane-body button')]
        .filter((button) => button.offsetParent).length,
    });
  })()`));
  check("the chevron is a named, focusable control", hidden.rail && hidden.named && hidden.focused);
  check("the chevron reports the panel as collapsed", hidden.expanded === "false", String(hidden.expanded));
  check("the chevron is a small floating button, not a full-height rail",
    hidden.railWidth > 0 && hidden.railWidth <= 40, `${Math.round(hidden.railWidth)}px`);
  check("a collapsed panel is absent from the layout",
    !hidden.cabinet.laidOut && !hidden.cabinet.shown && !hidden.journal.laidOut && !hidden.journal.shown,
    `cabinet ${JSON.stringify(hidden.cabinet)} journal ${JSON.stringify(hidden.journal)}`);
  check("a collapsed panel leaves nothing behind to focus", hidden.focusables === 0, `${hidden.focusables} controls`);
  await page.evaluate(`(() => {
    document.querySelector('nav.shelf-pane button.pane-rail')?.click();
    document.querySelector('main > aside button.pane-rail')?.click();
  })()`);
  await new Promise((resolve) => setTimeout(resolve, 300));
  const pinned = JSON.parse(await layoutAudit());
  check("pressing the chevron puts the panel back into the layout",
    pinned.cabinet.width > 100 && pinned.journal.width > 100,
    `${Math.round(pinned.cabinet.width)}px / ${Math.round(pinned.journal.width)}px`);
  check("the restored panel pushes the stage instead of covering it",
    pinned.cabinet.right <= pinned.bench.left + 1 && pinned.bench.right <= pinned.journal.left + 1,
    `${Math.round(pinned.cabinet.right)} | ${Math.round(pinned.bench.left)}-${Math.round(pinned.bench.right)} | ${Math.round(pinned.journal.left)}`);
  const restored = JSON.parse(await page.evaluate(`(() => {
    const body = document.querySelector('nav.shelf-pane .pane-body');
    return JSON.stringify({ width: body?.getBoundingClientRect().width ?? 0 });
  })()`));
  check("the restored panel renders its body again", restored.width > 120, `${Math.round(restored.width)}px`);

  check("the periodic table opens from the bench", await openPeriodicTable());
  await sweepLegibility("periodic table", "1440 px");
  const labTable = JSON.parse(await periodicAudit());
  check("the default table keeps Fe, Cu, and Zn", ["Fe", "Cu", "Zn"].every((symbol) => labTable.symbols.includes(symbol)));
  check("the default table omits hazardous and synthetic identities",
    ["Po", "At", "Fr", "Ra", "Og"].every((symbol) => !labTable.symbols.includes(symbol)));
  check("every element cell has an accessible name", labTable.unnamed === 0, `${labTable.unnamed} unnamed`);

  // "Nothing happens when I click a reagent in the periodic table." The
  // press did reach the engine, but the surface never came back to the
  // bench that had just changed, so the whole gesture looked ignored. The
  // only honest way to test that is to press it and see the bench move.
  const reagentPress = JSON.parse(await page.evaluate(`(async () => {
    const before = document.querySelectorAll('.feed > *').length;
    const cell = [...document.querySelectorAll('dialog.table-panel button.el')]
      .find((element) => !element.classList.contains('unsupported'));
    cell?.click();
    await new Promise((resolve) => setTimeout(resolve, 120));
    const chip = document.querySelector('dialog.table-panel button.add[data-key]');
    const key = chip?.getAttribute('data-key') ?? null;
    chip?.click();
    await new Promise((resolve) => setTimeout(resolve, 900));
    return JSON.stringify({
      element: Boolean(cell),
      chip: Boolean(chip),
      key,
      closed: !document.querySelector('dialog.table-panel'),
      grew: document.querySelectorAll('.feed > *').length > before,
    });
  })()`));
  check("picking an element offers its shelf reagents", reagentPress.element && reagentPress.chip);
  check("a periodic-table reagent carries the key the bench command needs",
    Boolean(reagentPress.key), String(reagentPress.key));
  check("pressing a periodic-table reagent closes the table and moves the bench",
    reagentPress.closed && reagentPress.grew,
    `closed ${reagentPress.closed}, journal grew ${reagentPress.grew}`);

  check("the periodic table reopens from the bench", await openPeriodicTable());
  await page.evaluate(`document.querySelector('dialog.table-panel button.mode')?.click()`);
  const fullTable = JSON.parse(await periodicAudit());
  check("the explicit full-table mode exposes all 118 identities", fullTable.options === 118, `${fullTable.options} cells`);
  await page.evaluate(`document.querySelector('dialog.table-panel button.icon-close')?.click()`);

  check("the provenance drawer opens from the bench", await openProvenance());
  const provenance = JSON.parse(await provenanceAudit());
  check("the desktop provenance drawer stays inside the viewport",
    provenance.viewportOverflow <= 1 && provenance.below <= 1,
    `${provenance.viewportOverflow}px right, ${provenance.below}px below`);
  check("the provenance drawer names itself and carries the shared close",
    provenance.titled && provenance.close);
  check("the provenance drawer says something even before anything is routed",
    provenance.said > 0, `${provenance.said} characters`);
  await page.evaluate(`document.querySelector('dialog.provenance-drawer button.icon-close')?.click()`);

  check("the equipment cupboard opens from the bench", await openCupboard());
  await sweepLegibility("equipment cupboard", "1440 px");
  const cupboard = JSON.parse(await cupboardAudit());
  // Five shelves since GUI-103: measure, heat & cool, prepare & convert,
  // contain & connect, separate. `drive` was folded into its neighbours and
  // the kits stopped being a shelf. A missing one means an entry lost its
  // group; a sixth means one was added without a decision.
  check("the cupboard groups its equipment on five shelves", cupboard.shelves === 5, `${cupboard.shelves} shelves`);
  check("every shelf says what lives on it", cupboard.unexplainedShelves === 0, `${cupboard.unexplainedShelves} unexplained`);
  // 12 instruments + 12 apparatus + 6 transfer verbs + burette, mixer,
  // column train and the reaction studio. The reaction studio is counted
  // whether or not this session offers one, so the denominator cannot move
  // mid-session; the kits are names for these and are not counted twice.
  check("the cupboard knows the whole catalogue", cupboard.catalogue === 34, `${cupboard.catalogue} tools`);
  check("the cupboard shows what this learner has", cupboard.items >= 12, `${cupboard.items} items`);
  check("every cupboard item is named", cupboard.unnamed === 0, `${cupboard.unnamed} unnamed`);
  check("every cupboard item can say what it models", cupboard.info === cupboard.items, `${cupboard.info} of ${cupboard.items}`);
  /* -- GUI-109 and GUI-110: the pictures, and the (i) ------------------
   *
   * The owner, on the cabinet: "most symbols are not even intuitive. we
   * should have much better icons/symbols/drawings of the devices", and
   * "the (i) buttons there should be more tiny and e.g. in upper right
   * corner of the drawings of the devices, not occupy that much room".
   *
   * The half of this that only a browser can answer is the geometry. A
   * missing drawing is not an error anywhere — ToolIcon renders nothing
   * for a name it has no path for — so an empty portrait reaches the shelf
   * silently; and the whole point of the corner (i) is that what you see
   * shrank while what you can hit did not, which is two rectangles and
   * cannot be asserted from markup.
   */
  check("every cupboard item is drawn or lettered, never blank",
    cupboard.blankPortraits === 0, `${cupboard.blankPortraits} empty portraits`);
  check("most cupboard items are a drawing rather than a character",
    cupboard.drawn > cupboard.lettered, `${cupboard.drawn} drawn, ${cupboard.lettered} lettered`);
  check("the (i) keeps a 44 px hit area after shrinking to a corner mark",
    cupboard.smallInfo === 0, `${cupboard.smallInfo} under the floor`);
  check("and does not buy that hit area out of the tool's own drawing",
    cupboard.infoOverDrawing === 0, `${cupboard.infoOverDrawing} overlapping`);
  check("nor out of the name it shares its plate with",
    cupboard.infoOverName === 0, `${cupboard.infoOverName} overlapping`);
  /* -- GUI-115: the device is the thing you see -------------------------
   *
   * "A real cupboard of devices, not a wall of text." The drawing was
   * 11.7% of its own tile and the rest was the name and the padding round
   * it, which is the same defect as a lone vessel drawn at 3.9% of the
   * bench: correct, and too small to be the picture. Each precondition is
   * its own check — a bare `false` three steps downstream is what cost
   * four debugging cycles here yesterday.
   */
  check("the cupboard tile is mostly the device, not mostly its name",
    cupboard.drawingShare >= 45,
    `${cupboard.drawingShare}% of the tile — ${cupboard.portrait} drawn on ${cupboard.tile}`);
  check("the drawing fills its compartment rather than floating in it",
    cupboard.looseDrawings === 0, `${cupboard.looseDrawings} drawings loose in their box`);
  check("no device is drawn too small to recognise",
    cupboard.smallDrawings === 0, `${cupboard.smallDrawings} under 72 px`);
  check("pH and Bq are lettered, and the letters grew with the compartment",
    cupboard.letterShare >= 25, `${cupboard.letterShare}% of the compartment`);
  check("every device on a shelf row stands on the same line",
    cupboard.unlevelRows === 0, `${cupboard.unlevelRows} rows with uneven feet`);
  // The press. A corner (i) that is drawn but cannot be reached — because
  // the tile's own button is painted over it, or because the 44 px square
  // is under the tile rather than above it — is exactly the defect
  // `svelte/server` tests cannot see: the markup is identical either way.
  // Aimed at the CORNER of the square, not its centre, because the centre
  // is the half that was never in doubt.
  const infoPress = JSON.parse(await page.evaluate(`(() => {
    window.__cabinetErrors = [];
    window.addEventListener("error", (event) => window.__cabinetErrors.push(String(event.message)));
    const slot = document.querySelector('dialog.cupboard .slot');
    const info = slot?.querySelector('button.info-toggle');
    if (!info) return JSON.stringify({ pressed: false });
    const box = info.getBoundingClientRect();
    const onTop = document.elementFromPoint(box.right - 6, box.top + 6);
    info.click();
    return JSON.stringify({
      pressed: true,
      // What a finger landing in that corner actually hits.
      hitsTheToggle: Boolean(onTop && onTop.closest('button.info-toggle')),
    });
  })()`));
  await settle();
  const infoOpened = JSON.parse(await page.evaluate(`(() => {
    const slot = document.querySelector('dialog.cupboard .slot');
    const info = slot?.querySelector('button.info-toggle');
    return JSON.stringify({
      expanded: info?.getAttribute('aria-expanded'),
      panel: Boolean(document.querySelector('dialog.cupboard .slot-info')),
      errors: window.__cabinetErrors,
    });
  })()`));
  check("the corner of the (i) square is the (i), not the tile under it",
    infoPress.pressed && infoPress.hitsTheToggle, JSON.stringify(infoPress));
  check("pressing the corner (i) opens the tool's explanation",
    infoOpened.expanded === "true" && infoOpened.panel, JSON.stringify(infoOpened));
  check("and the cabinet throws nothing on the way",
    infoOpened.errors.length === 0, infoOpened.errors.join(" | "));
  await page.evaluate(`document.querySelector('dialog.cupboard .slot button.info-toggle')?.click()`);
  await settle();
  // The tally is printed only while it carries information. In Sandbox
  // nothing is locked, so a fraction there would read "34/34".
  check("the cupboard shows its tally only while something is locked",
        (cupboard.locked > 0) === (cupboard.tally === 1),
        `${cupboard.locked} locked, tally ${cupboard.tally}`);
  check("the cupboard opens under laboratory names", cupboard.kitNames === 0, `${cupboard.kitNames} kit names`);
  // GUI-111. The owner: "it makes no sense that '◆Experimentierkästen'
  // changes a little bit like Chromatograph => Papierchromatograph.
  // probably just remove that button (while of course keeping all
  // features)." The button is gone; the two checks below are the "keeping
  // all features" half, and they are the reason this is not just a
  // deletion.
  check("the cupboard offers no kits chip to switch vocabularies with",
        cupboard.setsChip === 0, `${cupboard.setsChip} chips`);
  // The English source name, so this check does not depend on which
  // laboratory the run happened to restore and therefore which locale the
  // app booted in. GUI-111 put both vocabularies in the haystack in both
  // languages for exactly this reason.
  const byKitName = await filterCupboard("candle and wick");
  check("a kit name still finds the tool it named", byKitName.length > 0,
        byKitName.join(", ") || "nothing matched the kit name");
  const byToolName = await filterCupboard("Chromatograph");
  check("and the laboratory name still finds it too", byToolName.length > 0,
        byToolName.join(", ") || "nothing matched the tool name");
  await filterCupboard("");
  await page.evaluate(`document.querySelector('dialog.cupboard button.icon-close')?.click()`);

  // The concept map at the three widths it is actually read at. The dialog
  // is a fixed overlay, so the viewport moves under one open panel rather
  // than reloading the app three times — which is also the harder test:
  // the layout has to survive the change, not merely be born into it.
  if (await openConceptMap()) {
    const concept = await pickBusiestConcept();
    const wide = JSON.parse(await conceptMapAudit());
    check("the concept map lists at least three activities for a busy concept",
      wide.items >= 3, `${concept}: ${wide.items} links`);
    check("the desktop concept map gives the activities a column of their own",
      wide.compact === false && wide.teachWidth >= 320, `${wide.teachWidth}px`);
    check("the desktop concept map keeps its last activity on screen",
      wide.panelOutside <= 1 && wide.tailOutside <= 1,
      `${wide.panelOutside}px panel, ${wide.tailOutside}px tail`);
    check("the concept map header stays fixed with its close",
      wide.close === true && wide.headerOutside <= 1, `${wide.headerOutside}px`);
    // Sandbox is the laboratory this audit stands in, and it gates nothing.
    check("Sandbox marks no experiment locked in the concept map",
      wide.lockedBadges === 0, `${wide.lockedBadges} locked badges`);

    // A resize is announced, not applied: the browser reflows and the shell
    // re-renders on later frames, so measuring in the same breath measures
    // the width that has just gone.
    await viewport(768, 900);
    await settle();
    const tablet = JSON.parse(await conceptMapAudit());
    check("the 768 px concept map keeps the activities beside the graph",
      tablet.compact === false && tablet.teachWidth >= 320, `${tablet.teachWidth}px`);
    check("the 768 px concept map keeps its last activity on screen",
      tablet.panelOutside <= 1 && tablet.tailOutside <= 1,
      `${tablet.panelOutside}px panel, ${tablet.tailOutside}px tail`);
    check("Sandbox marks no experiment locked at 768 px", tablet.lockedBadges === 0,
      `${tablet.lockedBadges} locked badges`);

    await viewport(390, 844);
    await settle();
    const phone = JSON.parse(await conceptMapAudit());
    check("the 390 px concept map collapses the graph to a list",
      phone.compact === true && phone.items >= 3, `${phone.items} links`);
    check("the 390 px concept map keeps its last activity on screen",
      phone.panelOutside <= 1 && phone.tailOutside <= 1,
      `${phone.panelOutside}px panel, ${phone.tailOutside}px tail`);
    check("Sandbox marks no experiment locked at 390 px", phone.lockedBadges === 0,
      `${phone.lockedBadges} locked badges`);

    await viewport(1440, 900);
    await page.evaluate(`document.querySelector('dialog.map button.icon-close')?.click()`);
  } else {
    check("the concept map opens from the utilities drawer", false, "no dialog.map");
  }

  const dockTargets = JSON.parse(await page.evaluate(`JSON.stringify(
    [...document.querySelectorAll('.actions button')].filter((button) => button.offsetParent)
      .map((button) => ({ name: button.textContent.trim(), width: button.getBoundingClientRect().width, height: button.getBoundingClientRect().height }))
  )`));
  const smallDockTargets = dockTargets.filter((target) => target.width < 48 || target.height < 48);
  check("primary vessel actions have 48 px targets", smallDockTargets.length === 0,
    smallDockTargets.map((target) => `${target.name}:${target.width}×${target.height}`).join(", "));

  // Opened last of the desktop checks: the inspector's own gas-test row is
  // also `.actions`, and mounting it would put four small buttons into the
  // dock's 48 px measurement above.
  check("the MESSEN strip opens with the measurement tools", await openStrip());
  const strip = JSON.parse(await stripAudit());
  check("the quick strip holds four instruments and the cupboard door",
        strip.instruments > 0 && strip.instruments <= 4 && strip.doors === 1,
        `${strip.instruments} instruments, ${strip.doors} doors`);
  check("the quick strip never repeats the dock's three readings", strip.repeated === 0,
        `${strip.repeated} repeated`);

  await page.evaluate(`localStorage.setItem("kerotakis.locale", "de")`);
  await page.goto(`${origin}/app/`);
  await openBench();
  const german = JSON.parse(await layoutAudit());
  check("German desktop copy does not widen the page", german.bodyOverflow <= 1, `${german.bodyOverflow}px`);
  await waitFor(page, `[...document.querySelectorAll('nav.shelf-pane .name')].some((item) => item.offsetParent)`, { timeout: 60000 });
  await settle();
  const germanFilters = JSON.parse(await shelfFilterAudit());
  check("the German phase chips stand clear of the bottles",
    germanFilters.present && germanFilters.overlaps.length === 0,
    germanFilters.overlaps.join(", ") || `${germanFilters.chips} chips`);
  check("the German phase chips are drawn whole, not clipped by their rail",
    germanFilters.clipped?.length === 0, `${(germanFilters.clipped ?? []).join(", ")} in a ${germanFilters.railHeight}px rail`);
  check("the German phase chips keep 44 px touch targets",
    germanFilters.small?.length === 0, (germanFilters.small ?? []).join(", "));
  // Sandbox is the laboratory this audit stands in, and it gates nothing —
  // not the codex badge, not the concept map, and not the shelf.
  check("a shelf row opens its amount form", await openFirstShelfRow());
  await settle();
  const germanGate = JSON.parse(await shelfGateAudit());
  check("Sandbox locks no material on the shelf",
    germanGate.present && germanGate.rows > 0 && germanGate.locked === 0,
    `${germanGate.locked} of ${germanGate.rows} locked`);
  // The opened form proves the audit looked at an expanded row rather than
  // at a shelf that never answered the click — the note and the form are
  // the two arms of the same branch, so one of them is always rendered.
  check("Sandbox explains no material away with a milestone",
    germanGate.opened === 1 && (germanGate.notes ?? []).length === 0,
    (germanGate.notes ?? []).join(" | ") || `${germanGate.opened} open row(s)`);

  await viewport(390, 844);
  await page.goto(`${origin}/app/`);
  await openBench();
  const mobile = JSON.parse(await layoutAudit());
  check("phone layout has no page-level horizontal overflow", mobile.bodyOverflow <= 1, `${mobile.bodyOverflow}px`);

  const tabs = JSON.parse(await mobileTabs());
  check("phone navigation exposes three tabs", tabs.length === 3, `${tabs.length} tabs`);
  check("phone tabs meet the 44 px touch minimum", tabs.every((tab) => tab.width >= 44 && tab.height >= 44));
  const phoneShelf = await chooseMobilePane(1);
  await waitFor(page, `[...document.querySelectorAll('nav.shelf-pane .name')].some((item) => item.offsetParent)`, { timeout: 60000 });
  await settle();
  const phoneFilters = JSON.parse(await shelfFilterAudit());
  // 390 px is where the owner read it: the narrower the pane, the more of
  // the column the list claims and the less of it the rail was left.
  check("the 390 px phase chips stand clear of the bottles",
    phoneFilters.present && phoneFilters.overlaps.length === 0,
    phoneFilters.overlaps.join(", ") || `${phoneFilters.chips} chips`);
  check("the 390 px phase chips are drawn whole, not clipped by their rail",
    phoneFilters.clipped?.length === 0, `${(phoneFilters.clipped ?? []).join(", ")} in a ${phoneFilters.railHeight}px rail`);
  check("the 390 px phase chips keep 44 px touch targets",
    phoneFilters.small?.length === 0, (phoneFilters.small ?? []).join(", "));
  check("the 390 px cabinet stays inside the page", phoneShelf.bodyOverflow <= 1, `${phoneShelf.bodyOverflow}px`);
  await chooseMobilePane(0);
  check("the periodic table opens on a phone", await openPeriodicTable());
  const phoneTable = JSON.parse(await periodicAudit());
  check("the phone periodic table stays inside the viewport", phoneTable.viewportOverflow <= 1, `${phoneTable.viewportOverflow}px`);
  await page.evaluate(`document.querySelector('dialog.table-panel button.icon-close')?.click()`);
  check("the equipment cupboard opens on a phone", await openCupboard());
  const phoneCupboard = JSON.parse(await cupboardAudit());
  check("the phone cupboard stays inside the viewport", phoneCupboard.viewportOverflow <= 1, `${phoneCupboard.viewportOverflow}px`);
  // Two wide compartments rather than three narrow ones: the device is
  // actually BIGGER on a phone than on the desktop grid, which is the
  // right way round for the surface with the least room for prose.
  check("the phone cupboard tile is mostly the device, not mostly its name",
    phoneCupboard.drawingShare >= 45,
    `${phoneCupboard.drawingShare}% of the tile — ${phoneCupboard.portrait} drawn on ${phoneCupboard.tile}`);
  await page.evaluate(`document.querySelector('dialog.cupboard button.icon-close')?.click()`);

  check("the provenance drawer opens on a phone", await openProvenance());
  const phoneProvenance = JSON.parse(await provenanceAudit());
  // A right-anchored drawer is the shape that hangs off the edge when it is
  // sized in rem and the phone is narrower than the rem figure. Full-bleed
  // below 30rem is what keeps this at zero.
  check("the phone provenance drawer stays inside the viewport",
    phoneProvenance.viewportOverflow <= 1 && phoneProvenance.below <= 1,
    `${phoneProvenance.viewportOverflow}px right, ${phoneProvenance.below}px below`);
  const phoneLayout = JSON.parse(await layoutAudit());
  check("the open provenance drawer does not widen the phone page",
    phoneLayout.bodyOverflow <= 1, `${phoneLayout.bodyOverflow}px`);
  await page.evaluate(`document.querySelector('dialog.provenance-drawer button.icon-close')?.click()`);

  // The workstation, on a phone. It is deployed from the vessel dock rather
  // than the cupboard because the dock is the surface a learner reaches it
  // from, and `data-action` is a wire key, not a translated label.
  if (await openApparatus("heat")) {
    const strip = JSON.parse(await apparatusAudit());
    check("the workstation strip opens over the stage on a phone", strip.present === true);
    check("the workstation strip stays inside the viewport at 390 px",
          strip.viewportOverflow <= 1 && strip.below <= 1,
          `${strip.viewportOverflow}px right, ${strip.below}px below`);
    // One row of chrome, and the sentence behind the (i). A strip taller
    // than half the screen is the three-column panel again.
    check("the workstation strip leaves the stage visible", strip.height <= 844 * 0.62, `${Math.round(strip.height)}px`);
    check("the workstation strip carries its name, its (i), its run and its close",
          strip.strip && strip.info && strip.run && strip.close);
    await page.evaluate(`document.querySelector('section.apparatus button.icon-close')?.click()`);
  } else {
    check("the workstation strip opens over the stage on a phone", false, "no section.apparatus");
  }

  // The pour chooser, on the same phone. `.pour` sets the source to the
  // selected vessel, so the chooser opens anchored rather than waiting.
  await page.evaluate(`document.querySelector('.actions button.pour')?.click()`);
  if (await waitFor(page, `document.querySelector('.pour-overlay')`, { timeout: 20000 })) {
    const pour = JSON.parse(await pourAudit());
    check("the pour chooser opens on the stage, not above it", pour.onStage === true && pour.banner === false);
    check("the pour chooser offers the four fractions", pour.fractions === 4, `${pour.fractions} chips`);
    await page.evaluate(`document.querySelector('.pour-overlay .cancel')?.click()`);
  } else {
    check("the pour chooser opens on the stage, not above it", false, "no .pour-overlay");
  }

  // The MESSEN strip at the width the owner reported it at. Boxes are only
  // boxes once the row is laid out, so the wait is for a VISIBLE button
  // rather than for one in the document.
  if (await openStrip()
      && await waitFor(page, `Boolean(document.querySelector('.instrument-tray button')?.offsetParent)`, { timeout: 10000 })) {
    const tray = JSON.parse(await trayAudit());
    check("the MESSEN strip is one row of separate buttons at 390 px",
      tray.present && tray.buttons >= 2 && tray.overlaps.length === 0,
      tray.overlaps.join(", ") || `${tray.buttons} buttons`);
    check("every MESSEN button keeps a 44 px touch target at 390 px",
      tray.small.length === 0, tray.small.join(", "));
  } else {
    check("the MESSEN strip is one row of separate buttons at 390 px", false, "no .instrument-tray");
  }

  // 320 CSS pixels remains a real supported width: compact phones, split
  // views and a 640px browser at 200% zoom all reach it. Audit every pane,
  // because the inactive drawers are deliberately absent from layout.
  await viewport(320, 700);
  await page.goto(`${origin}/app/`);
  await openBench();
  const narrowTabs = JSON.parse(await mobileTabs());
  check("320 px navigation exposes all three destinations", narrowTabs.length === 3,
    narrowTabs.map((tab) => tab.name).join(", "));
  check("320 px tabs retain 44 px touch targets", narrowTabs.every((tab) => tab.width >= 44 && tab.height >= 44));
  const narrowBench = await chooseMobilePane(0);
  // GUI-114 at the width that breaks layouts. The bench pane scrolls
  // sideways here (the work surface has a 42 rem minimum), so the counter
  // has to be as wide as the surface it belongs to, not as wide as the
  // viewport — otherwise a vessel scrolled into view stands on nothing.
  const narrowStood = await ensureGlassware();
  await settle();
  const narrowTop = JSON.parse(await benchSurfaceAudit());
  check("320 px bench pane is on screen with a scene on it",
    narrowStood && narrowTop.paneShown === true && narrowTop.scene === true,
    JSON.stringify({ waited: narrowStood, paneShown: narrowTop.paneShown, scene: narrowTop.scene }));
  check("320 px bench still draws its work surface",
    narrowTop.surface && narrowTop.deck, JSON.stringify({ surface: narrowTop.surface, deck: narrowTop.deck }));
  check("320 px counter runs the whole width the vessels are placed across",
    narrowTop.full === true, JSON.stringify({ full: narrowTop.full }));
  check("320 px vessels rest on the work surface",
    (narrowTop.floating ?? []).length === 0 && (narrowTop.stood ?? []).length > 0,
    JSON.stringify(narrowTop.stood ?? []));
  /* GUI-122 at the tightest surface in the product. This reading is
   * UNZOOMED — `#ux-text-zoom` is injected hundreds of lines below — and
   * 320x700 is the one place where the pane's column may legitimately be
   * taller than the pane even at a 16 px root. The rule is the same one
   * the zoomed checks assert: whatever the column does, the vessel is on
   * screen before the reader has scrolled anything. */
  const benchScrolls320 = JSON.parse(await benchScrollAudit("320 px"));
  check("320 px bench pane is measurable with a vessel in it",
    benchScrolls320.present && benchScrolls320.hasStage && benchScrolls320.hasVessel,
    JSON.stringify(benchScrolls320));
  check("320 px bench pane scrolls what does not fit rather than clipping it",
    benchScrolls320.overflowY === "auto",
    `overflow-y: ${benchScrolls320.overflowY}, ${benchScrolls320.overflow}px over`);
  check("320 px bench shows the whole vessel before anything is scrolled",
    (benchScrolls320.atTop.vessel?.visible ?? 0) > 0
      && (benchScrolls320.atTop.stage?.visible ?? 0) > 0,
    JSON.stringify({ vessel: benchScrolls320.atTop.vessel, stage: benchScrolls320.atTop.stage }));
  await sweepLegibility("bench", "320 px");
  /* GUI-115 at 320 px, where the cupboard goes full-screen. The tile's
   * own 7.6rem minimum is what fixes the column count here — the phone
   * override that used to set it is gone — so this is the check that
   * notices if that minimum ever stops yielding two columns: three would
   * leave the name plate about 30 px of text beside its 44 px corner. */
  check("the equipment cupboard opens at 320 px", await openCupboard());
  await sweepLegibility("equipment cupboard", "320 px");
  const narrowCupboard = JSON.parse(await cupboardAudit());
  check("320 px cupboard stays inside the viewport",
    narrowCupboard.viewportOverflow <= 1, `${narrowCupboard.viewportOverflow}px`);
  check("320 px cupboard tile is mostly the device, not mostly its name",
    narrowCupboard.drawingShare >= 45,
    `${narrowCupboard.drawingShare}% of the tile — ${narrowCupboard.portrait} drawn on ${narrowCupboard.tile}`);
  check("320 px devices are still drawn large enough to recognise",
    narrowCupboard.smallDrawings === 0, `${narrowCupboard.smallDrawings} under 72 px`);
  check("320 px (i) keeps its 44 px hit area without taking the drawing",
    narrowCupboard.smallInfo === 0 && narrowCupboard.infoOverDrawing === 0,
    `${narrowCupboard.smallInfo} under the floor, ${narrowCupboard.infoOverDrawing} overlapping`);
  await page.evaluate(`document.querySelector('dialog.cupboard button.icon-close')?.click()`);
  await settle();
  const narrowShelf = await chooseMobilePane(1);
  // The shelf is where the longest words in the product live:
  // "Wasserstoffperoxid" is wider than a 320px phone, and a name that
  // cannot break forces the pane wider than the page. Measured per name
  // rather than through the page's own overflow, because a shelf row that
  // clips its own text passes a page-level check while still hiding the
  // one word the reader needs.
  const shelfNamed = await waitFor(page,
    `[...document.querySelectorAll('nav.shelf-pane .name')].some((item) => item.offsetParent)`,
    { timeout: 60000 });
  check("320 px cabinet lists its substances", shelfNamed === true);
  const overflowingNames = JSON.parse(await page.evaluate(`JSON.stringify(
    [...document.querySelectorAll('nav.shelf-pane .name')].filter((item) => item.offsetParent)
      .filter((item) => item.scrollWidth - item.clientWidth > 1)
      .map((item) => item.textContent.trim()).slice(0, 6)
  )`));
  check("320 px substance names wrap instead of overflowing their row",
        overflowingNames.length === 0, overflowingNames.join(", "));
  // The cabinet's two filter groups share one rail. Two stacked rows of
  // chrome above the bottles is what this replaced, so the assertion is
  // about rows: the rail scrolls sideways rather than growing downwards,
  // and the chips stay big enough to hit at the width that forces it.
  const rail = JSON.parse(await page.evaluate(`(() => {
    const rail = document.querySelector('nav.shelf-pane .cabinet-rail');
    const chips = [...(rail?.querySelectorAll('button') ?? [])].filter((chip) => chip.offsetParent);
    const rows = new Set(chips.map((chip) => Math.round(chip.getBoundingClientRect().top)));
    return JSON.stringify({
      present: Boolean(rail),
      chips: chips.length,
      rows: rows.size,
      touchable: chips.every((chip) => chip.getBoundingClientRect().height >= 44),
      scrolls: rail ? getComputedStyle(rail).overflowX !== "visible" : false,
    });
  })()`));
  check("320 px cabinet filters share one row", rail.present && rail.chips >= 2 && rail.rows === 1,
        `${rail.chips} chips on ${rail.rows} row(s)`);
  check("320 px cabinet filters scroll rather than wrap", rail.scrolls);
  check("320 px cabinet filter chips keep 44 px touch targets", rail.touchable);
  const narrowFilters = JSON.parse(await shelfFilterAudit());
  check("320 px phase chips share one row and stand clear of the bottles",
    narrowFilters.present && narrowFilters.rows === 1 && narrowFilters.overlaps.length === 0,
    narrowFilters.overlaps.join(", ") || `${narrowFilters.chips} chips on ${narrowFilters.rows} row(s)`);
  check("320 px phase chips are drawn whole, not clipped by their rail",
    narrowFilters.clipped?.length === 0, `${(narrowFilters.clipped ?? []).join(", ")} in a ${narrowFilters.railHeight}px rail`);
  check("320 px phase chips keep 44 px touch targets",
    narrowFilters.small?.length === 0, (narrowFilters.small ?? []).join(", "));
  check("the amount form is open where the sweep can read its field (320 px)",
    await openAmountForm());
  await sweepLegibility("cabinet", "320 px");
  const narrowJournal = await chooseMobilePane(2);
  check("320 px workspace stays inside the page", narrowBench.bodyOverflow <= 1 && Boolean(narrowBench.bench), `${narrowBench.bodyOverflow}px`);
  check("320 px cabinet stays inside the page", narrowShelf.bodyOverflow <= 1 && Boolean(narrowShelf.cabinet), `${narrowShelf.bodyOverflow}px`);
  check("320 px journal stays inside the page", narrowJournal.bodyOverflow <= 1 && Boolean(narrowJournal.journal), `${narrowJournal.bodyOverflow}px`);
  await sweepLegibility("journal", "320 px");

  /* -- GUI-107: the journal's chrome is ONE row, and it still works -------
   *
   * The owner: "the '≡ / >_ / ›' in Laborbuch can we move up into the top
   * '≡ Laborbuch 2 ›' row to save screenspace". The pane heading and the
   * feed's own control row are one row now, which moved the view toggle
   * and the note chevron into a different component from the state they
   * drive — a `$bindable` prop away from the log they switch.
   *
   * That is exactly the shape of defect the unit tests cannot see: every
   * component test in `web/app` renders through `svelte/server`, which
   * produces markup and never fires a handler, so a binding that does not
   * reach the feed passes the whole suite. So the assertion here is a
   * PRESS — and it is made at 320 px, the width where a row that did not
   * really fold would wrap and give itself away.
   */
  const journalChrome = JSON.parse(await page.evaluate(`(() => {
    window.__journalErrors = [];
    window.addEventListener("error", (event) => window.__journalErrors.push(String(event.message)));
    const pane = document.querySelector('main > aside');
    if (!pane) return JSON.stringify({ present: false });
    const rows = [...pane.querySelectorAll('.pane-heading')];
    const feed = pane.querySelector('.feed');
    // Controls are found by ROLE and class, never by their visible text: the
    // glyphs are a design choice and the labels are translated, and #674
    // is the standing lesson about matching a control on a substring of
    // what it happens to render today.
    const controls = [...pane.querySelectorAll('.pane-heading button')].filter((item) => item.offsetParent);
    const tops = new Set(controls.map((item) => Math.round(item.getBoundingClientRect().top)));
    return JSON.stringify({
      present: true,
      headings: rows.length,
      // Everything that is chrome must be in the heading; the feed keeps
      // the log and the composer form and nothing else.
      strayChrome: feed ? feed.querySelectorAll('.journal-view, .composer-toggle').length : 1,
      controls: controls.length,
      unnamed: controls.filter((item) => !(item.getAttribute('aria-label') || '').trim()).length,
      rows: tops.size,
      // A hit target is the whole heading row's height for these: they are
      // 32 px of paint inside a 44 px row.
      short: controls.filter((item) => item.getBoundingClientRect().height < 24).length,
      paneOverflow: pane.scrollWidth - pane.clientWidth,
    });
  })()`));
  check("320 px journal draws one row of chrome, not two",
    journalChrome.present && journalChrome.headings === 1 && journalChrome.strayChrome === 0,
    JSON.stringify(journalChrome));
  check("320 px journal keeps its controls on that one row",
    journalChrome.rows === 1 && journalChrome.controls >= 3,
    `${journalChrome.controls} controls on ${journalChrome.rows} row(s)`);
  check("320 px journal chrome is named and not squeezed flat",
    journalChrome.unnamed === 0 && journalChrome.short === 0,
    `${journalChrome.unnamed} unnamed, ${journalChrome.short} under 24px`);
  check("320 px journal does not scroll sideways", journalChrome.paneOverflow <= 1,
    `${journalChrome.paneOverflow}px`);

  // The press. `aria-pressed` on the pair is the journal's own answer to
  // "which view am I in", so a toggle that did not reach the feed leaves it
  // unchanged — which is the failure this check exists for.
  const traceToggle = JSON.parse(await page.evaluate(`(() => {
    const group = document.querySelector('main > aside .pane-heading .journal-view');
    const buttons = [...(group?.querySelectorAll('button') ?? [])];
    const before = buttons.map((item) => item.getAttribute('aria-pressed')).join(",");
    buttons[1]?.click();
    return JSON.stringify({ buttons: buttons.length, before });
  })()`));
  await settle();
  const traced = JSON.parse(await page.evaluate(`(() => {
    const group = document.querySelector('main > aside .pane-heading .journal-view');
    const buttons = [...(group?.querySelectorAll('button') ?? [])];
    return JSON.stringify({
      after: buttons.map((item) => item.getAttribute('aria-pressed')).join(","),
      errors: window.__journalErrors,
    });
  })()`));
  check("the trace toggle in the heading reaches the log below it",
    traceToggle.buttons === 2 && traceToggle.before === "true,false" && traced.after === "false,true",
    JSON.stringify({ ...traceToggle, ...traced }));

  // The composer chevron is the other half of the same binding: the button
  // is in the heading, the textarea is in the feed.
  const composer = JSON.parse(await page.evaluate(`(() => {
    const chevron = document.querySelector('main > aside .pane-heading button.composer-toggle');
    chevron?.click();
    return JSON.stringify({ chevron: Boolean(chevron) });
  })()`));
  await settle();
  const composed = JSON.parse(await page.evaluate(`(() => JSON.stringify({
    form: Boolean(document.querySelector('main > aside .feed #journal-note-composer textarea')),
    expanded: document.querySelector('main > aside .pane-heading button.composer-toggle')
      ?.getAttribute('aria-expanded'),
    errors: window.__journalErrors,
  }))()`));
  check("the note chevron in the heading opens the composer in the feed",
    composer.chevron && composed.form && composed.expanded === "true",
    JSON.stringify({ ...composer, ...composed }));
  check("and the journal's folded chrome throws nothing on the way",
    composed.errors.length === 0, composed.errors.join(" | "));
  // Leave the journal as it was found, so the checks after this one do not
  // inherit an open composer or the trace view.
  await page.evaluate(`(() => {
    document.querySelector('main > aside .pane-heading button.composer-toggle')?.click();
    document.querySelector('main > aside .pane-heading .journal-view button')?.click();
  })()`);
  await settle();

  // Text-only zoom is more demanding than page zoom: the viewport does not
  // shrink, but inherited type and rem-sized controls double. This catches
  // rigid chrome that a narrow-viewport test alone cannot see.
  await viewport(1440, 900);
  // The console is opt-in, so the sections below that drive it turn it on
  // the way a reader does — from the utilities menu, remembered on reload.
  await page.evaluate(`localStorage.setItem("kerotakis.console.v1", "shown")`);
  await page.goto(`${origin}/app/`);
  await openBench();
  check("the command line comes back when it is asked for",
    Boolean(await page.evaluate(`Boolean(document.querySelector('form.bar input'))`)));

  /* -- GUI-112: the prompt bar's completions ---------------------------
   *
   * The owner: "we should optionally have in GUI also the prompt bar for
   * fast text entry. it should have auto-complete (suggestions from
   * available commands, parts, chemicals, etc, relative to context
   * insofar as possible)."
   *
   * `completions.test.ts` owns the model — which inventory belongs at
   * which position, and where the answer came from. What it cannot own is
   * any of this: `svelte/server` renders the bar and fires no handler, so
   * a popup wired to nothing would pass every unit test in web/app. The
   * combobox is therefore driven here, with real keys, in German.
   */
  console.log("");
  const barReady = await waitFor(page, `!document.querySelector('form.bar input')?.disabled`, { timeout: 60000 });
  check("the command bar is ready to take a line", barReady === true);

  /** Type into the real input the way a keyboard does, character by
   * character, so every keystroke goes through the component's own
   * handler rather than one assignment it might not be listening to. */
  /**
   * Let Svelte's effects run before anything is read back.
   *
   * Two animation frames: the first is the one the update is scheduled
   * into, the second is after it has painted. Without this, a read taken
   * immediately after an input event can see the list the popup held
   * BEFORE the keystroke — a stale value that is indistinguishable from
   * a filter that did not work.
   */
  const flush = () => page.evaluate(
    `new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve("flushed"))))`);
  const typeText = (value) => page.evaluate(`(() => {
    const input = document.querySelector('form.bar input');
    if (!input) return "no bar";
    input.focus();
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
    setter.call(input, ${JSON.stringify(value)});
    input.setSelectionRange(input.value.length, input.value.length);
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return "typed";
  })()`);
  const typeLine = async (value) => {
    const typed = await typeText(value);
    await flush();
    return typed;
  };
  const pressKey = (key) => page.evaluate(`(() => {
    const input = document.querySelector('form.bar input');
    input?.dispatchEvent(new KeyboardEvent("keydown", { key: ${JSON.stringify(key)}, bubbles: true, cancelable: true }));
    return "pressed";
  })()`);
  const press = async (key) => {
    const pressed = await pressKey(key);
    await flush();
    return pressed;
  };
  const popup = () => page.evaluate(`(() => {
    const input = document.querySelector('form.bar input');
    const list = document.querySelector('ul.completions[role="listbox"]');
    const options = [...(list?.querySelectorAll('li[role="option"]') ?? [])];
    const activeId = input?.getAttribute('aria-activedescendant') ?? "";
    return JSON.stringify({
      expanded: input?.getAttribute('aria-expanded') ?? "",
      line: input?.value ?? "",
      count: options.length,
      // The label and the hint are separate elements; matching the row's
      // whole text would conflate the word the bar INSERTS with the
      // example beside it, and the two are deliberately different.
      labels: options.map((option) => option.querySelector('.label')?.textContent.trim() ?? ""),
      hints: options.map((option) => option.querySelector('.hint')?.textContent.trim() ?? ""),
      activeId,
      // The active option must be an element that EXISTS: an
      // aria-activedescendant pointing nowhere is how a combobox goes
      // silent for the only readers it was built for.
      activeResolves: Boolean(activeId && document.getElementById(activeId)),
      selected: options.filter((option) => option.getAttribute('aria-selected') === "true").length,
      // 44 px, the floor this file audits everywhere else.
      small: options.filter((option) => option.getBoundingClientRect().height < 44).length,
      // An option may not contain interactive content: keyboard focus
      // stays in the input and the active-descendant attribute moves
      // instead, so a button in here would be a second tab stop the
      // combobox pattern does not have. (No backticks in this comment —
      // the whole function is a template literal.)
      interactiveChildren: options.filter((option) => option.querySelector('button, a, input')).length,
    });
  })()`);

  await page.evaluate(`window.__uxErrors = [];`);
  await typeLine("");

  /**
   * Focus, and keep focusing until the verbs are there.
   *
   * NOT a fixed pause. The verb inventory arrives from the engine
   * asynchronously — `loadGrammar()` is a round trip made after the app
   * boots — so an empty popup 300 ms after a reload is a bar that has
   * not been told the verbs yet, not a broken popup. A `settle()` here
   * measured the race and reported `count:0` while the same popup, read
   * a second later, held all eight. The condition each check needs is
   * the condition it waits on.
   */
  const offered = await waitFor(page, `(() => {
    const field = document.querySelector('form.bar input');
    if (!field || field.disabled) return false;
    field.focus();
    return field.getAttribute('aria-expanded') === "true"
      && document.querySelectorAll('ul.completions li[role="option"]').length > 0;
  })()`, { timeout: 60000 });
  const onFocus = JSON.parse(await popup());
  check("focusing the empty bar offers the grammar's verbs",
    offered === true && onFocus.expanded === "true" && onFocus.count > 0,
    JSON.stringify({ ...onFocus, hints: undefined }));
  check("every suggestion clears the 44 px touch floor", onFocus.small === 0, `${onFocus.small} too small`);
  check("and no suggestion hides a second tab stop inside itself",
    onFocus.interactiveChildren === 0, `${onFocus.interactiveChildren} with interactive children`);
  // The verbs are offered in the reader's language because the ENGINE
  // spelled them: each hint is that verb's own example line, and the word
  // the bar would insert is that line's first word. Nothing in the app
  // holds a list of German verbs — this is the assertion that says so.
  const localised = onFocus.labels.filter((label, index) => onFocus.hints[index]?.split(" ")[0] === label);
  check("each verb offered is the first word of the engine's own example line",
    onFocus.count > 0 && localised.length === onFocus.count,
    JSON.stringify({ labels: onFocus.labels, hints: onFocus.hints }));

  // The popup opens on the first option, so "an arrow moved something"
  // is the descendant becoming the SECOND — waited on, not slept on.
  await press("ArrowDown");
  await waitFor(page,
    `document.querySelector('form.bar input')?.getAttribute('aria-activedescendant') === "kero-completions-1"`,
    { timeout: 20000 });
  const moved = JSON.parse(await popup());
  check("arrow keys move an active option a screen reader can resolve",
    moved.activeResolves && moved.selected === 1 && /-1$/.test(moved.activeId),
    JSON.stringify({ activeId: moved.activeId, selected: moved.selected }));

  await press("Escape");
  await waitFor(page,
    `document.querySelector('form.bar input')?.getAttribute('aria-expanded') === "false"`,
    { timeout: 20000 });
  const escaped = JSON.parse(await popup());
  check("Escape closes the popup without clearing the line",
    escaped.expanded === "false" && escaped.count === 0, JSON.stringify(escaped));

  // English, deliberately: the alias layer accepts it in any locale, so
  // this half of the check does not depend on which German word a
  // translator chose for a verb.
  // Stated as its own check: with nothing on the bench there is nothing
  // to suggest, and "no vessels offered" would then be a fact about the
  // bench rather than a broken completion — a diagnosis, not a mystery.
  const bench = await page.evaluate(`document.querySelectorAll('.bench .vessel').length`);
  check("the bench has a vessel to suggest", bench > 0, `${bench} vessels on the bench`);
  await typeLine("add ");
  await waitFor(page, `document.querySelectorAll('ul.completions li[role="option"]').length > 0`,
    { timeout: 30000 });
  const afterVerb = JSON.parse(await popup());
  const vesselRows = afterVerb.labels.filter((label) => /^v\d+$/.test(label));
  check("after a verb whose example takes a vessel, the bench's own vessels are offered",
    afterVerb.count > 0 && vesselRows.length === afterVerb.count,
    JSON.stringify(afterVerb.labels));
  // A vessel is named by what it IS, not only by its number — the hint is
  // the scene's own kind, translated.
  check("and each one says what kind of glassware it is",
    afterVerb.hints.every((hint) => hint.length > 0), JSON.stringify(afterVerb.hints));

  await press("ArrowDown");
  await press("Enter");
  await waitFor(page, `/^add v\\d+ $/.test(document.querySelector('form.bar input')?.value ?? "")`,
    { timeout: 20000 });
  const took = JSON.parse(await popup());
  check("Enter takes the highlighted suggestion rather than running the line",
    /^add v\d+ $/.test(took.line), took.line);

  // The chemicals, searched in German and inserted in the engine's own
  // word. This is the whole point of the feature for its reader: they
  // think "Wasser", and the line that reaches the bench says `water`.
  await typeLine(`${took.line}Wass`);
  await waitFor(page, `document.querySelectorAll('ul.completions li[role="option"]').length > 0`,
    { timeout: 30000 });
  const byGermanName = JSON.parse(await popup());
  check("a chemical can be found by its German name",
    byGermanName.count > 0 && byGermanName.labels.some((label) => /^Wass/i.test(label)),
    JSON.stringify(byGermanName.labels));
  await press("Enter");
  await waitFor(page, `/^add v\\d+ \\S+ $/.test(document.querySelector('form.bar input')?.value ?? "")`,
    { timeout: 20000 });
  const inserted = JSON.parse(await popup());
  const word = inserted.line.trim().split(" ").pop() ?? "";
  // Not asserted to be `water` specifically: which German name sorts
  // first under "Wass" is a property of the data pack, and pinning it
  // here would make this check fail the next time a species is added.
  // What must hold is that the word inserted is the REGISTRY key and not
  // the German label the reader searched with.
  check("and the word that lands in the line is the engine's, not the German label it was found by",
    /^add v\d+ \S+ $/.test(inserted.line) && word.length > 0 && word !== byGermanName.labels[0],
    JSON.stringify({ line: inserted.line, searched: byGermanName.labels[0] }));

  /*
   * The proof that a completed line is a line the bench takes is the
   * bar's own live parse, which is the engine's — and the check is that
   * it says NOTHING, which is also what a validator that never ran says.
   * So the validator is made to speak first: a line of nonsense must
   * raise a complaint before its silence about the completed line means
   * anything. A precondition stated as a check, rather than a passing
   * assertion that proves nothing.
   */
  await press("Escape");
  await typeLine("quatschbefehl");
  const complains = await waitFor(page,
    `(document.querySelector('.wrap p.problem')?.textContent.trim().length ?? 0) > 0`,
    { timeout: 30000 });
  check("the bar's live parse is answering at all", complains === true,
    "a nonsense line raised no complaint, so silence below would prove nothing");

  await typeLine(`${inserted.line.trim()} 10mL`);
  const accepted = await waitFor(page,
    `(document.querySelector('.wrap p.problem')?.textContent.trim().length ?? 0) === 0`,
    { timeout: 30000 });
  const judged = JSON.parse(await page.evaluate(`(() => JSON.stringify({
    problem: document.querySelector('.wrap p.problem')?.textContent.trim() ?? "",
    errors: window.__uxErrors,
  }))()`));
  check("a line built entirely from suggestions is one the grammar accepts",
    accepted === true && judged.problem === "", judged.problem);
  check("and completing a line throws nothing", judged.errors.length === 0, judged.errors.join(" | "));
  await typeLine("");
  await press("Escape");
  await settle();
  await page.evaluate(`(() => {
    const style = document.createElement("style");
    style.id = "ux-text-zoom";
    style.textContent = "html { font-size: 200% !important; } body { font-size: 200% !important; }";
    document.head.append(style);
  })()`);
  const zoomed = JSON.parse(await layoutAudit());
  check("200% text zoom has no page-level horizontal overflow", zoomed.bodyOverflow <= 1, `${zoomed.bodyOverflow}px`);
  check("200% text zoom keeps the three surfaces separate", Boolean(zoomed.cabinet && zoomed.bench && zoomed.journal)
    && zoomed.cabinet.right <= zoomed.bench.left + 1 && zoomed.bench.right <= zoomed.journal.left + 1);
  check("200% text zoom keeps controls named", zoomed.unnamed === 0, `${zoomed.unnamed} unnamed`);
  // GUI-121. From here to the `#ux-text-zoom` removal below, every reading
  // is a ZOOMED one, and each is labelled so that no future table of
  // measurements can sit inside this bracket without saying which side of
  // it the numbers came from.
  check("the amount form is open where the sweep can read its field (200% text zoom)",
    await openAmountForm());
  await sweepLegibility("bench, cabinet and journal", "200% text zoom");

  /* -- GUI-122: what falls out of the bottom is under a scroller ------- *
   *
   * Still inside the `#ux-text-zoom` bracket: every number below is a
   * ZOOMED one, taken at 1440x900 with a 32 px root, and the audit
   * carries the regime and the root it read so the log can be trusted
   * without counting lines.
   *
   * Four preconditions before any claim, each its own named check,
   * because every one of them makes the checks after it vacuous if it is
   * false: a pane with no dock, a pane that does not actually overflow,
   * or a pane whose scroll never moves all prove nothing.
   *
   * The ruling's own words are what the last three assert. The pane may
   * gain a scrollbar; the reader may lose the equation block or have to
   * scroll for the dock; the reader may NOT lose the beaker while chrome
   * stays pinned. So: at the top of the scroll the vessel is on screen
   * and it is the dock that the fold cuts, and at the bottom of it the
   * dock is whole and the stage has still not gone.
   */
  const benchScrolls200 = JSON.parse(await benchScrollAudit("200% text zoom"));
  check("200% text zoom: the bench pane still has a stage, a vessel and a dock in it",
    benchScrolls200.present && benchScrolls200.hasStage && benchScrolls200.hasVessel
      && benchScrolls200.hasDock,
    JSON.stringify(benchScrolls200));
  check("200% text zoom: the bench pane's column is taller than the pane",
    benchScrolls200.overflow > 0,
    `${benchScrolls200.scrollHeight}px of children in ${benchScrolls200.clientHeight}px of pane`);
  check("200% text zoom: what does not fit is under a scroller, not clipped away",
    benchScrolls200.overflowY === "auto" && benchScrolls200.ranTo > 0,
    `overflow-y: ${benchScrolls200.overflowY}, scrolled ${benchScrolls200.ranTo}px`);
  // The third of the three rules that make the checks below true by
  // arithmetic rather than by luck (the other two are the order of the
  // column and `flex: none` on its ends): neither piece of chrome may
  // fill the pane, so at either end of the scroll the stage keeps at
  // least a third of the pane. Measured against the pane's own height,
  // because a percentage that silently failed to resolve would leave
  // `max-height: none` and this is the check that would notice.
  const cap = benchScrolls200.clientHeight * 0.66 + 1;
  const tall = ["equation", "dock"].filter((part) =>
    (benchScrolls200.atTop[part]?.height ?? 0) > cap);
  check("200% text zoom: neither end of the bench pane's column can fill the pane",
    tall.length === 0,
    `${tall.join(", ") || "none"} over ${Math.round(cap)}px of a ${benchScrolls200.clientHeight}px pane`);
  // Vertical overlap only, and deliberately. Sideways is the work
  // surface's own scroller — a 42 rem minimum in a narrower pane — and
  // has been since GUI-114; what this ruling changed, and therefore what
  // this asserts, is what the PANE's new vertical scroll can take away.
  check("200% text zoom: scrolled to the top, it is the stage the reader is looking at",
    (benchScrolls200.atTop.stage?.visible ?? 0) > 0
      && (benchScrolls200.atTop.stage?.visible ?? 0)
        > (benchScrolls200.atTop.dock?.visible ?? 0),
    JSON.stringify({ stage: benchScrolls200.atTop.stage, dock: benchScrolls200.atTop.dock }));
  /* The vessel, measured as the question a reader would ask: can I get to
   * it. At 200% text zoom it is 479 px of glassware standing on a work
   * surface inside a 384 px stage, so it CANNOT be wholly on screen at
   * any scroll position — that is GUI-114's geometry, not this ruling's,
   * and it was equally true before the pane scrolled. What this ruling
   * owes is that it is never clipped away with nothing to reach it by,
   * and that is asserted twice: the stage's own scroller brings it into
   * the pane's view with the pane untouched, and the pane's new scroll
   * brings more of it into view rather than less. */
  check("200% text zoom: the stage's own scroller reaches the vessel with the pane at the top",
    (benchScrolls200.reached?.visible ?? 0) > 0,
    JSON.stringify({ reached: benchScrolls200.reached, vessel: benchScrolls200.atTop.vessel }));
  check("200% text zoom: and the pane's own scroll brings the vessel further into view, not out of it",
    (benchScrolls200.atBottom.vessel?.visible ?? 0)
      >= (benchScrolls200.atTop.vessel?.visible ?? 0),
    JSON.stringify({ atTop: benchScrolls200.atTop.vessel, atBottom: benchScrolls200.atBottom.vessel }));
  check("200% text zoom: and it is the dock the fold cuts, not the stage",
    (benchScrolls200.atTop.dock?.visible ?? 0) < (benchScrolls200.atTop.dock?.height ?? 0),
    JSON.stringify(benchScrolls200.atTop.dock));
  check("200% text zoom: scrolled to the bottom, the dock is whole and the stage has not gone",
    (benchScrolls200.atBottom.dock?.visible ?? 0) >= (benchScrolls200.atBottom.dock?.height ?? 1) - 1
      && (benchScrolls200.atBottom.stage?.visible ?? 0) > 0,
    JSON.stringify({ dock: benchScrolls200.atBottom.dock, stage: benchScrolls200.atBottom.stage }));
  // The cabinet's half of the same finding. `p.tally` is the list's
  // SIBLING, so the scroller on the list never covered it; the pane is
  // now the fallback scroller that does.
  const cabinetScrolls = JSON.parse(await page.evaluate(`(() => {
    const pane = document.querySelector('nav.shelf-pane');
    if (!pane) return JSON.stringify({ present: false });
    const tally = pane.querySelector('p.tally');
    const list = pane.querySelector('.groups') || pane.querySelector('.shelf > ul');
    const restore = pane.scrollTop;
    pane.scrollTop = pane.scrollHeight;
    const box = pane.getBoundingClientRect();
    const rect = tally ? tally.getBoundingClientRect() : null;
    const visible = rect
      ? Math.round(Math.max(0, Math.min(rect.bottom, box.bottom) - Math.max(rect.top, box.top))) : 0;
    const ranTo = Math.round(pane.scrollTop);
    pane.scrollTop = restore;
    return JSON.stringify({
      present: true,
      hasTally: Boolean(tally),
      overflowY: getComputedStyle(pane).overflowY,
      overflow: pane.scrollHeight - pane.clientHeight,
      ranTo,
      tallyHeight: rect ? Math.round(rect.height) : 0,
      tallyVisible: visible,
      listHeight: list ? Math.round(list.getBoundingClientRect().height) : 0,
    });
  })()`));
  check("200% text zoom: the cabinet pane is measurable and still prints its count",
    cabinetScrolls.present && cabinetScrolls.hasTally, JSON.stringify(cabinetScrolls));
  check("200% text zoom: the cabinet pane scrolls rather than clipping its count away",
    cabinetScrolls.overflowY === "auto", `overflow-y: ${cabinetScrolls.overflowY}`);
  check("200% text zoom: the count is reachable by scrolling the cabinet",
    cabinetScrolls.tallyVisible >= cabinetScrolls.tallyHeight - 1,
    JSON.stringify(cabinetScrolls));
  check("200% text zoom: and the cabinet still shows shelf under its rails",
    cabinetScrolls.listHeight >= 119, `${cabinetScrolls.listHeight}px of list`);

  await page.cdp.send("Emulation.setEmulatedMedia", {
    media: "screen", features: [{ name: "prefers-reduced-motion", value: "reduce" }],
  }, page.sessionId);
  // GUI-121. The cupboard and the catalogue are dialogs, so they are only
  // measurable while open: the zoomed reading of them has to be driven, not
  // waited for. Stated as its own named check — a sweep of a cupboard that
  // never opened reports the BENCH behind it, cleanly and wrongly.
  check("the equipment cupboard opens at 200% text zoom", await openCupboard());
  await sweepLegibility("equipment cupboard", "200% text zoom");
  await page.evaluate(`document.querySelector('dialog.cupboard button.icon-close')?.click();
    document.querySelector('dialog.cupboard')?.close();`);
  await settle();
  check("the periodic table opens with reduced motion", await openPeriodicTable());
  await sweepLegibility("periodic table", "200% text zoom");
  const reducedTable = JSON.parse(await periodicAudit());
  check("reduced motion leaves no running periodic-table animation", reducedTable.animations === 0, `${reducedTable.animations} animations`);
  await page.evaluate(`document.querySelector('dialog.table-panel button.icon-close')?.click()`);
  const inputReady = await waitFor(page, `!document.querySelector('form.bar input')?.disabled`, { timeout: 60000 });
  if (inputReady) {
    await page.evaluate(`(() => {
      const input = document.querySelector('form.bar input');
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, "stir v1 500rpm 10s");
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.form.dispatchEvent(new SubmitEvent("submit", { bubbles: true, cancelable: true }));
    })()`);
    await waitFor(page, `!document.querySelector('form.bar input')?.disabled`, { timeout: 60000 });
    const moving = await page.evaluate(`document.querySelector('.bench')?.getAnimations({ subtree: true }).filter((animation) => animation.playState === "running").length ?? 0`);
    check("reduced motion leaves no running bench animation", moving === 0, `${moving} animations`);
  } else {
    check("reduced-motion bench accepts a command", false);
  }

  /* -- the cabinet that never answers ---------------------------------- */
  //
  // #599's reproduction, made repeatable. It used a payload whose engine
  // has no `catalog` method at all — a service worker pairing a new app
  // bundle with a cached older engine, and equally what any dropped round
  // trip looks like from the app's side. The shelf's half of that is
  // fixed; the half left open was that `refreshCatalog` swallowed the
  // failure, so a deployment in that state was broken in silence.
  //
  // The engine is doctored rather than replaced: the payload's own
  // wasm-bindgen module, with one line appended that takes the method off
  // the class. Version-independent — it neither knows nor cares how the
  // method is declared — and a no-op against an engine that genuinely
  // predates the endpoint, which is the same engine it is imitating.
  //
  // A second origin, because a service worker and its caches belong to
  // one: the doctored engine cannot reach the registration the rest of
  // this file has been driving, and that registration cannot answer for
  // the doctored one.
  /* -- the remove-vessel dialog's three exits ---------------------------
   *
   * The owner: "we can NOT anymore get actually rid of vessels ... clicking
   * on 'Entsorgungsstation öffnen' just does nothing". Every unit test in
   * web/app renders through `svelte/server`, which produces markup and
   * never fires a handler, so all three exits were perfect on paper and
   * dead in a browser.
   *
   * The cause was Svelte 5 semantics. `App.svelte` mounts the dialog under
   * `{#if removeVessel}{@const vessel = removeVessel}`, and an `{@const}`
   * in Svelte 5 is a DERIVED. Each handler cleared `removeRequest` — the
   * state `removeVessel` derives from — and then read `vessel.id`, which
   * re-evaluated the derived against the state just cleared and read `.id`
   * off null. The dialog was already gone by then, so the reader saw a
   * button that did nothing.
   *
   * This is the level the defect is visible at, which is why the guard
   * lives here and not in vitest: it needs a real click and a real
   * uncaught exception.
   */
  console.log("");
  const errors = await page.evaluate(`(() => {
    // Whatever the checks above left open, close it: this one drives a
    // gesture that starts on the bench, and a scrim over it would swallow
    // the first click and fail for the wrong reason.
    document.querySelectorAll('.scrim, .world-scrim').forEach((scrim) => scrim.click());
    window.__uxErrors = [];
    window.addEventListener("error", (event) => window.__uxErrors.push(String(event.message)));
    window.addEventListener("unhandledrejection", (event) => window.__uxErrors.push(String(event.reason)));
    return "armed";
  })()`);
  check("the error trap is armed", errors === "armed", errors);

  // Clear whatever the audits above left on the shelf before looking for
  // water. The subject of this check is the DIALOG, not the cabinet, and a
  // phase or role chip still pressed from an earlier audit hides most rows
  // — which is how this arrived on #671 as `waste:false`, a symptom three
  // steps downstream of a shelf that simply had no water on it.
  const poured = JSON.parse(await page.evaluate(`(() => {
    document.querySelectorAll('nav.shelf-pane [role="radio"][aria-checked="true"]')
      .forEach((chip) => chip.click());
    const search = document.querySelector('nav.shelf-pane input[type="search"]');
    if (search && search.value) {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(search, "");
      search.dispatchEvent(new Event("input", { bubbles: true }));
    }
    return JSON.stringify({ cleared: true });
  })()`));
  await settle();
  const reagent = await page.evaluate(`(() => {
    // The FORMULA span, matched exactly — not the row's text. A substring
    // test for "H2O" also matches "5% chlorine bleach  NaOCl(aq) + H2O",
    // and which of the two comes first depends on how the shelf happens to
    // be ordered that day. GUI-093 groups the shelf by chemical role, so
    // that order is not even stable across releases: this check would then
    // pour bleach, silently, and fail three steps later on something else.
    const row = [...document.querySelectorAll('nav.shelf-pane button.species')]
      .find((button) => button.querySelector('.formula')?.textContent.trim() === "H₂O");
    if (!row) return "";
    // An audit above opens the shelf's FIRST bottle, which is water since
    // GUI-140. A second press would close the form this check is about.
    if (row.getAttribute("aria-expanded") !== "true") row.click();
    return row.textContent.trim();
  })()`);
  // Say WHICH precondition failed. A bare `waste:false` three steps later
  // is a mystery; "no water on the shelf" is a diagnosis.
  check("the shelf offers water to pour", Boolean(reagent) && poured.cleared, reagent || "no H2O row on the shelf");
  await settle();
  const added = await page.evaluate(`(() => {
    const add = document.querySelector('form.amounts button.add-amount');
    if (!add) return "";
    add.click();
    return "submitted";
  })()`);
  check("the amount form takes the pour", added === "submitted", added || "no amount form opened");
  // The form closing is the app accepting the add; the wait after it is the
  // engine's round trip, which is a wasm solve and not instant.
  await waitFor(page, `!document.querySelector('nav.shelf-pane form.amounts')`, { timeout: 30000 });
  await new Promise((resolve) => setTimeout(resolve, 4000));

  /* -- GUI-108: the latest-result card may not take the journal ----------
   *
   * The owner: "the 'Neuestes berechnetes Ergebnis · v1 / Temperaturänderung
   * / ΔT +25,97 K / ⌖ ⤓ ×' modal overlays over the text in Laborbuch".
   *
   * It is not an overlay in the painting sense — the card has no
   * `position` and no stacking context, which is why it never appears in
   * `overlayStacking.test.ts` and why a z-index audit would have found
   * nothing. It was `flex: none` in a flex column beside a feed that was
   * `flex: 1; min-height: 0`: the one item that would not give way, next
   * to the one that would give way entirely. An `<details open>` carrying
   * an equation, a reactant list, an observation, a thermal row and a
   * quantity table could therefore squeeze the log it was summarising to
   * zero height, which is what "covers the journal" looks like.
   *
   * A water pour is NOT enough to put a card on screen, which is how this
   * check first failed: `summarizeResult` returns null unless the step
   * produced a significant event, and pouring solvent into an empty beaker
   * produces none. The owner's own example was a heat step —
   * "Temperaturänderung ΔT +25,97 K" — and `temperature_changed` is
   * exactly what the digest is built from. So ask for one.
   *
   * With a card on screen, measure rather than reason. The geometry is the
   * assertion —
   * the two boxes must not intersect, and the log must keep a share of the
   * pane worth reading.
   */
  // The `kero>` prompt only exists while the console is open — `{#if
  // consoleOpen}` in App.svelte — and an audit above may have closed it.
  // Ask for it back before typing.
  await page.evaluate(`(() => {
    if (!document.querySelector('form.bar input')) {
      document.querySelector('button.console-toggle')?.click();
    }
  })()`);
  await settle();
  const heated = await page.evaluate(`(() => {
    const input = document.querySelector('form.bar input');
    if (!input || input.disabled) return "";
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, "heat v1 10kJ");
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.form.dispatchEvent(new SubmitEvent("submit", { bubbles: true, cancelable: true }));
    return "submitted";
  })()`);
  check("the bench takes a heat step to summarise", heated === "submitted",
    heated || "no command bar to type into");
  await waitFor(page, `!document.querySelector('form.bar input')?.disabled`, { timeout: 60000 });
  await new Promise((resolve) => setTimeout(resolve, 3000));
  // The card is hidden at lv3 BY DESIGN — `session.latestResult &&
  // session.register !== "lv3"` — so a register left on lv3 by an audit
  // above looks exactly like a missing card from here. Say which it is
  // rather than letting the next reader guess, which is the lesson #674
  // paid for on the check below this one.
  const cardRegister = await page.evaluate(`document.querySelector('.dial select')?.value ?? ""`);
  check("the journal is on a register that shows the card", cardRegister !== "lv3",
    cardRegister || "no register dial on screen");

  const journalShare = JSON.parse(await page.evaluate(`(() => {
    const pane = document.querySelector('main > aside .pane-body');
    const card = document.querySelector('main > aside .result-card');
    const feed = document.querySelector('main > aside .feed');
    if (!pane || !feed) return JSON.stringify({ pane: Boolean(pane), card: Boolean(card), feed: Boolean(feed) });
    const paneBox = pane.getBoundingClientRect();
    const feedBox = feed.getBoundingClientRect();
    const cardBox = card ? card.getBoundingClientRect() : null;
    const body = card ? card.querySelector('.result-body') : null;
    return JSON.stringify({
      pane: true,
      card: Boolean(card),
      feed: true,
      paneHeight: Math.round(paneBox.height),
      feedHeight: Math.round(feedBox.height),
      cardHeight: cardBox ? Math.round(cardBox.height) : 0,
      // Positive means the card's box reaches into the log's box.
      intersection: cardBox ? Math.round(Math.min(cardBox.bottom, feedBox.bottom) - Math.max(cardBox.top, feedBox.top)) : 0,
      // The card's own scroll region: a long result scrolls inside the card
      // rather than growing the card.
      bodyScrolls: body ? getComputedStyle(body).overflowY : "",
      bodyOverflow: body ? Math.max(0, body.scrollHeight - body.clientHeight) : 0,
      // Whatever is stacked above the log must be able to shrink. A zero
      // here is the defect itself, in one number. (No backticks in this
      // comment: the whole function is a template literal.)
      cardShrink: cardBox ? getComputedStyle(card).flexShrink : "",
      // The decomposition, so a failure here says WHERE the pane went
      // rather than only that it went. The card's own header is a fixed
      // cost no CSS on the body can reduce.
      summaryHeight: card ? Math.round((card.querySelector('summary')?.getBoundingClientRect().height) ?? 0) : 0,
      chromeHeight: Math.round(paneBox.height - feedBox.height - (cardBox ? cardBox.height : 0)),
      // GUI-120. The header's job in one number: how much of it is being
      // PAINTED with the operation name or the reaction class. This is
      // the string the card exists to deliver, and at 200% text zoom the
      // four rigid grid tracks around it used to leave it zero.
      nameWidth: card ? Math.round((card.querySelector('summary .operation, summary .badge')?.getBoundingClientRect().width) ?? 0) : 0,
      nameText: card ? (card.querySelector('summary .operation, summary .badge')?.textContent ?? '').trim() : '',
      // GUI-120. The cap has to SIZE the body, not slice it off. Chrome
      // puts everything after the summary inside ::details-content, so
      // the body's own flex rules were being read by a box that is not in
      // the card's flex line, and the bottom of the scroll region fell
      // outside the card's clipped box where no scrollbar could reach it.
      cardClipped: card ? Math.max(0, card.scrollHeight - card.clientHeight) : 0,
      // Text zoom is the state this whole section runs in (see below), so
      // report it rather than leaving the next reader to rediscover it.
      rootFontSize: getComputedStyle(document.documentElement).fontSize,
      // The disclosure is remembered per browser and defaults to open. A
      // closed card is only its header, so it is ALLOWED the second row
      // that carries ΔT; an open one is not, because the body below it
      // says the same thing.
      cardOpen: card ? card.open : false,
    });
  })()`));
  // Say which half is missing rather than failing on a bare false: no card
  // means the pour produced no computed result, which is a different bug
  // from the card being too big.
  check("the pour leaves a latest-result card in the journal",
    journalShare.pane && journalShare.feed && journalShare.card,
    JSON.stringify(journalShare));
  if (journalShare.card) {
    check("the result card stands above the log, not over it",
      journalShare.intersection <= 1, `${journalShare.intersection}px of overlap`);
    check("the result card can give way in the column",
      journalShare.cardShrink !== "0", `flex-shrink: ${journalShare.cardShrink}`);
    /* -- GUI-120: the summary was the pane, and the zoom was the reason --
     *
     * Read the decomposition this block prints together with WHERE it is
     * printed from: `#ux-text-zoom` is injected far above and removed far
     * below, so every number here is a 200% text-zoom number. That single
     * fact explains GUI-108's "104 px of summary": `min-height: 3.25rem`
     * on a 32 px root is exactly 104 px. Nothing in that header wrapped —
     * four explicit grid tracks cannot wrap — and measuring a replica of
     * the pane from 160 px to 400 px never produced a second row.
     *
     * What the four tracks did instead was give the name column nothing.
     * A 32 px tick, an 84 px ΔT badge and 90 px of icons, plus 26 px of
     * rem-sized gaps, took 232 px of the journal's 263 px; at 200% zoom
     * the ΔT badge alone was 165 px and `minmax(0, 1fr)` resolved the
     * name to ZERO. The operation name and the reaction class — the one
     * string that differs between two cards — were not painted at all,
     * and no assertion here could see that, because a card with no
     * legible content is exactly as tall as a card with some.
     *
     * So the threshold moves and three preconditions become checks of
     * their own. Each is written to report the number, so a regression
     * says what it measured rather than only that it failed.
     */
    // GUI-120. The header is chrome, and chrome is sized in px: 44 px is
    // the audited touch floor and the summary is a real press target, so
    // that is the floor it keeps at every zoom. 104 px is the value this
    // check was written against.
    const headerCeiling = journalShare.cardOpen ? 64 : 112;
    check("the result card's header stays chrome, not a second pane",
      journalShare.summaryHeight <= headerCeiling,
      `summary ${journalShare.summaryHeight}px of ${headerCeiling}px `
        + `${journalShare.cardOpen ? "open" : "closed"} at a ${journalShare.rootFontSize} root`);
    // GUI-120. The card's whole job, as one measurement.
    check("the header still paints the name of what the bench just did",
      journalShare.nameWidth >= 60,
      `${journalShare.nameWidth}px painting "${journalShare.nameText}"`);
    // GUI-120. A cap that clips instead of sizing is not a cap.
    check("the card's cap sizes its body rather than slicing the bottom off",
      journalShare.cardClipped <= 1, `${journalShare.cardClipped}px of the card clipped`);
    // The log's share, and the arithmetic is why it is what it is.
    //
    // Half was the first threshold written here and it was not reachable:
    // at 371 px of pane the journal's own chrome takes ~88 px and the
    // card's summary took 104 px, both fixed costs no rule on the card's
    // body could reduce. Half the pane for the log would have left the
    // card 124 px — barely its own header — so the assertion could only
    // ever have been satisfied by deleting the card, and a third was the
    // honest answer. It bought the log 135 px and left the body 44 px,
    // about two lines, which the comment at `.result-card` called a
    // squeeze rather than a fix.
    //
    // GUI-120 took 60 px out of the header, so the trade is no longer
    // between the log and two lines of body: at the same 371 px the cap
    // is 36% rather than 40% and the four numbers are 88 / 44 / 88 / 149.
    // The log gains and the body doubles, which is why this now asks for
    // more than a third. The decomposition is reported either way so the
    // next person to move the number can see what they are trading.
    check("the log keeps more than a third of the journal pane with a card on screen",
      journalShare.feedHeight * 100 >= journalShare.paneHeight * 37,
      `${journalShare.feedHeight}px of ${journalShare.paneHeight}px `
        + `(chrome ${journalShare.chromeHeight}px, summary ${journalShare.summaryHeight}px, `
        + `body ${journalShare.cardHeight - journalShare.summaryHeight}px)`);
    check("a long result scrolls inside the card", journalShare.bodyScrolls === "auto",
      journalShare.bodyScrolls);
    // GUI-121 on GUI-120's own surface: the card is open, on screen, and
    // under 200% text zoom. This is the reading that reports 0 px for
    // `.operation` against the pre-GUI-120 card.
    await sweepLegibility("latest-result card", "200% text zoom");
  }

  const dialogOpened = JSON.parse(await page.evaluate(`(() => {
    document.querySelector('.placement-toggle')?.click();
    return JSON.stringify({ toggled: Boolean(document.querySelector('.placement-toggle')) });
  })()`));
  await settle();
  await page.evaluate(`document.querySelector('.bench button.remove')?.click()`);
  await settle();
  const dialog = JSON.parse(await page.evaluate(`(() => JSON.stringify({
    open: Boolean(document.querySelector('dialog[aria-labelledby="remove-vessel-title"]')),
    waste: Boolean(document.querySelector('button.waste')),
  }))()`));
  check("a vessel holding something opens the remove dialog with a waste exit",
    dialogOpened.toggled && dialog.open && dialog.waste,
    JSON.stringify({ ...dialogOpened, ...dialog }));
  if (dialog.open) await sweepLegibility("remove-vessel dialog", "200% text zoom");

  if (dialog.waste) {
    await page.evaluate(`document.querySelector('button.waste')?.click()`);
    await settle();
    const landed = JSON.parse(await page.evaluate(`(() => JSON.stringify({
      station: Boolean(document.querySelector('#utility-title')),
      removeGone: !document.querySelector('dialog[aria-labelledby="remove-vessel-title"]'),
      errors: window.__uxErrors,
    }))()`));
    // The whole defect in one assertion: the signpost has to ARRIVE
    // somewhere. Closing the dialog and opening nothing is the failure.
    check("\"open waste station\" lands on the utility station", landed.station,
      JSON.stringify(landed));
    // GUI-121. The drawer is open and zoomed; read it while it is here.
    if (landed.station) await sweepLegibility("utility drawer", "200% text zoom");
    check("and it throws nothing on the way", landed.errors.length === 0,
      landed.errors.join(" | "));
  } else {
    check("\"open waste station\" lands on the utility station", false, "no waste exit to press");
  }
  await page.evaluate(`document.querySelector('.scrim')?.click()`);
  await settle();

  /* -- GUI-113: the flame's energy, typed ------------------------------
   *
   * The owner: "we should be able to directly change, for Erhitzen, what
   * amount of 'zugeführte Energie' we add". The panel takes the number
   * now, and the part of that which a unit test CANNOT see is the part
   * that matters: `<input type="number">` parses its value against the
   * BROWSER's locale, not the one this app is speaking, so a German
   * reader on an English-locale Chrome who writes `40,5` hands the app an
   * empty string and watches the run button grey out with no reason
   * given. The field is text and `num()` does the parsing — and this is
   * the only level at which that is demonstrable, because every unit test
   * in web/app renders through `svelte/server` and never types anything.
   *
   * The browser here is the default en-US Chrome the rig launches, with
   * the app set to German. That mismatch IS the reproduction.
   */
  console.log("");
  await page.evaluate(`document.getElementById('ux-text-zoom')?.remove();
    window.__uxErrors = [];`);
  await settle();
  check("the equipment cupboard opens to reach the flame", await openCupboard());
  // By id, never by the tile's name: "candle / Bunsen flame" is a
  // translated string, and a check that matched it would pass in English
  // and quietly stop finding the tool in German.
  const flameOpened = await page.evaluate(`(() => {
    const tile = document.querySelector('dialog.cupboard button.item[data-tool="bunsen"]');
    if (!tile) return "no bunsen tile in the cupboard";
    if (tile.disabled) return "the bunsen tile is locked in this mode";
    tile.click();
    return "opened";
  })()`);
  check("the flame panel is reachable from the cupboard", flameOpened === "opened", flameOpened);
  await waitFor(page, `Boolean(document.querySelector('section.apparatus'))`, { timeout: 20000 });
  await settle();

  // The precondition, stated on its own: the panel opens on the flame
  // controls and offers the switch. Without this, a later "no typed
  // field" reads as a broken field rather than a panel that never
  // changed mode.
  const before = JSON.parse(await page.evaluate(`(() => {
    const panel = document.querySelector('section.apparatus');
    return JSON.stringify({
      panel: Boolean(panel),
      fields: [...(panel?.querySelectorAll('.fields label[data-field]') ?? [])]
        .map((label) => label.getAttribute('data-field')),
      typed: Boolean(panel?.querySelector('input.typed')),
    });
  })()`));
  check("the flame panel opens on its flame controls, with an energy-source switch",
    before.panel && before.fields.includes("entry") && before.fields.includes("flame") && !before.typed,
    JSON.stringify(before));
  // Below the `#ux-text-zoom` removal: an UNZOOMED reading, and it says so.
  await sweepLegibility("instrument panel", "1440 px");

  // Svelte 5 binds a select through its `change` event, so setting
  // `.value` alone changes the widget and tells the component nothing.
  const switched = JSON.parse(await page.evaluate(`(() => {
    const select = document.querySelector('section.apparatus label[data-field="entry"] select');
    if (!select) return JSON.stringify({ found: false });
    select.value = "energy";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    return JSON.stringify({ found: true });
  })()`));
  await settle();
  const typedMode = JSON.parse(await page.evaluate(`(() => {
    const panel = document.querySelector('section.apparatus');
    return JSON.stringify({
      fields: [...(panel?.querySelectorAll('.fields label[data-field]') ?? [])]
        .map((label) => label.getAttribute('data-field')),
      inputmode: panel?.querySelector('label[data-field="energy"] input')?.getAttribute('inputmode') ?? "",
      type: panel?.querySelector('label[data-field="energy"] input')?.getAttribute('type') ?? "",
    });
  })()`));
  check("choosing a typed energy swaps the flame controls for one field",
    switched.found && typedMode.fields.includes("energy") && !typedMode.fields.includes("flame"),
    JSON.stringify({ ...switched, ...typedMode }));
  // `type="number"` is precisely the bug: it would parse the comma below
  // against the browser's locale and hand the app "".
  check("and that field takes text with a decimal keypad, not a number spinner",
    typedMode.type === "text" && typedMode.inputmode === "decimal", JSON.stringify(typedMode));

  const typeEnergy = (value) => page.evaluate(`(() => {
    const input = document.querySelector('section.apparatus label[data-field="energy"] input');
    if (!input) return "no field";
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, ${JSON.stringify(value)});
    input.dispatchEvent(new Event("input", { bubbles: true }));
    return "typed";
  })()`);
  const runState = () => page.evaluate(`(() => {
    const panel = document.querySelector('section.apparatus');
    return JSON.stringify({
      disabled: Boolean(panel?.querySelector('button.run')?.disabled),
      warning: panel?.querySelector('p.warning')?.textContent.trim() ?? "",
    });
  })()`);

  await typeEnergy("vierzig");
  await settle();
  const nonsense = JSON.parse(await runState());
  // A grey button with nothing beside it is the app refusing to say what
  // is wrong with what the reader wrote.
  check("a number the field cannot read is refused in words, not in silence",
    nonsense.disabled && nonsense.warning.length > 0, JSON.stringify(nonsense));

  await typeEnergy("40,5");
  await settle();
  const comma = JSON.parse(await runState());
  check("a German decimal comma is a number, not an empty field",
    !comma.disabled && comma.warning === "", JSON.stringify(comma));

  /*
   * The journal hides command lines until the trace view is on
   * (`journalEntries` filters `kind === "command"` unless `showTrace`),
   * so `p.command` was not a race — it was a pane that had been asked to
   * show observations. Pressed, and asserted pressed, as its own named
   * check: without it "no command echoed" is a mystery three steps from
   * its cause.
   */
  await page.evaluate(`document.querySelector('button.trace-toggle')?.click()`);
  const tracing = await waitFor(page,
    `document.querySelector('button.trace-toggle')?.getAttribute('aria-pressed') === "true"`,
    { timeout: 20000 });
  check("the journal is showing its command trace", tracing === true,
    "the trace view never turned on, so no command line would be rendered");

  const commands = await page.evaluate(`document.querySelectorAll('p.command').length`);
  await page.evaluate(`document.querySelector('section.apparatus button.run')?.click()`);
  const echoed = await waitFor(page, `document.querySelectorAll('p.command').length > ${commands}`, { timeout: 60000 });
  check("the run reaches the bench and the journal echoes it", echoed === true,
    `still ${commands} command lines`);
  const ran = JSON.parse(await page.evaluate(`(() => {
    const lines = [...document.querySelectorAll('p.command')];
    return JSON.stringify({
      line: lines[lines.length - 1]?.textContent.trim() ?? "",
      errors: window.__uxErrors,
    });
  })()`));
  // The grammar has one spelling of a number and it is not the reader's:
  // whatever they typed, the bench is sent a POINT.
  check("the bench is sent the energy the reader wrote, spelled the grammar's way",
    /\b40\.5kJ\b/.test(ran.line), ran.line || "no command echoed");
  check("and typing an energy throws nothing", ran.errors.length === 0, ran.errors.join(" | "));
  await page.evaluate(`document.querySelector('section.apparatus button.icon-close')?.click()`);
  await settle();

  /* -- GUI-121: the verdict of the legibility sweep ---------------------
   *
   * Preconditions first, each named, because an assertion that passes on
   * an empty sample is the failure mode this whole check is written
   * against: a card with no legible content is exactly as tall as a card
   * with some, and a sweep that read nothing is exactly as green as a
   * sweep that read everything.
   */
  console.log("");
  console.log(`   ..    legibility sweep: ${legibility.surfaces.length} surfaces, `
    + `${legibility.surfaces.reduce((total, item) => total + item.sampled, 0)} readable elements, `
    + `excluded ${JSON.stringify(legibility.excluded)}`);
  const thinnest = legibility.surfaces.reduce((least, item) =>
    item.sampled < least.sampled ? item : least, { sampled: Infinity, surface: "none", regime: "none" });
  check("the legibility sweep ran in both regimes this class of defect lives in",
    legibility.regimes.has("320 px") && legibility.regimes.has("200% text zoom"),
    [...legibility.regimes].join(", "));
  // Not a size assertion: a surface that never opened reports the page
  // BEHIND it, which is large rather than small. What this catches is a
  // reading taken of nothing at all -- a navigation that went somewhere
  // blank, a dialog that ate the document. The 320 px journal is the
  // floor in practice, with seven strings on it.
  check("every surface the sweep read had text on it",
    thinnest.sampled >= 3,
    `${thinnest.surface} at ${thinnest.regime} offered ${thinnest.sampled} elements with text`);
  // GUI-123: the same claim for the half of the app the text-node walk
  // cannot see. A sweep that read no controls would pass this section in
  // silence, which is the shape of failure this whole block is written
  // against — so the sample is asserted before the finding is.
  const controlsRead = legibility.controls.reduce((total, n) => total + n, 0);
  check("the sweep reached the form controls, whose text is not in a text node",
    controlsRead >= 8, `${controlsRead} control value(s)/placeholder(s) measured`);
  check("the legibility sweep saw the app, not a fragment of it",
    legibility.surfaces.reduce((total, item) => total + item.sampled, 0) >= 400,
    `${legibility.surfaces.reduce((total, item) => total + item.sampled, 0)} readable elements across `
      + `${legibility.surfaces.length} surfaces`);
  // THE assertion. GUI-120's `.operation` was 0 px wide inside a summary
  // that was the right size, on a card that was the right size, in a pane
  // that was the right size.
  const unexpected = legibility.blank.filter((entry) => !knownOpen(entry));
  const reproduced = new Set(legibility.blank.map((entry) => knownOpen(entry)).filter(Boolean));
  check("every element carrying text is painted in a box that text can be read in",
    unexpected.length === 0,
    `${unexpected.length} painted at zero: ${legibilityDetail(unexpected)}`);
  // The other direction, so an exception cannot outlive the defect it
  // names. GUI-122 is what it was written for and GUI-122 emptied it:
  // the bench pane and the cabinet pane both scroll now, so all three
  // entries stopped reproducing and all three were deleted. The
  // machinery stays. An empty list is not a dead check — it is the claim,
  // asserted rather than assumed, that this sweep currently carries no
  // standing exceptions at all.
  check("and no recorded exception outlives the defect it names",
    reproduced.size === KNOWN_OPEN.length,
    `${reproduced.size} of ${KNOWN_OPEN.length} recorded instances still reproduce`
      + ` — delete from KNOWN_OPEN whichever no longer does`);
  check("and no such box is narrower than a single character of it",
    legibility.squeezed.length === 0,
    `${legibility.squeezed.length} squeezed: ${legibilityDetail(legibility.squeezed)}`);

  console.log("");
  let servedDoctored = 0;
  const { server: engineless, origin: mismatched } = await serve(PAYLOAD, {
    handleRequest: async (request, response) => {
      if (!/\/kerotakis_wasm\.js$/.test(new URL(request.url, "http://x").pathname)) return false;
      servedDoctored += 1;
      const module = await readFile(join(PAYLOAD, "kerotakis_wasm.js"), "utf8");
      response.writeHead(200, { "content-type": "text/javascript" });
      // Guarded: if a future wasm-bindgen stops exporting the class under
      // this name the rig must fail the checks below rather than fail to
      // PARSE, which would take the whole engine down and produce a
      // different bug than the one being reproduced.
      response.end(`${module}\n// An engine from before the catalog endpoint existed.\ntry { delete Lab.prototype.catalog; } catch { /* not this shape any more */ }\n`);
      return true;
    },
  });
  try {
    await viewport(1440, 900);
    await page.goto(`${mismatched}/app/`);
    await page.evaluate(`localStorage.setItem("kerotakis.locale", "de");
      localStorage.setItem("kerotakis.mode.v1", "story");
      localStorage.setItem("kerotakis.console.v1", "hidden");`);
    await page.goto(`${mismatched}/app/`);
    await openBench();
    check("the rig served its own copy of the engine module", servedDoctored > 0,
      `${servedDoctored} intercepted`);

    // Bounded, and this is where that is asserted: an app that retried
    // forever would sit here until the timeout with nothing to show. The
    // policy is three asks and at most 1.6 s of waiting, so 30 s is slack
    // for a cold wasm boot rather than patience with a spinner.
    const spoke = await waitFor(page,
      `Boolean(document.querySelector('[data-status="cabinet-silent"]'))`, { timeout: 30000 });
    check("the journal says the cabinet did not answer, rather than waiting forever", spoke === true);

    const notice = JSON.parse(await page.evaluate(`(() => {
      const notes = [...document.querySelectorAll('[data-status="cabinet-silent"]')];
      return JSON.stringify({
        count: notes.length,
        text: notes[0]?.textContent.trim() ?? "",
        icons: notes.filter((note) => note.querySelector('.status-mark')).length,
      });
    })()`));
    // Once per episode. Five call sites reporting five identical notices
    // down the journal is its own defect.
    check("it says so once, not once per caller", notice.count === 1, `${notice.count} notices`);
    check("it is marked as session bookkeeping, like a save that failed", notice.icons === 1);
    // In the reader's language, through t(). An English sentence here is a
    // missing German row, which is invisible to every coverage count.
    check("it is in the reader's language", /Vorratsschrank/.test(notice.text), notice.text);
    // The reason is the diagnostic: without it the journal says a
    // deployment is broken without saying how.
    check("it carries the engine's own reason", /catalog/i.test(notice.text), notice.text);

    await settle();
    // Story opens on the "unlocked" scope, whose filter asks `available` —
    // which answers no for everything while the catalogue is silent. So
    // the first thing a Story learner meets here is an EMPTY shelf, and
    // before this it blamed the filter: "nothing on the shelf matches",
    // over a cabinet of 188 bottles.
    const empty = await page.evaluate(
      `document.querySelector('nav.shelf-pane li.none')?.textContent.trim() ?? ""`);
    check("an empty Story shelf blames the cabinet rather than the filter",
      /Vorratsschrank/.test(empty) && /nicht geantwortet/.test(empty), empty || "no empty-state line");

    // And with the whole cabinet showing, the bottles themselves. Story
    // gates materials, so these rows ARE locked — correctly, because
    // nothing has said they are reachable. What #599 left was the sentence
    // underneath, which said "not yet" and meant "not ever".
    await page.evaluate(`(() => {
      const chips = [...document.querySelectorAll('nav.shelf-pane [role="radio"]')];
      chips[chips.length - 1]?.click();
    })()`);
    await settle();
    const stranded = JSON.parse(await page.evaluate(`(() => {
      const rows = [...document.querySelectorAll('nav.shelf-pane ul li')]
        .filter((item) => item.offsetParent && !item.classList.contains('none'));
      rows[0]?.querySelector('button.species')?.click();
      return JSON.stringify({ rows: rows.length });
    })()`));
    check("the whole cabinet is reachable through the scope chips", stranded.rows > 0,
      `${stranded.rows} rows`);
    await settle();
    const note = JSON.parse(await page.evaluate(`(() => {
      const notes = [...document.querySelectorAll('nav.shelf-pane .stock-lock:not(.depleted-note)')];
      return JSON.stringify({ count: notes.length, text: notes[0]?.textContent.trim() ?? "" });
    })()`));
    check("the bottle says the cabinet did not answer, not that it is still checking",
      note.count === 1 && /nicht geantwortet/.test(note.text), note.text || `${note.count} notes`);
    check("and it still invents no milestone", !/\b0\b/.test(note.text), note.text);
  } finally {
    engineless.close();
  }
/* -- I18N-12: the engine answers in the reader's language ------------
 *
 * Everything else about a translation can be checked without a browser:
 * a key set, a placeholder set, a lint. None of that reaches the
 * ENGINE's half, which is a TOML compiled into wasm and reachable only
 * by running a command — so it went unverified until someone loaded the
 * page, and what they found was not one bug but three:
 *
 *   * 83 rows still addressed the reader as `vous`, through the VERB,
 *     where no pronoun existed for a grep to find;
 *   * the shelf showed French names the parser refused;
 *   * `ajouter v1` answered `usage: add <vessel> …`.
 *
 * Every test in the suite was passing throughout. So this drives the
 * real engine in the browser, once per shipped language, and it reads
 * the languages off the catalogue directory rather than naming them —
 * a fourth language is covered by existing, which is the property the
 * rest of the i18n surface already has and this check must not lack.
 */
try {
  const { readdir } = await import("node:fs/promises");
  const catalogues = (await readdir(new URL("../crates/kerotakis-core/i18n/", import.meta.url)))
    .filter((name) => name.endsWith(".toml"))
    .map((name) => name.replace(/\.toml$/, ""));
  check("there is more than one language to check", catalogues.length > 0,
    catalogues.join(", ") || "no catalogues found");

  for (const code of catalogues) {
    const toml = await readFile(
      new URL(`../crates/kerotakis-core/i18n/${code}.toml`, import.meta.url), "utf8");
    // `[script-verb]` maps a canonical verb to this language's words for
    // it, first one first. The bench must accept the first one.
    const verbs = Object.fromEntries(
      (toml.match(/^\[script-verb\][\s\S]*?(?=\n\[)/m)?.[0] ?? "")
        .split("\n")
        .map((line) => line.match(/^([a-z_]+) = "([^"]+)"/))
        .filter(Boolean)
        .map((hit) => [hit[1], hit[2].split(",")[0].trim()]));
    const add = verbs.add;
    const species = (toml.match(/^water = "([^"]+)"/m) ?? [])[1];
    if (!add || !species) {
      check(`${code}: the catalogue names a verb for \`add\` and a word for water`,
        false, `add=${add ?? "-"} water=${species ?? "-"}`);
      continue;
    }

    await viewport(1440, 900);
    await page.evaluate(`(() => {
      localStorage.setItem("kerotakis.locale", ${JSON.stringify(code)});
      localStorage.setItem("kerotakis.mode.v1", "sandbox");
      localStorage.setItem("kerotakis.console.v1", "shown");
    })()`);
    await page.goto(`${origin}/app/`);
    await openBench();
    await waitFor(page, `Boolean(document.querySelector('form.bar input'))`, { timeout: 60000 });

    const run = async (line) => {
      await page.evaluate(`(() => {
        const box = document.querySelector("form.bar input");
        const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set;
        setter.call(box, ${JSON.stringify(line)});
        box.dispatchEvent(new Event("input", { bubbles: true }));
      })()`);
      // Validation is a round trip to the engine, so `.problem` is empty
      // for a moment after the keystroke. One `settle()` was enough for
      // German and not for French, which is what a race looks like when
      // you only run two languages: wait for a verdict to APPEAR, and
      // only call it empty after the line has had real time to fail.
      const read = async () =>
        JSON.parse(await page.evaluate(
          `JSON.stringify(document.querySelector(".problem")?.textContent?.trim() ?? "")`));
      for (let tries = 0; tries < 20; tries += 1) {
        const verdict = await read();
        if (verdict) return verdict;
        await settle();
      }
      return "";
    };

    // 1. The language's own verb and its own word for water, together.
    //    Either half failing leaves a learner typing English.
    const refusal = await run(`${add} v1 ${species} 100mL`);
    check(`${code}: \`${add} v1 ${species}\` is a command this bench accepts`,
      refusal === "", refusal);
    if (refusal === "") {
      await page.evaluate(`document.querySelector("form.bar")?.requestSubmit()`);
      await new Promise((resolve) => setTimeout(resolve, 5000));
      // 2. And the answer comes back composed in that language. The look
      //    line is the engine's own prose, not a catalogue lookup the
      //    shell could have done.
      const look = JSON.parse(await page.evaluate(`(() => {
        const el = document.querySelector(".journal") ?? document.querySelector("main");
        return JSON.stringify(el?.innerText ?? "");
      })()`));
      const english = /\b(the liquid is|the beaker is empty|there is nothing to see)\b/i.test(look);
      check(`${code}: the engine's observation is not English`, !english,
        english ? look.split("\n").find((line) => /the liquid is/i.test(line)) ?? "" : "");
    }

    // 3. And the line that says what to do next names the verb the
    //    learner typed, not the canonical English one.
    // The line is `Aufruf: zugeben <Gefäß> …` now — the framing word and
    // the metavariables follow the reader too, so `startsWith("usage: ")`
    // stopped being true the moment that landed. What has to hold is
    // that the learner's verb is in it and the canonical one is not.
    const usage = await run(`${add} v1`);
    check(`${code}: a usage line names \`${add}\`, not \`add\``,
      usage.includes(add) && !usage.includes("usage: add"),
      usage);
  }
} catch (error) {
  console.error(`UX quality (engine language): ${error.stack ?? error.message}`);
  failures++;
}

} catch (error) {
  console.error(`UX quality: ${error.stack ?? error.message}`);
  failures++;
} finally {
  await page.close?.();
  server.close();
}

console.log(failures ? `\n${failures} UX quality check(s) failed` : "\nUX quality gates passed");
process.exit(failures ? 1 : 0);
