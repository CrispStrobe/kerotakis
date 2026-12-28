#!/usr/bin/env node
/** Optional post-deploy check. One clean browser per public installation. */
import assert from "node:assert/strict";
import { once } from "node:events";
import http from "node:http";
import net from "node:net";
import { browser, waitFor } from "./lib/headless.mjs";

const sites = {
  vercel: "https://kerotakis-web-payload.vercel.app",
  pages: "https://crispstrobe.github.io/kerotakis",
};

// Page-level CDP emulation can leave service workers online. Give only
// this browser a loopback proxy. Tunnel TLS to one origin without decoding
// it, then shut the listener and every existing connection before reloading.
async function connection(hostname) {
  const sockets = new Set();
  const server = http.createServer((_, res) => res.writeHead(403).end());
  let tunnels = 0;
  server.on("connect", (req, client, head) => {
    if (req.url !== hostname + ":443") return client.destroy();
    const upstream = net.connect(443, hostname, () => {
      tunnels++;
      client.write("HTTP/1.1 200 Connection established\r\n\r\n");
      if (head.length) upstream.write(head);
      client.pipe(upstream).pipe(client);
    });
    for (const socket of [client, upstream]) {
      sockets.add(socket);
      socket.on("error", () => socket.destroy());
      socket.on("close", () => {
        sockets.delete(socket);
        client.destroy();
        upstream.destroy();
      });
    }
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  return {
    args: ["--disable-quic", "--proxy-server=http://127.0.0.1:" + server.address().port],
    disconnect() {
      if (server.listening) server.close();
      for (const socket of sockets) socket.destroy();
      return tunnels;
    },
  };
}

// The worker ignores search strings on cache hits, so a cache-busting
// query on the home page proves nothing. rest.html always bypasses it.
const control = `fetch("../rest.html", { cache: "no-store" })
  .then(r => r.status, () => "disconnected")`;

async function check(base) {
  const url = base + "/app/";
  const network = await connection(new URL(base).hostname);
  let page;
  const timer = setTimeout(() => {
    console.error("Timed out checking " + url);
    process.exit(1); // headless.mjs reaps the browser on exit
  }, 300000);
  try {
    page = await browser({ extraArgs: network.args });
    await page.goto(url);
    assert(await waitFor(page, 'navigator.serviceWorker.controller?.state === "activated"',
      { timeout: 150000, step: 750 }), "service worker did not activate");
    assert.equal(await page.evaluate(control), 200, "online control failed");
    const cache = await page.evaluate(`(async () => {
      localStorage.setItem("kerotakis.mode.v1", "sandbox");
      localStorage.setItem("kerotakis.locale", "en");
      localStorage.setItem("kerotakis.console.v1", "shown");
      return (await caches.keys()).filter(name => name.startsWith("kero-"));
    })()`);
    assert.equal(cache.length, 1, "expected one deployment cache");
    assert(network.disconnect() > 0, "browser did not use the test connection");
    await page.goto("about:blank");
    await page.goto(url);
    assert.equal(await page.evaluate("location.href"), url);
    assert.equal(await page.evaluate(control), "disconnected", "network still reachable");
    assert.equal(await page.evaluate("navigator.serviceWorker.controller?.scriptURL"), base + "/sw.js");
    const engine = await page.evaluate(`(async () => {
      const url = new URL("../kerotakis_wasm_bg.wasm", location.href);
      if (!await caches.match(url)) throw Error("module missing from Cache Storage");
      const bytes = await (await fetch(url)).arrayBuffer();
      if (!WebAssembly.validate(bytes)) throw Error("invalid offline WebAssembly");
      const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
      return { bytes: bytes.byteLength, sha256: Array.from(hash, b => b.toString(16).padStart(2, "0")).join("") };
    })()`);

    // A cached document can render even when the engine fails to start.
    const count = 'document.querySelectorAll(".bench .vessel").length';
    assert(await waitFor(page, `${count} > 0 && document.querySelector("form.bar input:enabled")`,
      { timeout: 60000 }), "offline bench did not start");
    const before = await page.evaluate(count);
    await page.evaluate(`(() => {
      const input = document.querySelector("form.bar input");
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(input, "new beaker");
      input.dispatchEvent(new Event("input", { bubbles: true }));
      input.form.requestSubmit();
    })()`);
    assert(await waitFor(page, `${count} === ${before + 1}`), "offline command failed");
    console.log(JSON.stringify({ url, cache: cache[0], engine, vessels: before + 1 }));
  } finally {
    network.disconnect();
    await page?.close();
    clearTimeout(timer);
  }
}

const selected = process.argv.slice(2);
if (selected.some(site => !Object.hasOwn(sites, site))) {
  console.error("usage: node tools/test-live-offline.mjs [vercel] [pages]");
  process.exit(2);
}
for (const site of new Set(selected.length ? selected : Object.keys(sites))) {
  try {
    await check(sites[site]);
  } catch (error) {
    console.error(site, error);
    process.exitCode = 1;
  }
}
