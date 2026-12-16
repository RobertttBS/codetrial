import { after, before, test } from "node:test";
import assert from "node:assert/strict";

import { parseCoachingCardMessage } from "../../web/lib.js";
import {
  DEFAULT_RUNTIME_CONFIG,
  launchChromium,
  loadInterview,
  startStaticServer,
} from "./source.js";
import { grant, openInterview } from "./interview-fixture.js";

let browser = null;
let server = null;
let base = "";

before(async () => {
  browser = await launchChromium();
  if (!browser) return;
  ({ server, base } = await startStaticServer({
    runtimeConfig: DEFAULT_RUNTIME_CONFIG,
  }));
});

after(async () => {
  await browser?.close();
  await new Promise((closed) => (server ? server.close(closed) : closed()));
});

test("parseCoachingCardMessage validates coaching_card control payloads", () => {
  assert.deepEqual(
    parseCoachingCardMessage({
      type: "coaching_card",
      target: "  Let us initialize a hash map.  ",
    }),
    { target: "Let us initialize a hash map." },
  );
  assert.deepEqual(
    parseCoachingCardMessage({ type: "coaching_card", target: null }),
    { target: null },
  );
  assert.deepEqual(
    parseCoachingCardMessage({ type: "coaching_card", target: "   " }),
    { target: null },
  );
  assert.equal(
    parseCoachingCardMessage({ type: "coaching_card", target: 42 }),
    null,
  );
  assert.equal(parseCoachingCardMessage({ type: "coaching_card" }), null);
  assert.equal(
    parseCoachingCardMessage({ type: "framework_state", phases: [] }),
    null,
  );
});

test("receiveControl updates #coach-card only while live and ignores captions", async (t) => {
  const captions = await import(`../../web/captions.js?coach=${Date.now()}`);
  const nodes = {
    coachCard: { hidden: true },
    coachCardTarget: { textContent: "" },
    coachCardStatus: { textContent: "" },
    captionsBar: { hidden: true },
    captionsText: { textContent: "" },
  };
  captions.initCaptions({ nodes });
  t.mock.timers.enable({ apis: ["setTimeout"] });

  const state = { phase: "live" };
  const { receiveControl } = loadInterview(
    ["applyCoachingCard", "receiveControl"],
    {
      state,
      nodes,
      parseCoachingCardMessage,
    },
  );
  const encode = (payload) => new TextEncoder().encode(JSON.stringify(payload));
  const sentence = "Let us initialize a hash map to count each value.";

  receiveControl(encode({ type: "coaching_card", target: sentence }));
  assert.equal(nodes.coachCard.hidden, false);
  assert.equal(nodes.coachCardTarget.textContent, sentence);
  assert.equal(
    nodes.coachCardStatus.textContent,
    `Say it like this: ${sentence}`,
  );

  captions.updateCaptions("you", "I open a hash map", "you-1");
  t.mock.timers.tick(300);
  assert.equal(nodes.captionsText.textContent, "[You]: I open a hash map");
  assert.equal(nodes.coachCard.hidden, false);
  assert.equal(nodes.coachCardTarget.textContent, sentence);

  receiveControl(encode({ type: "coaching_card", target: null }));
  assert.equal(nodes.coachCard.hidden, true);
  assert.equal(nodes.coachCardTarget.textContent, "");
  assert.equal(nodes.coachCardStatus.textContent, "");

  state.phase = "ending";
  receiveControl(encode({ type: "coaching_card", target: sentence }));
  assert.equal(nodes.coachCard.hidden, true);
});

test("interview page shows coaching card, keeps it across candidate captions, and hides on null", async (t) => {
  if (!browser) return t.skip("playwright chromium unavailable");
  const page = await openInterview(
    { browser, base, voiceOnly: true },
    t,
    "problem=chargeback-pair-match&language=javascript",
    (route) =>
      route.fulfill({
        json: grant("chargeback-pair-match", "coaching-card"),
      }),
  );
  await page.locator("#audio-heard").click();
  await page.locator("#camera-skip").click();
  await page.locator("#audio-check-join").click();
  await page.locator("#editor:not([disabled])").waitFor();
  await page.waitForFunction(() =>
    window.roomPublicationSettled?.includes("integrity"),
  );

  const card = page.locator("#coach-card");
  const target = page.locator("#coach-card-target");
  assert.equal(await card.isHidden(), true);

  const sentence = "Next, I advance the right pointer by one step.";
  await page.evaluate((text) => {
    const payload = new TextEncoder().encode(
      JSON.stringify({ type: "coaching_card", target: text }),
    );
    for (const handler of window.roomEvents.DataReceived) {
      handler(
        payload,
        { identity: "agent-test", kind: "AGENT" },
        undefined,
        "control",
      );
    }
  }, sentence);

  const status = page.locator("#coach-card-status");
  assert.equal(await status.getAttribute("role"), "status");
  assert.equal(await status.evaluate((node) => node.closest("[hidden]")), null);
  await card.waitFor({ state: "visible" });
  assert.equal(await status.textContent(), `Say it like this: ${sentence}`);
  assert.equal(await target.textContent(), sentence);

  await page.evaluate(async () => {
    const captions = await import("/captions.js");
    captions.updateCaptions(
      "you",
      "Next I move right pointer one step",
      "you-coach-1",
    );
  });
  await page.waitForFunction(() =>
    document
      .querySelector("#captions-text")
      ?.textContent?.includes("[You]: Next I move right pointer one step"),
  );
  assert.equal(await card.isVisible(), true);
  assert.equal(await target.textContent(), sentence);

  await page.evaluate(() => {
    const payload = new TextEncoder().encode(
      JSON.stringify({ type: "coaching_card", target: null }),
    );
    for (const handler of window.roomEvents.DataReceived) {
      handler(
        payload,
        { identity: "agent-test", kind: "AGENT" },
        undefined,
        "control",
      );
    }
  });
  await card.waitFor({ state: "hidden" });
  assert.equal(await target.textContent(), "");
});
