/**
 * Prove the German build is actually German (I18N-1, I18N-2, GUI-087).
 *
 * The shell degrades silently by design: `t()` returns its English key
 * when the dictionary has no answer, and `tEngine()` falls back per
 * field. That is the right behaviour — a missing string should never
 * blank a label — and it is exactly why a coverage count is not proof.
 * `tools/codex-locale-lint.py` can report 100% while the map still
 * renders English, because the map's German lives in a different file
 * keyed by a de-slugged identifier, and nothing but a browser knows
 * whether those keys match what the component actually asks for.
 *
 * So this loads the real page in German and reads the rendered text.
 *
 * Usage: node tools/test-i18n-render.mjs <payload-dir>
 */
import { serve, browser, waitFor } from "./lib/headless.mjs";

const PAYLOAD = process.argv[2];
if (!PAYLOAD) {
  console.error("usage: node tools/test-i18n-render.mjs <payload-dir>");
  process.exit(2);
}

let failures = 0;
const check = (name, ok, detail = "") => {
  console.log(`   ${ok ? "ok  " : "FAIL"}  ${name}${detail ? `  ${detail}` : ""}`);
  if (!ok) failures++;
};

const { server, origin } = await serve(PAYLOAD);
const page = await browser();

/* A stated width, rather than whatever Chrome happens to default to.
 * Several of the surfaces read below choose their shape by media query —
 * the concept map is a graph beside its activities above 47.5rem and an
 * accordion under it — so a gate that never says how wide it is is a gate
 * whose selectors depend on a browser default. */
await page.cdp.send("Emulation.setDeviceMetricsOverride", {
  width: 1280, height: 900, deviceScaleFactor: 1, mobile: false,
}, page.sessionId);

/** Click the first button whose visible text matches, or return false. */
const clickByText = (re) =>
  page.evaluate(`(() => {
    const b = [...document.querySelectorAll('button')]
      .find((el) => ${re}.test((el.textContent || "").trim()));
    if (!b) return false;
    b.click();
    return true;
  })()`);

/** The map and the toolbox both live inside the utilities drawer. */
const openUtilities = () =>
  page.evaluate(`(() => {
    const b = document.querySelector('button[aria-controls="lab-file-actions"]');
    if (!b) return false;
    b.click();
    return true;
  })()`);

try {
  // Choose German before the app boots: the shell reads this key on
  // startup, so setting it afterwards would test the switcher instead of
  // the translation.
  await page.goto(`${origin}/app/`);
  await page.evaluate(`window.localStorage.setItem("kerotakis.locale", "de")`);
  await page.goto(`${origin}/app/`);

  const ready = await waitFor(page, `document.querySelector('main .bench-pane')`, { timeout: 60000 });
  if (!ready) throw new Error("the bench never appeared");

  check(
    "the document declares German",
    (await page.evaluate(`document.documentElement.lang`)) === "de",
  );

  // The shell chrome the owner reads first: the register dropdown, the
  // language code, and the collapse controls on both side panels. Each
  // asks the dictionary under a key that a rename would silently break.
  const chrome = JSON.parse(await page.evaluate(`(() => {
    const dial = document.querySelector('.dial select');
    const locale = document.querySelector('.locale select');
    return JSON.stringify({
      levels: [...(dial?.options ?? [])].map((option) => option.textContent.trim()),
      dialName: dial?.getAttribute('aria-label') ?? "",
      localeShows: locale?.options[locale.selectedIndex]?.textContent?.trim() ?? "",
      localeName: locale?.getAttribute('aria-label') ?? "",
      collapse: [...document.querySelectorAll('.panel-collapse')]
        .map((button) => button.getAttribute('aria-label')),
    });
  })()`));
  check("the register dropdown offers its three levels in German",
    chrome.levels.length === 3 && /Ansehen|Messen|Modellieren/.test(chrome.levels.join(" ")),
    chrome.levels.join(" / "));
  check("the register dropdown is named in German", /Detailstufe/.test(chrome.dialName), chrome.dialName);
  check("the language switcher shows the code and names the language in German",
    chrome.localeShows === "DE" && /^Sprache/.test(chrome.localeName),
    `${chrome.localeShows} — ${chrome.localeName}`);
  check("both side panels offer a German collapse control",
    chrome.collapse.length === 2 && chrome.collapse.every((name) => /einklappen/.test(name || "")),
    chrome.collapse.join(" / "));

  // ---- the map -------------------------------------------------------
  // Its node labels are the case that motivated this file: they come from
  // the dictionary via a de-slugged concept id, so a rename on either
  // side breaks them without breaking anything else.
  check("the bench menu opens", (await openUtilities()) === true);
  // The command bar is ready before the independently fetched codex export.
  // Until that fetch resolves the map button is intentionally absent, so
  // clicking immediately is a race against the network/filesystem rather
  // than a localization assertion.
  const mapAvailable = await waitFor(
    page,
    `[...document.querySelectorAll('button')]
       .some((el) => /^Karte$/.test((el.textContent || "").trim()))`,
    { timeout: 30000 },
  );
  check("the map becomes available", mapAvailable === true);
  check("the map opens", (await clickByText("/^Karte$/")) === true);

  const nodes = await waitFor(page, `document.querySelectorAll('button.node').length > 0`,
                              { timeout: 30000 });
  check("the map draws its nodes", nodes === true);
  if (!nodes) console.log("      (the concept checks below did not run)");

  if (nodes) {
    const labels = JSON.parse(await page.evaluate(
      `JSON.stringify([...document.querySelectorAll('button.node')]
         .map((n) => (n.childNodes[0]?.textContent ?? "").trim()).filter(Boolean))`));
    check("the map has concepts", labels.length > 20, `${labels.length} nodes`);

    // A label that fell through renders as its own English words, so look
    // for those rather than for the absence of German.
    const english = labels.filter((l) =>
      /^(acids|bases|activity|buffers|solubility|equilibrium|catalysis|electrolysis|titration|activation energy|ionic strength)$/i
        .test(l));
    check("no concept fell back to English", english.length === 0, english.slice(0, 5).join(", "));

    const german = labels.filter((l) => /[äöüßÄÖÜ]|ung\b|keit\b|heit\b|säure|Gleichgewicht/i.test(l));
    check("the concepts read as German", german.length >= 10, `${german.length} clearly German`);
  }

  // ---- the toolbox ---------------------------------------------------
  // GUI-087's purpose and validity come from the *engine*, through
  // tEngine(), not the dictionary — a different path that fails on its own.
  // Reload rather than hunt for a close button: the map is a full overlay,
  // and a stale one leaves ITS nav in the DOM for the next query to find —
  // which is how the first version of this test reported seven relations
  // while the toolbox had never opened.
  await page.goto(`${origin}/app/`);
  await waitFor(page, `document.querySelector('main .bench-pane')`, { timeout: 60000 });
  await openUtilities();
  check("the toolbox opens", (await clickByText("/^Werkzeugkasten$/")) === true);

  const listed = await waitFor(page, `document.querySelectorAll('nav button').length >= 7`,
                               { timeout: 30000 });
  check("the engine lists its seven relations", listed === true);

  if (listed) {
    await page.evaluate(`document.querySelectorAll('nav button')[0].click()`);
    await waitFor(page, `document.querySelector('.equation')`, { timeout: 10000 });

    const purpose = await page.evaluate(`document.querySelector('.purpose')?.textContent?.trim() ?? ""`);
    const validity = await page.evaluate(`document.querySelector('.validity')?.textContent?.trim() ?? ""`);
    const source = await page.evaluate(`document.querySelector('.source')?.textContent?.trim() ?? ""`);

    check("the relation says what it is for", purpose.length > 20, JSON.stringify(purpose.slice(0, 50)));
    check("the relation says where it holds", validity.length > 20, JSON.stringify(validity.slice(0, 50)));
    check("the purpose is in German", /[äöüßÄÖÜ]|\b(die|der|das|wie|einer)\b/.test(purpose));
    check("the validity carries its label", /Wo sie gilt/.test(validity));
    // GUI-096: the citation is shown before anything is computed, so a
    // learner can check the claim rather than take it. A year is the part
    // that makes it checkable.
    check("the relation names its source", /\b1[89]\d\d\b/.test(source), JSON.stringify(source.slice(0, 60)));
    check("the source carries its label", /Woher sie stammt/.test(source));
  }

  // ---- the experiment prose -------------------------------------------
  // The part that was English while every counter read 100%. It travels a
  // different road from the map's labels: not the shell dictionary, but
  // the JSON the codex crate exports, through typed structs that dropped
  // every `_de` field they were not told about.
  await page.goto(`${origin}/app/`);
  await waitFor(page, `document.querySelector('main .bench-pane')`, { timeout: 60000 });
  // The library is a stop on the world map, and the map is a destination
  // now rather than the doorway — the brand mark is the way there.
  await page.evaluate(`document.querySelector('button.brand')?.click()`);
  await waitFor(page, `document.querySelector('dialog.world')`, { timeout: 10000 });
  check("the research library opens", (await clickByText("/Forschungsbibliothek/")) === true);

  const grouped = await waitFor(page,
    `document.querySelectorAll('dialog.panel article').length > 0`, { timeout: 20000 });
  // A section that quietly skips is a section that reports success without
  // testing anything, which is how the catalogue stayed English through a
  // green run of this very file. Not finding the list is a failure.
  check("the catalogue renders its list", grouped === true);
  if (grouped) {
    // The list is a WINDOW: only the rows near the viewport are in the
    // DOM, so counting `article` elements stopped being a question about
    // the library and became one about the viewport. What the list CLAIMS
    // about its size is `aria-setsize` — the same number a screen reader
    // is told — and that is what this check was always asking.
    const claimed = await page.evaluate(
      `Number(document.querySelector('dialog.panel .cards article')?.getAttribute('aria-setsize') ?? 0)`);
    const drawn = await page.evaluate(`document.querySelectorAll('dialog.panel .cards article').length`);
    check("the catalogue lists its experiments", claimed > 50, `${claimed} entries, ${drawn} drawn`);
    check("the catalogue draws a window of them, not all of them",
          drawn > 0 && drawn < claimed, `${drawn} of ${claimed} in the DOM`);

    // A card that actually carries a script: the register prose and the
    // prediction below only exist for those.
    //
    // It has to be REACHED now rather than picked out of the DOM, because
    // a card seven hundred rows down is not in the DOM until something
    // brings it there — which is the whole point of the box above the
    // list. Typing the canonical English id works in every locale, so
    // this also proves the German build's search still reaches it. No
    // fallback to "whatever card happens to be drawn": that is how this
    // file's own comment says the catalogue once stayed English through a
    // green run.
    await page.evaluate(`(() => {
      const box = document.querySelector('dialog.panel input.filter');
      if (!box) return;
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")
        .set.call(box, "strong base");
      box.dispatchEvent(new Event("input", { bubbles: true }));
    })()`);
    const reached = await waitFor(page,
      `!!document.querySelector('dialog.panel article[data-id="strong-base"]')`, { timeout: 20000 });
    check("the search reaches a card the window had not drawn", reached === true);
    await page.evaluate(
      `document.querySelector('dialog.panel article[data-id="strong-base"] button.details')?.click()`);
    const detail = 'dialog.panel:has(.prose)';
    await waitFor(page, `document.querySelector('${detail}')`, { timeout: 20000 });

    const title = await page.evaluate(`document.querySelector('${detail} header h2')?.textContent?.trim() ?? ""`);
    const prose = await page.evaluate(`document.querySelector('${detail} .prose')?.textContent?.trim() ?? ""`);
    check("the entry has a German title", /[äöüßÄÖÜ]|^(Starke|Der|Die|Das|Ein|Eine)\b/.test(title),
          JSON.stringify(title.slice(0, 40)));
    check("the register prose is written", prose.length > 60, `${prose.length} chars`);
    // Look for English function words rather than for German characters: a
    // German sentence may happen to contain none, but an English one will
    // almost always contain one of these.
    check("the register prose is not English",
          !/\b(the|and|with|that|which|water is|this liquid)\b/i.test(prose),
          JSON.stringify(prose.slice(0, 60)));

    // The predict tab: question and options come through the export's
    // typed structs, which is where they were being dropped.
    await clickByText("/vorhersagen|predict/i");
    await waitFor(page, `document.querySelector('.question')`, { timeout: 20000 });
    const question = await page.evaluate(`document.querySelector('.question')?.textContent?.trim() ?? ""`);
    const options = JSON.parse(await page.evaluate(
      `JSON.stringify([...document.querySelectorAll('button.option')].map((b) => b.textContent.trim()))`));
    check("the prediction asks in German",
          question.length > 20 && !/\b(the|what will|goes into)\b/i.test(question),
          JSON.stringify(question.slice(0, 55)));
    check("the answers are offered in German",
          options.length > 1 && !options.some((o) => /\b(is not|so the|cannot|because)\b/i.test(o)),
          JSON.stringify(options.slice(0, 2)));
  }

  // ---- the journal and the vessel line --------------------------------
  // Engine prose: composed in Rust out of fragments, so neither the shell
  // dictionary nor the codex `_de` keys can reach it. This is also the
  // only place the DECIMAL is checked end to end — the engine writes
  // 11,0686 because it knows the locale while the number is still a
  // float, and no layer downstream of it could.
  // The `kero>` line is off by default and remembered in localStorage, so
  // ask for it the way the utilities menu does and reload into it. The
  // bench is entered directly; there is no chooser left to click through.
  await page.evaluate(`window.localStorage.setItem("kerotakis.console.v1", "shown")`);
  await page.goto(`${origin}/app/`);
  await waitFor(page, `document.querySelector('main .bench-pane')`, { timeout: 60000 });
  const barReady = await waitFor(page,
    `!!document.querySelector('form.bar input') &&
     !document.querySelector('form.bar input').disabled`, { timeout: 60000 });
  check("the bench takes commands", barReady === true);

  if (barReady) {
    // At startup the dial promises an observation. Previously a command
    // could beat the opening register to the engine and get a quantitative
    // line by accident. Verify the first result before asking for numbers.
    const addWater = async (ml) => {
      await page.evaluate(`(() => {
        const input = document.querySelector('form.bar input');
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")
          .set.call(input, "add v1 water ${ml}mL");
        input.dispatchEvent(new Event("input", { bubbles: true }));
        input.form.requestSubmit();
      })()`);
      await waitFor(page, `!document.querySelector('form.bar input').disabled`, { timeout: 60000 });
    };
    check("the dial opens on the observation level",
      await page.evaluate(`document.querySelector('.dial select')?.value === "lv1"`));
    await addWater(1);
    check("the first command gets a German observation at that level",
      await waitFor(page, `[...document.querySelectorAll('.feed p.line')].some(row =>
        /Du gibst.*Wasser.*v1/.test(row.textContent))`, { timeout: 10000 }));
    await page.evaluate(`(() => {
      const dial = document.querySelector('.dial select');
      dial.value = "lv2";
      dial.dispatchEvent(new Event("change", { bubbles: true }));
    })()`);
    check("the dial switches to measurements",
      await waitFor(page, `document.querySelector('.dial select:enabled')?.value === "lv2"
        && !document.querySelector('form.bar input').disabled`, { timeout: 10000 }));
    await addWater(200);

    // Feed renders the vessel as a child chip and removes its `v1:`
    // prefix from the prose. A leaf-only page scan can never find that
    // line: the chip is a leaf, but the observation beside it is not.
    // Read the actual observation for v1, excluding its chip. Waiting
    // for that observation also covers the render after busy clears;
    // neither the wait nor the selector assumes a German translation.
    const addedJournalLine = `(() => {
      for (const row of document.querySelectorAll('.feed p.line')) {
        if (row.querySelector('.vessel-chip')?.textContent?.trim() !== "v1") continue;
        const prose = row.cloneNode(true);
        prose.querySelector('.vessel-chip')?.remove();
        const text = (prose.textContent || "").trim();
        if (/^\\+/.test(text)) return text;
      }
      return "";
    })()`;
    const added = await waitFor(page, `Boolean(${addedJournalLine})`, { timeout: 60000 });
    check("the journal renders the addition", added === true);
    const journal = await page.evaluate(addedJournalLine);
    check("the journal names the species in German", /Wasser/.test(journal),
          JSON.stringify(journal.slice(0, 50)));
    check("the journal counts with a decimal comma", /,\d/.test(journal) && !/\.\d/.test(journal),
          JSON.stringify(journal.slice(0, 50)));

    // The vessel summary lives behind the dock's measurement-tools button.
    // Use its accessible contract: the visible label changed when Details
    // became a real instrument drawer, while the title still identifies the
    // action and selected vessel unambiguously.
    const openedMeasurements = await page.evaluate(`(() => {
      const b = [...document.querySelectorAll('button')].find((el) =>
        /Messgeräte|Messwerkzeuge|measurement tools/i.test(
          [el.textContent, el.getAttribute('title'), el.getAttribute('aria-label')]
            .filter(Boolean).join(' '),
        ));
      if (!b) return false;
      b.click();
      return true;
    })()`);
    check("the selected vessel opens its measurement tools", openedMeasurements === true);
    await waitFor(page, `(() => {
      const t = [...document.querySelectorAll('*')].filter((n) => !n.children.length)
        .map((n) => (n.textContent || "").trim());
      return t.some((x) => /^v1 \\(/.test(x));
    })()`, { timeout: 20000 });
    const vessel = await page.evaluate(`(() => {
      const t = [...document.querySelectorAll('*')].filter((n) => !n.children.length)
        .map((n) => (n.textContent || "").trim());
      return t.find((x) => /^v1 \\(/.test(x)) ?? "";
    })()`);
    check("the vessel line names its glassware in German", /Becherglas/.test(vessel),
          JSON.stringify(vessel.slice(0, 56)));
    check("the vessel line is not English", !/\(beaker\)|mL liquid|open to atmosphere/.test(vessel));
    check("the vessel line measures with commas", /25,\d/.test(vessel), JSON.stringify(vessel.slice(0, 40)));
  }
} catch (err) {
  console.error(`i18n render: ${err.stack ?? err.message}`);
  failures++;
} finally {
  await page.close?.();
  server.close();
}

console.log(failures ? `\n${failures} check(s) failed` : "\nthe German build renders German");
process.exit(failures ? 1 : 0);
