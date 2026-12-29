/**
 * Exercise the moving liquid, the still scene it starts from and returns to,
 * and the command path, in Chrome.
 *
 * GUI-137 replaced the droplet overlay this gate was written for. What it
 * asks is unchanged: the live picture uses the engine's colour inside the
 * engine's fill bounds, on one persistent canvas, and activity that follows
 * other activity is not cut short by it. It now also asks that the live and
 * the still picture are the same picture where one hands over to the other,
 * and that a pour moves glass, stream and level together.
 */
import assert from "node:assert/strict";
import { serve, browser, waitFor } from "./lib/headless.mjs";
import { checkFoamVideo } from "./lib/foam-video-check.mjs";

const payload = process.argv[2];
if (!payload) throw new Error("usage: node tools/test-fluid-rendering.mjs <payload-dir>");
const { server, origin } = await serve(payload);
let page;
const requirePage = async (expression, message, timeout = 20000) => {
  assert(await waitFor(page, expression, { timeout, step: 25 }), message);
};

const command = async (line) => {
  await page.evaluate(`(() => {
    const box = document.querySelector("form.bar input");
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(box, ${JSON.stringify(line)});
    box.dispatchEvent(new Event("input", { bubbles: true }));
  })()`);
  await requirePage(`document.querySelector("form.bar input")?.value === ${JSON.stringify(line)} &&
    !document.querySelector("form.bar input")?.disabled`, "command entry did not become ready");
  await page.evaluate(`document.querySelector("form.bar").requestSubmit()`);
};

const canvas = (id = 0) => `document.querySelector('[data-vessel-id="${id}"] canvas[data-liquid-motion]')`;
const live = (id = 0) => `${canvas(id)}?.dataset.liquidMotion === "live"`;

/** The region the canvas covers, as `LiquidFx.svelte` states it. */
const REGION = { x: -12, y: -34, w: 124, h: 168 };

/** Canvas pixels in the liquid, above it and below the vessel, with the SVG's own numbers. */
const audit = () => page.evaluate(`JSON.stringify((() => {
  const vessel = document.querySelector('[data-vessel-id="0"]');
  const layer = vessel?.querySelector('.scene-liquid-layer');
  const canvas = ${canvas()};
  if (!layer || canvas?.dataset.liquidMotion !== "live") return null;
  const y = Number(layer.getAttribute('y')), height = Number(layer.getAttribute('height'));
  const context = canvas.getContext('2d');
  const at = (px, py) => [...context.getImageData(
    Math.floor((px - ${REGION.x}) / ${REGION.w} * canvas.width),
    Math.floor((py - ${REGION.y}) / ${REGION.h} * canvas.height), 1, 1).data];
  // Swirl lines under a drawing unit wide pass over any one pixel while the
  // liquid turns: the median of a patch is the liquid between them.
  const patch = (px, py) => {
    const seen = [];
    for (let dx = -4; dx <= 4; dx += 1) for (let dy = -4; dy <= 4; dy += 1) seen.push(at(px + dx, py + dy));
    return [0, 1, 2, 3].map((k) => seen.map((c) => c[k]).sort((a, b) => a - b)[seen.length >> 1]);
  };
  return { sameCanvas: canvas === window.fluidCanvasBefore,
    colour: layer.getAttribute('data-srgb').split(',').map(Number),
    stillHidden: getComputedStyle(layer).opacity === "0",
    liquid: patch(34, y + height * 0.45), // away from the falling stream and the hollow
    air: at(34, y - 12),
    below: at(34, 133),
    liquidY: y };
})())`).then(JSON.parse);

/** What a reader sees at these viewBox points, screen pixels. */
const seen = async (points) => {
  const before = await page.evaluate(live());
  const { data } = await page.cdp.send("Page.captureScreenshot", { format: "png" }, page.sessionId);
  const after = await page.evaluate(live());
  const pixels = JSON.parse(await page.evaluate(`(async () => {
    const image = await createImageBitmap(await (await fetch("data:image/png;base64,${data}")).blob());
    const box = document.querySelector('[data-vessel-id="0"] .glassbtn > svg').getBoundingClientRect();
    const sheet = new OffscreenCanvas(image.width, image.height).getContext("2d");
    sheet.drawImage(image, 0, 0);
    const k = image.width / innerWidth;
    return JSON.stringify(${JSON.stringify(points)}.map(([x, y]) => [...sheet.getImageData(
      Math.floor((box.left + x / 100 * box.width) * k), Math.floor((box.top + y / 140 * box.height) * k), 1, 1).data]));
  })()`));
  return { live: before && after, resting: !before && !after, pixels };
};

const far = (a, b) => Math.max(...a.slice(0, 3).map((value, i) => Math.abs(value - b[i])));

/** The liquid's own colour under the depth ramp every liquid gets, no more. */
const checkFrame = (result, when) => {
  assert(result, `${when}: no live frame to read`);
  assert(result.sameCanvas, `${when}: animation replaced its live canvas`);
  assert(result.stillHidden, `${when}: the still liquid shows through the moving one`);
  assert(result.liquid[3] > 200, `${when}: the liquid was not painted (${result.liquid})`);
  assert(far(result.liquid, result.colour) <= 24,
    `${when}: painted ${result.liquid}, engine ${result.colour}`);
  // Above the surface there is glass and nothing else: a tint, not a liquid.
  assert(result.air[3] < 60, `${when}: animation painted empty headspace (${result.air})`);
  assert.equal(result.below[3], 0, `${when}: animation painted below the vessel`);
};

async function freshBench() {
  await page.goto(`${origin}/privacy.html`);
  await page.evaluate(`(() => {
    localStorage.clear();
    localStorage.setItem("kerotakis.mode.v1", "sandbox");
    localStorage.setItem("kerotakis.locale", "en");
    localStorage.setItem("kerotakis.console.v1", "shown");
  })()`);
  await page.goto(`${origin}/app/`);
  await requirePage(`document.querySelector("form.bar input") && ${canvas()}`, "bench did not boot", 60000);
}

try {
  page = await browser();
  await freshBench();
  await page.evaluate(`window.fluidCanvasBefore = ${canvas()}`);
  await command("add v1 food_colour_blue 100mL");
  await requirePage(`document.querySelector('[data-vessel-id="0"] .scene-liquid-layer')`, "the material did not produce a liquid layer");
  await requirePage(live(), "an accepted addition was not animated");

  // Hand-over: the last moving picture and the first still one, on screen.
  const y = await page.evaluate(`Number(document.querySelector('.scene-liquid-layer').getAttribute('y'))`);
  assert(y > 80, "100mL unexpectedly occupies the whole beaker");
  const points = [[34, y + 12], [62, y + 14], [34, y - 14], [62, y - 30]];
  let moving = null;
  let still = null;
  for (let i = 0; i < 400 && !still; i += 1) {
    const shot = await seen(points);
    if (shot.live) moving = shot.pixels;
    if (shot.resting) still = shot.pixels;
  }
  assert(moving && still, "the liquid never came to rest");
  moving.forEach((pixel, i) => assert(far(pixel, still[i]) <= 4,
    `the picture jumps at the hand-over: ${points[i]} was ${pixel}, is ${still[i]}`));
  assert.equal(await page.evaluate(`${canvas()}.getContext('2d').getImageData(0, 0, ${canvas()}.width, ${canvas()}.height).data.some(Boolean)`),
    false, "the resting layer left paint behind");
  console.log("Fluid rendering: the moving and the still liquid agree where they meet");

  await command("stir v1 100rpm 1s");
  await requirePage(`${live()} && getComputedStyle(document.querySelector('.scene-liquid-layer')).opacity === "0"`,
    "the running canvas never painted the accepted liquid");
  await new Promise((resolve) => setTimeout(resolve, 200));
  checkFrame(await audit(), "stirring");
  console.log("Fluid rendering: live canvas, accepted scene colour and fill boundaries pass");

  // The first stir lasts 1 s and spins down for 0.7 s; the second starts in
  // the spin-down and has to outlive the moment the first would have ended.
  await new Promise((resolve) => setTimeout(resolve, 900));
  assert(await page.evaluate(live()), "the first stir ended before it spun down");
  await command("stir v1 120rpm 2s");
  await new Promise((resolve) => setTimeout(resolve, 1300));
  checkFrame(await audit(), "superseding stir");
  console.log("Fluid rendering: a superseded animation cannot hide replacement activity");

  await requirePage(`${canvas()}.dataset.liquidMotion === "rest"`, "replacement animation never finished");
  // Reproduce the backing store a slow device is left with. Keep the node:
  // the next run must restore its actual dimensions.
  const size = JSON.parse(await page.evaluate(`JSON.stringify([${canvas()}.width, ${canvas()}.height])`));
  await page.evaluate(`(() => { window.fluidCanvasBefore.width = 34; window.fluidCanvasBefore.height = 48; })()`);
  await command("stir v1 100rpm 1s");
  await requirePage(live(), "a run after economy mode never started");
  await new Promise((resolve) => setTimeout(resolve, 200));
  assert.deepEqual(JSON.parse(await page.evaluate(`JSON.stringify([${canvas()}.width, ${canvas()}.height])`)), size,
    "a new run did not restore its canvas backing store");
  checkFrame(await audit(), "economy restart");
  console.log("Fluid rendering: a new run restores the canvas after economy mode");
  await requirePage(`${canvas()}.dataset.liquidMotion === "rest"`, "the restarted animation never finished");

  // A pour: the glass goes to the other one, and the level waits for it.
  await command("new beaker");
  await requirePage(canvas(1), "no second beaker");
  await page.evaluate(`(() => { window.rocked = false; new MutationObserver(() => {
    window.rocked ||= Boolean(document.querySelector('.glassbtn.pouring'));
  }).observe(document.body, { subtree: true, attributes: true, attributeFilter: ["class"] }); })()`);
  await command("decant v1 v2 0.5");
  await requirePage(`document.querySelector('[data-vessel-id="1"].awaiting-pour')`, "the target did not wait for the stream");
  await requirePage(`(() => {
    const source = document.querySelector('[data-vessel-id="0"] .glassbtn');
    const angle = new DOMMatrix(getComputedStyle(source).transform);
    const lip = document.querySelector('.pour-stage .stream')?.getBoundingClientRect();
    const mouth = document.querySelector('[data-vessel-id="1"] .glassbtn > svg')?.getBoundingClientRect();
    return Math.atan2(angle.b, angle.a) > 0.6 && lip?.height > 20
      && lip.left > mouth.left && lip.right < mouth.right;
  })()`, "the glass was not tipped over the target with a stream inside its mouth");
  // The stream leaves from the lip, on this screen and at this moment.
  const gap = await page.evaluate(`(() => {
    const svg = document.querySelector('[data-vessel-id="0"] .glassbtn > svg');
    const rim = svg.querySelector('.glass-rim');
    const lip = new DOMPoint(rim.cx.baseVal.value + rim.rx.baseVal.value, rim.cy.baseVal.value).matrixTransform(rim.getScreenCTM());
    const stream = document.querySelector('.pour-stage .stream').getBoundingClientRect();
    return Math.hypot(lip.x - (stream.left + 2), lip.y - stream.top);
  })()`);
  assert(gap < 10, `the stream starts ${gap.toFixed(1)} px from the lip it leaves`);
  assert(await page.evaluate(`[...document.querySelectorAll('.vessel-position:has(.receiving) .placement-controls')]
    .every(control => getComputedStyle(control).pointerEvents === "none")`),
    "placement controls cover the receiver while pouring");
  await requirePage(`!document.querySelector('.awaiting-pour') && ${live(1)}`, "the stream never arrived");
  await requirePage(`!document.querySelector('.pour-stage .stream')?.getAttribute('d')
    && !document.querySelector('[data-vessel-id="0"] .glassbtn').style.transform
    && !(${live(0)}) && !(${live(1)})`, "the glass was not set back");
  console.log("Fluid rendering: a pour carries the glass, lands in the target and is set back");
  // The still picture's gesture must not follow while the effect lives on.
  await new Promise((resolve) => setTimeout(resolve, 900));
  assert.equal(await page.evaluate(`window.rocked`), false, "a glass that was carried rocked on the spot afterwards");

  // Two pours from one glass, the second asked for while the first runs.
  await command("new beaker");
  await requirePage(canvas(2), "no third beaker");
  await page.evaluate(`(() => {
    window.pours = { seen: [], both: false };
    const look = () => {
      const lines = [...document.querySelectorAll('.pour-stage')].filter((stage) => stage.querySelector('.stream').getAttribute('d'));
      window.pours.both ||= lines.length > 1;
      const into = lines[0]?.dataset.pourInto;
      if (into && window.pours.seen.at(-1) !== into) window.pours.seen.push(into);
      requestAnimationFrame(look);
    };
    look();
  })()`);
  await command("decant v1 v2 0.5");
  await command("decant v1 v3 0.5");
  await requirePage(`window.pours.seen.length === 2 && !document.querySelector('.pour-stage')
    && !document.querySelector('.awaiting-pour')`, "the second pour did not follow the first", 15000);
  assert.deepEqual(JSON.parse(await page.evaluate(`JSON.stringify(window.pours)`)), { seen: ["1", "2"], both: false },
    "two pours from one glass were not taken in turn");
  console.log("Fluid rendering: a second pour from the same glass waits for the first");

  // A reading appears by the glass without moving it.
  const standing = `JSON.stringify([...document.querySelectorAll('.vessel .glassbtn > svg')].map((svg) => Math.round(svg.getBoundingClientRect().y)))`;
  const before = await page.evaluate(standing);
  await command("measure v1 balance");
  await requirePage(`document.querySelector('.instrument-readout')`, "no reading appeared");
  assert.equal(await page.evaluate(standing), before, "a measurement moved the glass");
  console.log("Fluid rendering: a measurement leaves the glass where it stands");

  // Switch while a transfer is aloft. This must release the transform,
  // settle the receiver and discard the queued carry without a page reload.
  await command("decant v2 v3 0.25");
  await requirePage(`document.querySelector('[data-vessel-id="1"] [data-carried-by]')`, "no glass in flight");
  await command("decant v2 v1 0.25");
  await requirePage(`document.querySelectorAll('.pour-stage[data-pour-from="1"]').length === 2`,
    "there was no queued pour to settle");
  await page.cdp.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] }, page.sessionId);
  const resting = `!document.querySelector('.pour-stage, .awaiting-pour, [data-carried-by], canvas[data-liquid-motion="live"]')
    && !document.querySelector('[data-vessel-id="1"] .glassbtn').style.transform`;
  await requirePage(resting, "turning off motion left a glass in the air or stale paint", 1200);
  await page.cdp.send("Emulation.setEmulatedMedia", { features: [] }, page.sessionId);
  await new Promise(resolve => setTimeout(resolve, 210));
  assert(await page.evaluate(resting), "turning motion back on resumed a completed pour");
  console.log("Fluid rendering: a change in motion preference settles a pour and leaves it settled");

  // A fresh bench with reduced motion goes straight to the engine's answer.
  await page.cdp.send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-reduced-motion", value: "reduce" }] }, page.sessionId);
  await freshBench();
  await page.evaluate(`(() => { window.moved = false; new MutationObserver(() => {
    window.moved ||= Boolean(document.querySelector('canvas[data-liquid-motion="live"], .pour-stage'));
  }).observe(document.body, { subtree: true, childList: true, attributes: true }); })()`);
  await command("add v1 food_colour_blue 100mL");
  await requirePage(`document.querySelector('[data-vessel-id="0"] .scene-liquid-layer')`, "no liquid with reduced motion");
  await command("new beaker");
  await requirePage(canvas(1), "no second beaker with reduced motion");
  await command("decant v1 v2 0.5");
  await requirePage(`document.querySelector('[data-vessel-id="1"] .scene-liquid-layer')`, "no transfer with reduced motion");
  await new Promise((resolve) => setTimeout(resolve, 800));
  assert.equal(await page.evaluate(`window.moved`), false, "reduced motion still moved the liquid or the glass");
  console.log("Fluid rendering: reduced motion shows the result and moves nothing");

  await page.cdp.send("Emulation.setEmulatedMedia", { features: [] }, page.sessionId);
  await freshBench();
  await command("new beaker");
  await requirePage(canvas(1), "missing receiver");
  await command("add v1 water 100mL");
  await command("add v1 dish_soap 10mL");
  await command("stir v1 500rpm 2s");
  await requirePage(`document.querySelector('[data-vessel-id="0"] .foam-state')`, "stirring did not produce a head");
  await command("decant v1 v2 0.5");
  await requirePage(`document.querySelector(".aloft") &&
    document.querySelector(".pour-stage .stream-film")?.getAttribute("d")`, "wet bubbles did not travel on the stream");
  await requirePage(`!document.querySelector(".pour-stage") &&
    document.querySelectorAll(".foam-state").length === 2`, "the receiver or source lost the entire head");
  console.log("Fluid rendering: stirred foam travels with the dose and remains in both glasses");

  const watchFirstDrain = `
    const watch = new MutationObserver(() => {
      const heads = [...document.querySelectorAll("[data-foam-overflow-l]")];
      if (heads.length !== 2) return;
      const spill = heads.map(head => Number(head.dataset.foamOverflowL));
      window.firstSpill ??= spill;
      window.releaseKelvin ??= Object.fromEntries(heads.map(head => {
        const { vesselId, temperatureK } = head.closest("[data-vessel-id]").dataset;
        return [vesselId, Number(temperatureK)];
      }));
      if (spill.every((v, i) => v > 0 && v < window.firstSpill[i])) {
        window.drained = true;
        watch.disconnect();
      }
    });
    watch.observe(document.body, { childList: true, subtree: true, attributeFilter: ["data-foam-overflow-l"] });
  `;

  // Drive the real starter, including the last automatic clock tick. That
  // tick observes drainage well before the first crest has reached the rim.
  // Both renderers must still have the original impulse when it arrives.
  await page.cdp.send("Emulation.setEmulatedMedia", { features: [] }, page.sessionId);
  await freshBench();
  await requirePage(`document.querySelector('[data-starter="toothpaste"]:enabled')`, "starter unavailable");
  await page.evaluate(`(() => {
    const select = document.querySelector(".starters select");
    select.value = "pair";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    ${watchFirstDrain}
    document.querySelector('[data-starter="toothpaste"]').click();
  })()`);
  await requirePage("window.drained", "both flasks must overflow and start to drain", 30000);
  const readFlasks = async () => JSON.parse(await page.evaluate(`JSON.stringify(
    [...document.querySelectorAll(".glassbtn")].map(btn => ({
      bore: Number(btn.querySelector("[data-mouth-mm]")?.dataset.mouthMm),
      id: btn.closest("[data-vessel-id]").dataset.vesselId,
      head: Number(btn.querySelector(".foam-state")?.dataset.foamHeightCm),
      foam: Number(btn.querySelector(".foam-state")?.dataset.foamVolumeL),
      liquid: Number(btn.closest("[data-vessel-id]").dataset.liquidVolumeL),
      releaseK: window.releaseKelvin?.[btn.closest("[data-vessel-id]").dataset.vesselId],
      rise: parseFloat(btn.querySelector(".foam-state")?.style.getPropertyValue("--rise-time")),
      rim: parseFloat(btn.querySelector(".foam-overflow")?.style.getPropertyValue("--rim-time")),
      spill: Number(btn.querySelector("[data-foam-overflow-l]")?.dataset.foamOverflowL),
      speed: Number(btn.querySelector("[data-foam-exit-speed]")?.dataset.foamExitSpeed),
      crest: Number(btn.querySelector("[data-foam-crest]")?.dataset.foamCrest),
    })).sort((a, b) => a.bore - b.bore)
  )`));
  const flasks = await readFlasks();
  assert.equal(flasks.length, 2);
  const [narrow, wide] = flasks;
  assert(narrow.bore > 0 && narrow.bore < wide.bore);
  assert(wide.spill > 0 && Math.abs(narrow.spill - wide.spill) < 1e-6, JSON.stringify(flasks));
  assert(narrow.speed > wide.speed && wide.speed > 0, JSON.stringify(flasks));
  assert(narrow.crest > wide.crest && wide.crest > 0, JSON.stringify(flasks));
  assert(narrow.head > wide.head && wide.head > 0, JSON.stringify(flasks));
  for (const flask of flasks) assert(flask.rise > 0 && flask.rim === flask.rise, JSON.stringify(flask));
  // Equal headroom and equal production fill both vessels in the same
  // presentation time, even though their projections differ in area.
  assert(Math.abs(narrow.rim - wide.rim) < 1 / 60, JSON.stringify(flasks));
  await requirePage(`document.querySelector(".replay-animation")`, "no replay after the final tick");
  await page.evaluate(`(() => {
    window.firstCrest = document.querySelector(".foam-plume");
    document.querySelector(".replay-animation").click();
  })()`);
  await requirePage(`window.firstCrest && !window.firstCrest.isConnected && document.querySelector(".foam-plume")`,
    "replay did not restart the crest");
  assert.deepEqual(await readFlasks(), flasks, "replay changed the amount or timing of the burst");
  console.log("Fluid rendering: equal flask doses, faster narrow crest and repeatable replay");

  // Read the measurements the learner sees and check the actual frames
  // inside the scrolling bench, including the labels and both glass bases.
  for (const [width, height] of [[320, 650], [390, 844], [810, 780], [1280, 800]]) {
    await page.cdp.send("Emulation.setDeviceMetricsOverride",
      { width, height, deviceScaleFactor: 1, mobile: width < 500 }, page.sessionId);
    await requirePage(`window.innerWidth === ${width} &&
      document.querySelectorAll(".foam-comparison tbody tr").length === 2`, "comparison table missing");
    const layout = JSON.parse(await page.evaluate(`JSON.stringify((() => {
      const bench = document.querySelector(".bench").getBoundingClientRect();
      const pane = document.querySelector(".bench-pane").getBoundingClientRect();
      const table = document.querySelector(".foam-comparison");
      const rows = [...table.querySelectorAll("tbody tr")].map(row => {
        const id = row.dataset.vessel;
        const figure = document.querySelector('[data-vessel-id="' + id + '"]');
        const rect = figure.getBoundingClientRect();
        const glass = figure.querySelector(".glassbtn").getBoundingClientRect();
        const label = figure.querySelector(".label").getBoundingClientRect();
        const ask = document.querySelector(".next-ideas .ask")?.getBoundingClientRect();
        const covered = ask && ask.left < label.right && ask.right > label.left
          && ask.top < label.bottom && ask.bottom > label.top;
        return {
          id, left: rect.left, right: rect.right, base: glass.bottom,
          visible: !covered && rect.width > 0 && rect.left >= bench.left && rect.right <= bench.right
            && rect.top >= Math.max(bench.top, pane.top) && rect.bottom <= Math.min(bench.bottom, pane.bottom),
          cells: [...row.querySelectorAll("td")].map(cell => cell.textContent.trim()),
        };
      }).sort((a, b) => a.left - b.left);
      return { rows, fits: table.scrollWidth <= table.clientWidth + 1 };
    })())`));
    const message = width + "px " + JSON.stringify(layout);
    assert(layout.fits && layout.rows.every(row => row.visible), message);
    const [left, right] = layout.rows;
    assert(left.right < right.left && Math.abs(left.base - right.base) < 1, message);
    const rounded = number => new Intl.NumberFormat("en", { maximumFractionDigits: 1 }).format(number);
    for (const flask of flasks) {
      const row = layout.rows.find(item => item.id === flask.id);
      assert.deepEqual(row.cells,
        ["≈ " + Math.round(flask.bore) + " mm", rounded(flask.head) + " cm", rounded(flask.spill * 1000) + " mL"],
        message);
    }
  }
  console.log("Fluid rendering: both glasses and their readings fit phone, tablet and desktop benches");
  // Both shapes are real command arguments. The restored engine and
  // both renderers must agree without the editor being mounted.
  await freshBench();
  await requirePage(`document.querySelector('[data-starter="toothpaste"]:enabled')`, "starter unavailable");
  await page.evaluate(`(() => {
    const select = document.querySelector(".starters select");
    select.value = "custom_pair";
    select.dispatchEvent(new Event("change", { bubbles: true }));
  })()`);
  for (const [index, mouth] of [16, 32].entries()) {
    await requirePage(`document.querySelector('[data-flask-index="${index}"]')`, "flask selector missing");
    await page.evaluate(`document.querySelector('[data-flask-index="${index}"]').click()`);
    await requirePage(`document.querySelector('[data-dimension="mouth"]')`, "flask controls missing");
    await page.evaluate(`(() => {
      for (const [name, value] of Object.entries({mouth:${mouth}, neck:35, shoulder:50})) {
        const input = document.querySelector('[data-dimension="' + name + '"]');
        input.value = String(value);
        input.dispatchEvent(new Event("input", { bubbles: true }));
      }
    })()`);
  }
  await page.evaluate(`(() => {
    ${watchFirstDrain}
    document.querySelector('[data-starter="toothpaste"]').click();
  })()`);
  await requirePage("window.drained", "both adjustable flasks must overflow and drain", 30000);
  const adjusted = await readFlasks();
  await requirePage(`document.querySelector("form.bar input:enabled")`, "final clock tick was not persisted");
  const supportsFoam = await page.evaluate(`(() => {
    const gl = document.createElement('canvas').getContext('webgl2');
    return Boolean(gl && (gl.getExtension('EXT_color_buffer_float') || gl.getExtension('EXT_color_buffer_half_float')));
  })()`);
  if (supportsFoam) {
    await requirePage(`document.querySelectorAll('[data-visual-backend="webgl2"]').length === 2`,
      "supported WebGL2 silently fell back to static foam");
  }
  await requirePage(`document.querySelectorAll(".open-trace").length === 2`, "missing per-vessel clock traces");
  await page.evaluate(`document.querySelector(".open-trace").click()`);
  await requirePage(`document.querySelectorAll("dialog[open] .samples tbody tr").length >= 2`,
    "both the accepted head and the first drainage tick must be recorded");
  await page.cdp.send("Emulation.setDeviceMetricsOverride",
    { width: 320, height: 650, deviceScaleFactor: 1, mobile: true }, page.sessionId);
  assert.deepEqual(await page.evaluate(`(${checkFoamVideo.toString()})()`), {
    calibrated: false, fits: true, frames: 2, heights: [4, 9.5],
    bracket: [0, .25], matched: 2, volumeError: null,
  });
  await page.evaluate(`document.querySelector("dialog[open] .save-trace").closest("dialog").close()`);
  await requirePage(`!document.querySelector(".ruler video")`, "clip survived closing its dialog");
  await page.cdp.send("Emulation.setDeviceMetricsOverride",
    { width: 1280, height: 800, deviceScaleFactor: 1, mobile: false }, page.sessionId);
  console.log("Fluid rendering: a local video yields scaled marks and a timed spill without inventing a volume");
  assert.deepEqual(adjusted.map(r => r.bore), [16, 32]);
  assert(adjusted[0].head > adjusted[1].head && adjusted[0].speed > adjusted[1].speed, JSON.stringify(adjusted));
  // Custom walls exchange different amounts of heat. Check the actual
  // spill of each 250 mL flask before comparing at the same temperature.
  // Existing bubbles drain without re-expanding on later clock ticks.
  const referenceSpill = adjusted.map(({ spill, foam, liquid, releaseK }) => {
    assert(spill > 0 && liquid > 0 && liquid < .25 && releaseK > 0, JSON.stringify(adjusted));
    assert(Math.abs(spill - (foam + liquid - .25)) < 1e-10, JSON.stringify(adjusted));
    return spill + foam * (298.15 / releaseK - 1);
  });
  assert(Math.abs(referenceSpill[0] - referenceSpill[1]) < 1e-6, JSON.stringify(adjusted));
  await page.goto(`${origin}/app/`);
  await requirePage(`document.querySelectorAll('[data-foam-overflow-l]').length === 2`,
    "custom profiles were lost on reload", 60000);
  const restored = await readFlasks();
  assert.deepEqual(restored.map(r => r.bore), [16, 32]);
  assert.deepEqual(restored.map(r => r.head), adjusted.map(r => r.head));
  await page.cdp.send("Emulation.setEmulatedMedia", { features: [
    { name: "prefers-reduced-motion", value: "reduce" },
  ] }, page.sessionId);
  await page.evaluate(`document.querySelector(".file-toggle").click()`);
  await requirePage(`document.querySelectorAll(".theme-button").length >= 2`, "theme controls missing");
  for (const [index, theme] of ["light", "dark"].entries()) {
    await page.evaluate(`document.querySelectorAll(".theme-button")[${index}].click()`);
    await requirePage(`document.documentElement.dataset.theme === "${theme}" &&
      document.querySelectorAll('[data-visual-backend="svg"]').length === 2 &&
      [...document.querySelectorAll(".glassbtn")].every(btn => {
        const light = btn.querySelector(".window-reflection");
        const wet = btn.querySelector(".transmitted-light path");
        return light?.getTotalLength() > 0 && wet?.getTotalLength() > 0 &&
          getComputedStyle(light).fill !== "none" && getComputedStyle(wet).fill !== "none";
      })`, theme + " reduced motion lost the glass or film");
  }
  console.log("Fluid rendering: custom shapes survive engine restore with equal capacity");

} finally {
  await page?.close();
  server.close();
}
