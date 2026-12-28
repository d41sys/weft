// Opens every page of the gallery's web build in headless Chrome, and fails when one does not come
// up or writes a warning or an error in the console (a panic and a shader the browser refuses are
// both written there):
//
//   scripts/build-web.sh debug
//   node scripts/check-web.mjs target/web/gallery            # every page
//   node scripts/check-web.mjs target/web/gallery map color  # these pages
//
// It needs Chrome (the one `CHROME` names, else the installed one) and no package. On Linux the
// GPU is Chrome's software one, so it runs on a machine that has none.

import { spawn } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const [dir, ...only] = process.argv.slice(2);
if (!dir) {
  console.error("usage: node scripts/check-web.mjs <the directory of the web build> [<page id> ..]");
  process.exit(2);
}

/** How long the app has to start, and a page to come up, in ms: a software GPU is slow. */
const START = 120_000;
const PAGE = 20_000;

// The entries as the source has them. The app says how many it has, which is compared below, so an
// entry this does not read is not passed over in silence.
const catalog = readFileSync(new URL("../gallery/src/catalog.rs", import.meta.url), "utf8");
const entries = [...catalog.matchAll(/\be\(\s*"([^"]+)",\s*"([^"]+)",\s*Group::(\w+)/g)].map(
  ([, id, title, group]) => ({ id, title, group }),
);
const components = entries.filter((e) => e.group !== "Engine").length;
const unknown = only.filter((id) => !entries.some((e) => e.id === id));
if (unknown.length) {
  console.error(`no catalog entry: ${unknown.join(", ")}`);
  process.exit(2);
}
const pages = only.length ? entries.filter((e) => only.includes(e.id)) : entries;

// The build, with the accessibility tree kept from the start: it is where a page can be read.
const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".png": "image/png" };
const server = createServer((request, response) => {
  const name = new URL(request.url, "http://localhost").pathname.slice(1) || "index.html";
  try {
    let body = readFileSync(join(dir, name));
    if (name === "index.html") {
      body = body.toString().replace('<canvas id="weft"', '$& data-a11y="on"');
    }
    response.writeHead(200, { "content-type": types[extname(name)] ?? "application/octet-stream" });
    response.end(body);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const address = `http://127.0.0.1:${server.address().port}/index.html`;

const installed = {
  darwin: "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  linux: "google-chrome",
};
// ANGLE, which Chrome puts the page together with, has to be the software one by its own name: over
// Vulkan it asks for a surface a machine with no screen does not have, and Chrome's GPU process
// ends again and again, with every WebGPU device in it.
const software = [
  "--enable-features=Vulkan",
  "--use-angle=swiftshader",
  "--use-vulkan=swiftshader",
  "--use-webgpu-adapter=swiftshader",
  "--enable-unsafe-swiftshader",
  "--disable-vulkan-surface",
];
const profile = mkdtempSync(join(tmpdir(), "weft-web-"));
const chrome = spawn(
  process.env.CHROME ?? installed[process.platform] ?? "chrome",
  [
    "--headless=new",
    "--remote-debugging-pipe",
    `--user-data-dir=${profile}`,
    "--no-first-run",
    "--no-default-browser-check",
    "--enable-unsafe-webgpu",
    ...(process.platform === "linux" ? software : []),
    "about:blank",
  ],
  { stdio: ["ignore", "ignore", "ignore", "pipe", "pipe"] },
);

// Chrome's protocol: a JSON message with a zero byte after it, each way.
const waiting = new Map();
/** What the console said since it was last emptied. */
let said = [];
let last = 0;
let rest = Buffer.alloc(0);
const gone = (why) => {
  for (const { fail } of waiting.values()) fail(new Error(why));
  waiting.clear();
};
chrome.on("error", (e) => gone(`Chrome did not start: ${e.message}`));
chrome.on("exit", (code) => gone(`Chrome ended (${code})`));
chrome.stdio[3].on("error", () => {});
chrome.stdio[4].on("data", (part) => {
  rest = Buffer.concat([rest, part]);
  for (let end; (end = rest.indexOf(0)) >= 0; rest = rest.subarray(end + 1)) {
    hear(JSON.parse(rest.subarray(0, end)));
  }
});

function hear({ id, result, error, method, params }) {
  if (id) {
    const call = waiting.get(id);
    waiting.delete(id);
    if (error) call?.fail(new Error(error.message));
    else call?.done(result);
  } else if (method === "Runtime.consoleAPICalled" && ["error", "warning", "assert"].includes(params.type)) {
    said.push(params.args.map((a) => a.value ?? a.description).join(" "));
  } else if (method === "Runtime.exceptionThrown") {
    const { text, exception } = params.exceptionDetails;
    said.push(exception?.description ?? text);
  } else if (method === "Log.entryAdded" && params.entry.level === "error") {
    said.push(params.entry.text);
  } else if (method === "Inspector.targetCrashed") {
    said.push("the tab crashed");
    gone("the tab crashed");
  }
}

function send(method, params = {}, sessionId) {
  return new Promise((done, fail) => {
    waiting.set(++last, { done, fail });
    chrome.stdio[3].write(`${JSON.stringify({ id: last, method, params, sessionId })}\0`);
  });
}

let session;
const page = (method, params) => send(method, params, session);

async function evaluate(expression) {
  const { result, exceptionDetails } = await page("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
  });
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
  return result.value;
}

/** Waits until `expression` is true in the page; false when it is not after `time` ms. */
async function until(expression, time) {
  for (const end = Date.now() + time; Date.now() < end; await sleep(30)) {
    if (await evaluate(expression)) return true;
    if (said.length) return false;
  }
  return false;
}

/** The first thing the console said, which is the cause of the rest, without its stack. */
function cause() {
  if (!said.length) return "it did not come up, and the console says nothing";
  const lines = said[0].split("\n").filter((line) => line.trim() && !/^\s+at /.test(line));
  const more = said.length > 1 ? [`(and ${said.length - 1} more after it)`] : [];
  return [...lines, ...more].join("\n  ");
}

const shows = (title) =>
  `[...document.querySelectorAll('h1, [role="heading"]')]
     .some((h) => (h.getAttribute("aria-label") ?? h.textContent) === ${JSON.stringify(title)})`;
const drawn = "new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(() => done(true))))";

/** Loads the app afresh, on its first page. */
async function load() {
  await page("Page.navigate", { url: "about:blank" });
  said = [];
  await page("Page.navigate", { url: address });
  if (!(await until(shows(entries[0].title), START))) {
    throw new Error(`the gallery did not start: ${cause()}`);
  }
}

async function run() {
  const { product } = await send("Browser.getVersion");
  const { targetInfos } = await send("Target.getTargets");
  const { targetId } = targetInfos.find((t) => t.type === "page");
  ({ sessionId: session } = await send("Target.attachToTarget", { targetId, flatten: true }));
  for (const domain of ["Page", "Runtime", "Log", "Inspector"]) await page(`${domain}.enable`);
  // Tall, as what is out of the window is not drawn, and its shaders are not compiled.
  await page("Emulation.setDeviceMetricsOverride", { width: 1300, height: 3000, deviceScaleFactor: 1, mobile: false });

  await load();
  // A canvas gives the context it has: another kind is null.
  if (!(await evaluate(`document.getElementById("weft").getContext("webgpu") !== null`))) {
    throw new Error("the gallery draws with WebGL2: this Chrome gave it no WebGPU, whose shaders are to be checked");
  }
  const count = await evaluate(`document.body.textContent.match(/(\\d+) components/)?.[1]`);
  if (Number(count) !== components) {
    throw new Error(`the gallery has ${count} components, and ${components} were read from catalog.rs`);
  }
  console.log(`${product}, WebGPU, ${pages.length} pages`);

  const failed = [];
  let before = entries[0].id;
  for (const entry of pages) {
    let up;
    try {
      await evaluate(`location.hash = ${JSON.stringify(entry.id)}`);
      up = await until(shows(entry.title), PAGE);
      if (up) {
        await evaluate(drawn);
        await sleep(100);
      }
    } catch (e) {
      said.push(e.message);
    }
    if (!up || said.length) {
      failed.push(entry.id);
      console.error(`FAIL ${entry.id} (after ${before}): ${cause()}`);
      // A panic ends the app, so the rest is read from a new one.
      await load();
      before = entries[0].id;
    } else {
      before = entry.id;
    }
  }
  if (failed.length) throw new Error(`${failed.length} of ${pages.length} pages failed: ${failed.join(", ")}`);
  console.log(`${pages.length} pages opened, with nothing in the console`);
}

const start = Date.now();
try {
  await run();
} catch (e) {
  console.error(e.message);
  process.exitCode = 1;
}
console.log(`${((Date.now() - start) / 1000).toFixed(0)} s`);
server.close();
server.closeAllConnections();
const ended = new Promise((done) => (chrome.exitCode === null && chrome.pid ? chrome.once("exit", done) : done()));
chrome.kill();
await ended;
rmSync(profile, { recursive: true, force: true, maxRetries: 5 });
