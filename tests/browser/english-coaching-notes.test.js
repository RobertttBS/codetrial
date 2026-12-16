import { after, before, test } from "node:test";
import assert from "node:assert/strict";

import {
  MAX_COACHING_NOTES,
  sanitizeReport,
  unclearLinesOf,
} from "../../web/lib.js";
import {
  FINAL_CODE_NOT_SAVED,
  mountMarkdownCopy,
  reportMarkdown,
  reportMarkup,
} from "../../web/render.js";
import {
  DEFAULT_RUNTIME_CONFIG,
  functionBody,
  launchChromium,
  loadInterview,
  read,
  startStaticServer,
} from "./source.js";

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

function sampleReport(extra = {}) {
  return sanitizeReport({
    codingScore: 86,
    communicationScore: 82,
    decision: "HIRE",
    summary: "Strong hash map solution.",
    codingFeedback: {
      strengths: ["Handled duplicates cleanly."],
      improvements: ["Add boundary test cases."],
    },
    communicationFeedback: {
      strengths: ["Explained invariants clearly."],
      improvements: ["Summarize trade-offs sooner."],
    },
    hintsUsed: 0,
    ...extra,
  });
}

function sampleNotes() {
  return [
    {
      said: "open a hash map | `x` <script>alert(1)</script>",
      phrasing: "Let's initialize a hash map [with] counts.",
      note: 'Use "initialize" instead of "open" for data structures.',
      status: "Practiced live",
    },
    {
      said: "(Asked in Mandarin: \u628A\u53F3\u6307\u6A19\u5F80\u53F3\u79FB\u4E00\u683C)",
      phrasing: "Next, I advance the right pointer by one step.",
      note: "",
      status: "Needs practice",
    },
    {
      said: "# O of n square\nsecond line",
      phrasing: "The time complexity is O(n^2).",
      note: 'Say "n squared".',
      status: "Minor slip (post-session note)",
    },
  ];
}

test("sanitizeReport keeps englishCoachingNotes only when an array and bounds entries", () => {
  const withoutNotes = sampleReport();
  assert.equal(Object.hasOwn(withoutNotes, "englishCoachingNotes"), false);

  const invalidShape = sampleReport({ englishCoachingNotes: "not-an-array" });
  assert.equal(Object.hasOwn(invalidShape, "englishCoachingNotes"), false);

  const empty = sampleReport({ englishCoachingNotes: [] });
  assert.deepEqual(empty.englishCoachingNotes, []);

  const incomplete = sanitizeReport({
    incomplete: true,
    summary: "Timed out.",
    englishCoachingNotes: sampleNotes(),
  });
  assert.equal(incomplete.englishCoachingNotes.length, 3);

  const filtered = sampleReport({
    englishCoachingNotes: [
      ...sampleNotes(),
      "bad-entry",
      { said: "", phrasing: "ok", note: "ok", status: "Practiced live" },
      { said: "ok", phrasing: "ok", note: 123, status: "Practiced live" },
      ...Array.from({ length: MAX_COACHING_NOTES + 5 }, (_, index) => ({
        said: `said-${index}`,
        phrasing: `phrasing-${index}`,
        note: "note",
        status: "Minor slip (post-session note)",
      })),
    ],
  });
  assert.equal(filtered.englishCoachingNotes.length, MAX_COACHING_NOTES);
  assert.equal(
    filtered.englishCoachingNotes[0].said,
    "open a hash map | `x` <script>alert(1)</script>",
  );
  assert.equal(filtered.englishCoachingNotes[1].note, "");
});

test("reportMarkdown and reportMarkup escape English Coaching Notes and hide them when empty or absent", () => {
  const session = (report) => ({
    report,
    problemTitle: "Chargeback Pair Match",
    problemPage: "chargeback-pair-match",
    problemPages: {},
    language: "python",
    code: "def solve():\n    return []\n",
    transcript: [],
    at: "2026-12-17 10:00:00",
    unclearLines: [],
  });

  const offReport = sampleReport();
  const offMarkdown = reportMarkdown(session(offReport));
  const offMarkup = reportMarkup(session(offReport));
  assert.doesNotMatch(offMarkdown, /## English Coaching Notes/);
  assert.doesNotMatch(offMarkup, /English Coaching Notes/);
  assert.doesNotMatch(offMarkup, /data-copy-markdown/);
  assert.doesNotMatch(offMarkup, /Show Markdown/);

  const emptyCoachReport = sampleReport({ englishCoachingNotes: [] });
  const emptyMarkdown = reportMarkdown(session(emptyCoachReport));
  const emptyMarkup = reportMarkup(session(emptyCoachReport));
  assert.doesNotMatch(emptyMarkdown, /## English Coaching Notes/);
  assert.doesNotMatch(emptyMarkup, /English Coaching Notes/);
  assert.match(emptyMarkup, /data-copy-markdown>Copy Markdown/);
  assert.match(emptyMarkup, /<details><summary>Show Markdown<\/summary>/);
  assert.match(emptyMarkup, /<textarea readonly[^>]*data-markdown-preview/);

  const withNotesReport = sampleReport({
    englishCoachingNotes: sampleNotes(),
  });
  const markdown = reportMarkdown(session(withNotesReport));
  assert.match(
    markdown,
    /## English Coaching Notes\n\n\| What you said \/ asked \| Natural interview phrasing \| Coaching note \| Status \|\n\| --- \| --- \| --- \| --- \|\n/,
  );
  assert.ok(
    markdown.includes(
      '| open a hash map \\| \\`x\\` \\<script>alert(1)\\</script> | Let\'s initialize a hash map \\[with] counts. | Use "initialize" instead of "open" for data structures. | Practiced live |',
    ),
    markdown,
  );
  assert.ok(
    markdown.includes(
      '| \\# O of n square second line | The time complexity is O(n^2). | Say "n squared". | Minor slip (post-session note) |',
    ),
    markdown,
  );

  const html = reportMarkup(session(withNotesReport));
  assert.match(html, /<h3>English Coaching Notes<\/h3>/);
  assert.match(html, /<th scope="col">What you said \/ asked<\/th>/);
  assert.match(html, /<th scope="col">Natural interview phrasing<\/th>/);
  assert.match(html, /<th scope="col">Coaching note<\/th>/);
  assert.match(html, /<th scope="col">Status<\/th>/);
  assert.ok(html.includes("&lt;script&gt;alert(1)&lt;/script&gt;"), html);
  assert.doesNotMatch(html, /<script>alert\(1\)<\/script>/);
  assert.match(html, /data-copy-markdown>Copy Markdown/);
  assert.match(html, /<summary>Show Markdown<\/summary>/);
});

test("mountMarkdownCopy populates preview, writes exact markdown to clipboard, and handles errors", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const attributes = new Map();
  const button = {
    addEventListener: (_, listener) => {
      button.click = listener;
    },
    setAttribute: (name, value) => attributes.set(name, value),
    removeAttribute: (name) => attributes.delete(name),
  };
  const status = { textContent: "" };
  const preview = { value: "" };
  const root = {
    querySelector: (selector) =>
      ({
        "[data-copy-markdown]": button,
        "[data-copy-markdown-status]": status,
        "[data-markdown-preview]": preview,
      })[selector] ?? null,
  };

  let current = "# Initial Markdown\n";
  const writes = [];
  let shouldFail = false;
  const sync = mountMarkdownCopy(root, () => current, {
    writeText: async (text) => {
      if (shouldFail) throw new Error("clipboard denied");
      writes.push(text);
    },
  });

  assert.equal(preview.value, "# Initial Markdown\n");
  current = "# Updated Markdown\n";
  sync();
  assert.equal(preview.value, "# Updated Markdown\n");

  await button.click();
  assert.deepEqual(writes, ["# Updated Markdown\n"]);
  assert.equal(status.textContent, "Copied!");
  assert.equal(attributes.has("aria-disabled"), false);
  t.mock.timers.tick(2000);
  assert.equal(status.textContent, "");

  shouldFail = true;
  await button.click();
  assert.match(status.textContent, /Could not copy Markdown/);
  assert.equal(attributes.has("aria-disabled"), false);
});

test("interview renderReport mounts Copy Markdown matching buildMarkdown when coaching notes exist", async () => {
  const report = sampleReport({ englishCoachingNotes: sampleNotes() });
  const button = {
    addEventListener: (_, listener) => {
      button.click = listener;
    },
    setAttribute: () => {},
    removeAttribute: () => {},
  };
  const status = { textContent: "" };
  const preview = { value: "" };
  const reportNode = {
    hidden: true,
    innerHTML: "",
    querySelector: (selector) =>
      ({
        "[data-copy-markdown]": button,
        "[data-copy-markdown-status]": status,
        "[data-markdown-preview]": preview,
      })[selector] ?? null,
    querySelectorAll: () => [],
  };

  const state = {
    phase: "report",
    report,
    language: "python",
    testHistory: [],
    transcript: { values: () => [] },
    categoryComparison: null,
  };
  const clipboardWrites = [];
  const { renderReport, buildMarkdown } = loadInterview(
    ["renderReport", "buildMarkdown"],
    {
      state,
      problem: {
        title: "Chargeback Pair Match",
        page: "chargeback-pair-match",
      },
      nodes: {
        ending: { hidden: false },
        report: reportNode,
      },
      currentCode: () => "def solve():\n    return []\n",
      finalBoardImage: () => undefined,
      exampleBoard: null,
      board: { snapshots: [] },
      unclearLines: () => [],
      unclearLineIds: () => [],
      reportMarkup,
      reportMarkdown,
      mountMarkdownCopy: (root, getMarkdown) =>
        mountMarkdownCopy(root, getMarkdown, {
          writeText: async (text) => {
            clipboardWrites.push(text);
          },
        }),
      loadPageMapWithin: async () => ({}),
      updateCategoryComparison: async () => {},
      Date,
    },
    { stubMissing: true },
  );

  renderReport();
  assert.match(reportNode.innerHTML, /data-copy-markdown>Copy Markdown/);
  assert.match(reportNode.innerHTML, /<summary>Show Markdown<\/summary>/);
  await button.click();
  const capturedMarkdown = buildMarkdown(new Date(), {});
  // Only the timestamp line differs if the clock ticked across seconds; check exact Coaching Notes table and structure.
  assert.equal(clipboardWrites.length, 1);
  assert.equal(preview.value, clipboardWrites[0]);
  assert.ok(clipboardWrites[0].includes("## English Coaching Notes"));
  assert.ok(capturedMarkdown.includes("## English Coaching Notes"));
  const bodyAfterDate = (text) => text.split("\n").slice(2).join("\n");
  assert.equal(
    bodyAfterDate(clipboardWrites[0]),
    bodyAfterDate(capturedMarkdown),
  );
});

test("lobby history keeps Copy Markdown and Show Markdown after removing .report-actions", () => {
  const renderAttemptBody = functionBody(
    read("web/app.js"),
    "renderAttemptHistory",
  );
  const removeIndex = renderAttemptBody.indexOf(
    'report.querySelector(".report-actions")?.remove()',
  );
  assert.ok(removeIndex > 0);

  const attempt = {
    at: "2026-12-17T10:00:00.000Z",
    problemId: "chargeback-pair-match",
    problemTitle: "Chargeback Pair Match",
    language: "python",
    code: "def solve():\n    return []\n",
    unclearLines: [],
    report: sampleReport({ englishCoachingNotes: sampleNotes() }),
  };

  // Verify the shared renderer places Copy Markdown outside .report-actions
  // so removing .report-actions in history leaves Copy Markdown and Show Markdown intact.
  const html = reportMarkup({
    report: attempt.report,
    problemTitle: attempt.problemTitle,
    language: attempt.language,
    code: attempt.code ?? FINAL_CODE_NOT_SAVED,
    unclearLines: unclearLinesOf(attempt.unclearLines),
  });
  const actionsStart = html.indexOf('<div class="report-actions">');
  const copyStart = html.indexOf('<section class="report-markdown-copy">');
  assert.ok(copyStart > 0 && actionsStart > copyStart);

  const expectedMarkdown = reportMarkdown({
    report: attempt.report,
    problemTitle: attempt.problemTitle,
    problemPage: attempt.problemId,
    problemPages: null,
    language: attempt.language,
    code: attempt.code,
    transcript: null,
    at: new Date(attempt.at).toLocaleString(),
    unclearLines: attempt.unclearLines,
    categoryComparison: null,
  });
  assert.ok(expectedMarkdown.includes("## English Coaching Notes"));
});

test("browser renders English Coaching Notes, Copy Markdown, and Show Markdown in both report modal and history", async (t) => {
  if (!browser) return t.skip("playwright chromium unavailable");
  const page = await browser.newPage();
  try {
    await page.goto(`${base}/`);
  } catch (error) {
    if (String(error).includes("ERR_ACCESS_DENIED")) {
      return t.skip("sandbox blocks loopback HTTP connections");
    }
    throw error;
  }

  const result = await page.evaluate(async () => {
    const { reportMarkup, reportMarkdown, mountMarkdownCopy } =
      await import("/render.js");
    const { sanitizeReport } = await import("/lib.js");

    const reportWithNotes = sanitizeReport({
      codingScore: 90,
      communicationScore: 88,
      decision: "HIRE",
      summary: "Clear solution.",
      codingFeedback: {
        strengths: ["Clean loop."],
        improvements: ["Check empty input."],
      },
      communicationFeedback: {
        strengths: ["Clear explanation."],
        improvements: ["Name space complexity earlier."],
      },
      hintsUsed: 0,
      englishCoachingNotes: [
        {
          said: "open a hash map",
          phrasing: "initialize a hash map",
          note: "Use initialize for data structures.",
          status: "Practiced live",
        },
        {
          said: "(Asked in Mandarin: \u628A\u6307\u6A19\u5F80\u53F3\u79FB)",
          phrasing: "advance the right pointer",
          note: "Use advance when describing pointer movement.",
          status: "Needs practice",
        },
      ],
    });

    const modalRoot = document.createElement("div");
    modalRoot.innerHTML = reportMarkup({
      report: reportWithNotes,
      problemTitle: "Chargeback Pair Match",
      language: "python",
      code: "print(1)",
    });
    const expected = reportMarkdown({
      report: reportWithNotes,
      problemTitle: "Chargeback Pair Match",
      problemPage: "chargeback-pair-match",
      problemPages: null,
      language: "python",
      code: "print(1)",
      transcript: [],
      at: "2026-12-17",
      unclearLines: [],
    });

    const writes = [];
    mountMarkdownCopy(modalRoot, () => expected, {
      writeText: async (text) => writes.push(text),
    });

    const historyRoot = document.createElement("div");
    historyRoot.innerHTML = reportMarkup({
      report: reportWithNotes,
      problemTitle: "Chargeback Pair Match",
      language: "python",
      code: "print(1)",
    });
    historyRoot.querySelector(".report-actions")?.remove();
    mountMarkdownCopy(historyRoot, () => expected, {
      writeText: async (text) => writes.push(text),
    });

    document.body.replaceChildren(modalRoot, historyRoot);
    await modalRoot.querySelector("[data-copy-markdown]").click();
    await historyRoot.querySelector("[data-copy-markdown]").click();

    const offRoot = document.createElement("div");
    offRoot.innerHTML = reportMarkup({
      report: sanitizeReport({
        incomplete: true,
        summary: "No coach.",
        hintsUsed: 0,
      }),
      problemTitle: "Chargeback Pair Match",
      language: "python",
      code: "",
    });

    return {
      writes,
      expected,
      modalStatus: modalRoot.querySelector("[data-copy-markdown-status]")
        .textContent,
      historyStatus: historyRoot.querySelector("[data-copy-markdown-status]")
        .textContent,
      historyHasButton: Boolean(
        historyRoot.querySelector("[data-copy-markdown]"),
      ),
      historyPreview: historyRoot.querySelector("[data-markdown-preview]")
        .value,
      historyPreviewReadonly: historyRoot
        .querySelector("[data-markdown-preview]")
        .hasAttribute("readonly"),
      offHasButton: Boolean(offRoot.querySelector("[data-copy-markdown]")),
      offHasDetails: offRoot.innerHTML.includes("Show Markdown"),
    };
  });

  assert.deepEqual(result.writes, [result.expected, result.expected]);
  assert.equal(result.modalStatus, "Copied!");
  assert.equal(result.historyStatus, "Copied!");
  assert.equal(result.historyHasButton, true);
  assert.equal(result.historyPreview, result.expected);
  assert.equal(result.historyPreviewReadonly, true);
  assert.equal(result.offHasButton, false);
  assert.equal(result.offHasDetails, false);
});
