// Browser smoke test: loads the running site in headless Chromium and checks what only a real
// browser can see — that the wasm client hydrates without errors, in the language the server
// rendered, under the Content-Security-Policy the server sent.
//
// Usage: node smoke.mjs [base-url]   (default http://localhost:8080)
//
// A CSP refusal, a hydration panic or a failed module load all surface as a console error or an
// uncaught page error, so any of those fails the run.

import { chromium } from "playwright";

const base = process.argv[2] ?? "http://localhost:8080";
const failures = [];
const fail = (message) => {
  failures.push(message);
  console.error(`FAIL: ${message}`);
};

/**
 * Opens `path` in a fresh context with `locale` (which sets `Accept-Language`), waits for the
 * client to hydrate, and returns the page with every console error and page error it produced.
 * `storedLang`, when given, is the language a previous visit left in `localStorage`.
 */
async function open(browser, path, locale, storedLang) {
  const context = await browser.newContext({ locale });
  if (storedLang) {
    await context.addInitScript((lang) => localStorage.setItem("lang", lang), storedLang);
  }
  const page = await context.newPage();
  const errors = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(message.text());
  });
  page.on("pageerror", (error) => errors.push(error.message));
  await page.goto(`${base}${path}`, { waitUntil: "networkidle" });
  // Hydration is done once the client has attached its listeners; the palette shortcut is
  // one of them, so opening the palette proves the client is live.
  await page.keyboard.press("Control+k");
  const palette = await page
    .waitForSelector(".cmdk-modal", { timeout: 15_000 })
    .then(() => true)
    .catch(() => false);
  if (palette) await page.keyboard.press("Escape");
  return { context, page, errors, palette };
}

async function check(browser, label, path, locale, expectedLang, storedLang) {
  const { context, page, errors, palette } = await open(browser, path, locale, storedLang);
  try {
    if (!palette) fail(`${label}: the client never became interactive (⌘K opened nothing)`);
    for (const error of errors) fail(`${label}: ${error}`);
    // The masthead mirrors the client's active language onto <html lang>, so a client that
    // hydrated in a different language than the server rendered shows up here.
    const lang = await page.evaluate(() => document.documentElement.lang);
    if (lang !== expectedLang) {
      fail(`${label}: hydrated as '${lang}', the server rendered '${expectedLang}'`);
    } else {
      console.log(`ok: ${label} hydrates as '${lang}' with no console errors`);
    }
  } finally {
    await context.close();
  }
}

/**
 * Opens the palette a second time on one page and presses the arrow keys. A browser honours
 * `autofocus` on an inserted element only once per page, so the second open is the one that left
 * focus on the page and let the arrows scroll it instead of moving the selection.
 */
async function checkPaletteArrows(browser) {
  const label = "palette arrows";
  const { context, page, errors, palette } = await open(browser, "/", "en-US");
  try {
    if (!palette) {
      fail(`${label}: the palette never opened`);
      return;
    }
    await page.keyboard.press("Control+k");
    // Focus arrives from the field's mount handler after the modal is in the DOM, so wait for
    // focus itself; a regression times out here instead of racing the first key press.
    const focused = await page
      .waitForFunction(
        () => document.activeElement?.getAttribute("role") === "combobox",
        null,
        { timeout: 5_000 },
      )
      .then(() => true)
      .catch(() => false);
    for (const error of errors) fail(`${label}: ${error}`);
    if (!focused) {
      fail(`${label}: the search field never took focus on the second open`);
      return;
    }
    const before = await page.evaluate(() => window.scrollY);
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("ArrowDown");
    const state = await page.evaluate(() => ({
      focused: document.activeElement?.getAttribute("role"),
      active: document.querySelector('[role="combobox"]')?.getAttribute("aria-activedescendant"),
      scrollY: window.scrollY,
    }));
    if (state.focused !== "combobox") {
      fail(`${label}: focus is on '${state.focused}', not the search field`);
    } else if (state.active !== "cmdk-opt-2") {
      fail(`${label}: the selection is '${state.active}' after two presses, not 'cmdk-opt-2'`);
    } else if (state.scrollY !== before) {
      fail(`${label}: the page scrolled from ${before} to ${state.scrollY}`);
    } else {
      console.log(`ok: ${label} move the selection, not the page`);
    }
  } finally {
    await context.close();
  }
}

const browser = await chromium.launch();
try {
  await checkPaletteArrows(browser);
  await check(browser, "English /", "/", "en-US", "en");
  // Twice in fresh contexts (no cookie): the second request is answered from the server's
  // page memo, whose render never ran — the case that used to hydrate a German page in English.
  await check(browser, "German / (first)", "/", "de-DE", "de");
  await check(browser, "German / (cached)", "/", "de-DE", "de");
  await check(browser, "?lang=de", "/?lang=de", "en-US", "de");
  // A language stored by an earlier visit must not override the one the server rendered.
  await check(browser, "?lang=de over stored en", "/?lang=de", "en-US", "de", "en");
  await check(browser, "/licenses", "/licenses", "en-US", "en");
  await check(browser, "/legal/imprint", "/legal/imprint", "de-DE", "de");
} finally {
  await browser.close();
}

if (failures.length > 0) {
  console.error(`${failures.length} browser check(s) failed`);
  process.exit(1);
}
console.log("All browser smoke tests passed.");
