import { readFileSync } from "node:fs"

import { gatewayHost } from "../../../src/desktop-host.mjs"

const LOCK = new URL(
  "../../../../../crates/nessa-agent-tools/tests/conversation/canal-lock.json",
  import.meta.url,
)
const lock = JSON.parse(readFileSync(LOCK, "utf8"))

const SIGN = new URL(
  "../../../../../crates/nessa-agent-tools/tests/conversation/station-sign.json",
  import.meta.url,
)
const sign = JSON.parse(readFileSync(SIGN, "utf8"))

const NEAR = { x: 200, y: 200 }

const cardScreen = (name, face, { at = NEAR, marks = [], size = {}, after } = {}) => ({
  name: `card-${name}`,
  page: "/card.html",
  ready: "html",
  size: { width: 480, height: 420, ...size },
  open: async (page) => {
    await page.addInitScript(gatewayHost, {
      endpoint: null,
      credential: null,
      panel: true,
    })
    await page.reload({ waitUntil: "domcontentloaded" })
    await page.waitForFunction(() => window.__fakeHostListening?.("nessa://card") > 0)
    await page.evaluate(
      ([shown, spot, drawn]) => window.__fakeHostShowCard(shown, spot, drawn),
      [face, at, marks],
    )
    await page.locator(".screen-card-in[data-in] .screen-card").waitFor()
    await page.evaluate(() => {
      document.body.style.background = "#8b8f98"
    })
    await after?.(page)
    await page.waitForTimeout(300)
  },
  sources: ["src/card/", "card.html"],
})

const line = (text, copy = null) => ({ kind: "line", text, copy })
const question = (choices, more = {}) => ({
  kind: "question",
  question:
    choices.length === 3 ? "How should I answer?" : "Which size do you usually wear?",
  choices,
  picked: null,
  isFailed: false,
  ...more,
})

const drawn = (step) => ({
  ...line(lock.drawing.steps[step].text ?? lock.text),
  drawing: lock.drawing,
  step,
})
const [, inside, { text: _, ...risen }] = lock.drawing.steps
const GUESS = {
  way: "height",
  answer: 393,
  within: 40,
  right: "Yes. It stops level with the higher river.",
  low: "Higher than that. It rises until it is level with the river it came from.",
  high: "Not that high. It stops level with the river it came from.",
}
const ASKED = "Water runs in. Where will it stop? Drag the line."
const guessing = (more = {}, guess = GUESS) => ({
  ...line(ASKED),
  drawing: {
    parts: lock.drawing.parts,
    steps: [{ moved: inside.moved }, { ...risen, text: guess.low }],
    guess,
  },
  step: 0,
  ...more,
})
const TRIPS = { size: { width: 640, height: 480 } }
const LONGEST_TRIPS = {
  title: "To Llanfairpwllgwyngyll-Gogerychwyrndrob",
  rows: ["#000000", "#ff6319", "#ffffff", "#0039a6"].map((color, at) => ({
    line: ["M15-S", "D", "京浜", "4X"][at],
    color,
    text: ["Christopher St-Sheridan Square W", "Delays"][at % 2],
    time: "10:14 PM",
    note: "11:36 PM",
  })),
  source: "transportnsw.info/trip and the operator's own page, timetable",
}
const BUSES = {
  title: "Buses, Sunday",
  rows: [{ line: "M15", color: "#00aeef", letters: "white", text: "South Ferry" }],
  source: "mta.info",
}
const drags = (x, y) => async (page) => {
  const box = await page.getByRole("slider").boundingBox()
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2)
  await page.mouse.down()
  await page.mouse.move(box.x + box.width / 2 + x, box.y + box.height / 2 + y, {
    steps: 4,
  })
  await page.mouse.up()
}
const spot = (x, y) => ({ x, y })
const mark = (kind, from, to, label = null) => ({
  kind,
  from,
  to,
  label,
  path: [],
})
const MARKS = [
  mark("circle", spot(70, 90), spot(190, 190), "Total"),
  mark("box", spot(400, 90), spot(560, 190), "Due"),
  mark("underline", spot(700, 90), spot(900, 180), "March"),
  mark("arrow", spot(90, 420), spot(250, 300), "Here"),
  mark("bracket", spot(500, 300), spot(640, 640), "146"),
]

const SIZES = ["S", "M", "L", "XL"].map((label) => ({ label, means: `Size ${label}.` }))
const WORDS = ["Small", "Medium", "Large", "Huge"].map((label) => ({
  label,
  means: `Size ${label}.`,
}))
const REPLIES = [
  { label: "Say yes", means: "Accept and ask where to meet." },
  { label: "Say no", means: "Decline kindly, without a reason." },
  { label: "Suggest Friday", means: "Offer Friday at six instead." },
]
const over = (name) => async (page) => {
  await page.getByRole("button", { name }).hover()
}

const asksBack = (reply = {}, text = "Why does the boat go up?") => ({
  ...line(text),
  reply: { isTried: false, phase: "open", isFailed: false, longest: 1000, ...reply },
})
const HINT = "Not quite. Nothing pulls the boat. What is changing underneath it?"
const writes = (words) => async (page) => {
  await page.getByRole("textbox").click()
  await page.getByRole("textbox").fill(words)
}

const clicks = (more = {}, count = {}) => ({
  kind: "click",
  click: 1,
  app: "Mail",
  name: "Send",
  reason: "You asked me to answer Anna and send it.",
  counts: false,
  count: { seconds: null, keys: "taken", ...count },
  ...more,
})
const LONGEST_CLICK = {
  app: "Affinity Photo for Business",
  name: "Continue with the changed delivery address and pay the whole amount later today",
  reason:
    "You asked me to finish the order, and this is the last step that still has to be done before the shop can send the parcel on its way to you.",
}

export const screens = [
  cardScreen("click", clicks()),
  cardScreen("click-count", clicks({ name: "Next" }, { seconds: 5 })),
  cardScreen("click-no-keys", clicks({ name: "Next" }, { keys: "none" })),
  cardScreen("click-soon", clicks({ name: "Next" }, { seconds: 6, keys: "soon" })),
  cardScreen("click-longest", clicks(LONGEST_CLICK, { seconds: 6 })),
  cardScreen("click-over", clicks(), { after: over("Don’t") }),
  cardScreen("reply", asksBack()),
  cardScreen("reply-waiting", asksBack({ phase: "waiting" })),
  cardScreen("reply-written", asksBack(), {
    after: writes("More water comes in under the boat, so it floats higher"),
  }),
  cardScreen("reply-tried", asksBack({ isTried: true }, HINT), {
    after: writes("The boat is pulled up"),
  }),
  cardScreen("reply-long", asksBack(), {
    after: writes("The gate shuts, and water runs in from the higher river. ".repeat(4)),
  }),
  cardScreen("reply-sending", asksBack(), {
    after: async (page) => {
      await writes("More water comes in under the boat")(page)
      const sending = asksBack({ phase: "sending" })
      await page.evaluate((face) => window.__fakeHostRedrawCard(face), sending)
    },
  }),
  cardScreen("reply-failed", asksBack({ isTried: true, isFailed: true }, HINT), {
    after: writes("The boat is pulled up"),
  }),
  ...[0, 1, 2, 3].map((step) =>
    cardScreen(`drawing-${step + 1}`, drawn(step), {
      size: { width: 540, height: 470 },
      after: (page) => page.waitForTimeout(1_200),
    }),
  ),
  cardScreen("guess", guessing(), { size: { width: 540, height: 470 } }),
  cardScreen("guess-moved", guessing(), {
    size: { width: 540, height: 470 },
    after: drags(0, 26),
  }),
  cardScreen(
    "guess-across",
    guessing({ text: "Which gate opens last?" }, { ...GUESS, way: "across" }),
    {
      size: { width: 540, height: 470 },
      after: drags(90, 0),
    },
  ),
  cardScreen("guess-edge", guessing(), {
    size: { width: 540, height: 470 },
    after: drags(0, -400),
  }),
  cardScreen("guess-told", guessing({ step: 1, guess: 540, text: GUESS.low }), {
    size: { width: 540, height: 470 },
    after: (page) => page.waitForTimeout(1_400),
  }),
  cardScreen("trips", { ...line(sign.text), trips: sign.trips }, TRIPS),
  cardScreen("trips-longest", { ...line(sign.text), trips: LONGEST_TRIPS }, TRIPS),
  cardScreen(
    "trips-edge",
    { ...line("The M15 is the last bus."), trips: BUSES },
    { ...TRIPS, at: { x: 930, y: 900 } },
  ),
  cardScreen("marks", line("Five ways to point at something."), {
    at: spot(560, 700),
    marks: MARKS,
    size: { width: 800, height: 500 },
    after: (page) => page.waitForTimeout(1_200),
  }),
  cardScreen("mark", line("This is the button."), {
    at: spot(400, 500),
    marks: [mark("circle", spot(200, 300), spot(400, 450), "Send")],
    after: (page) => page.waitForTimeout(600),
  }),
  cardScreen("line", line("This button sends the form, so check the date first.")),
  cardScreen(
    "line-copy",
    line("Paste this into the terminal.", "git restore --staged ."),
    {
      after: over("Copy"),
    },
  ),
  cardScreen("copied", line("Paste this into the terminal.", "git restore --staged ."), {
    after: async (page) => {
      await page.getByRole("button", { name: "Copy" }).click()
      await page.getByRole("button", { name: "Copied" }).waitFor()
    },
  }),
  cardScreen("short", question(SIZES), { after: over("M") }),
  cardScreen("words", question(WORDS), { after: over("Medium") }),
  cardScreen("picked", question(SIZES, { picked: "M" })),
  cardScreen("long", question(REPLIES), { after: over("Say no") }),
  cardScreen("failed", question(REPLIES, { isFailed: true })),
  cardScreen("corner", line("The tax is already in this total."), {
    at: { x: 900, y: 900 },
    after: async (page) => page.mouse.move(100, 70),
  }),
]
