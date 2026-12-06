import { strict as assert } from "node:assert"
import { test } from "node:test"

import { random } from "./seeded-random.mjs"
import {
  KNOBS,
  describe,
  knobsFrom,
  plan,
  selectedPlan,
  shardOf,
} from "./stress-plan.mjs"
import { stepPlans } from "./stress-steps.mjs"

test("the same numbers and seed give the same plan, and another seed another", () => {
  const knobs = knobsFrom({}, {})
  assert.deepEqual(plan(knobs), plan(knobs))
  assert.notDeepEqual(plan(knobs), plan({ ...knobs, seed: 2 }))
  assert.equal(random(7)(), random(7)())
})

test("browser-tab qualification runs at the default and raised counts", () => {
  const count = (flags) =>
    plan(knobsFrom(flags, {})).filter((step) => step.kind === "browserTab").length
  assert.equal(count({}), 1)
  assert.equal(count({ browserTabs: "4" }), 4)
  assert.equal(count({ browserTabs: "0" }), 0)
})

test("adding browser-tab checks preserves every existing seeded turn and input", () => {
  const existing = (steps) =>
    steps
      .filter((step) => step.kind !== "browserTab")
      .map(({ index: _index, ...step }) => step)
  for (const seed of [1, 9, 13]) {
    const knobs = knobsFrom({ seed: String(seed), inputFiles: "0" }, {})
    const before = existing(plan({ ...knobs, browserTabs: 0 }))
    assert.deepEqual(existing(plan(knobs)), before)
    assert.deepEqual(existing(plan({ ...knobs, browserTabs: 4 })), before)
  }
})

test("default and raised plans exercise gateway pairing", () => {
  const pairings = (knobs) =>
    plan(knobs).filter((step) => step.kind === "gatewayPairing").length
  assert.equal(pairings(knobsFrom({}, {})), 1)
  assert.equal(pairings(knobsFrom({ gatewayPairings: "4" }, {})), 4)
})

test("every required step appears as often as its number says", () => {
  const knobs = knobsFrom({ rounds: "40", seed: "9" }, {})
  const steps = plan(knobs)
  const count = (kind) => steps.filter((step) => step.kind === kind).length
  assert.equal(count("background"), knobs.backgroundTasks)
  assert.equal(count("inputFiles"), knobs.inputFiles)
  assert.equal(count("model"), knobs.modelSwitches)
  assert.equal(count("pairedCatalogue"), 1)
  assert.equal(
    steps.find((step) => step.kind === "pairedCatalogue").cycles,
    knobs.pairedCatalogues,
  )
  assert.equal(count("stop"), knobs.stops)
  assert.equal(count("parent-stop"), knobs.parentstops)
  assert.equal(count("fail"), knobs.fails)
  assert.equal(count("usageLimit"), knobs.usageLimits)
  assert.equal(count("restart"), knobs.restarts)
  assert.equal(count("delegate"), knobs.threads)
  assert.equal(count("await"), knobs.awaits)
  assert.equal(count("aside"), knobs.asides)
  assert.equal(count("large"), knobs.large)
  assert.equal(count("park"), knobs.parks)
  assert.equal(count("close"), knobs.closes)
  assert.equal(count("rename"), knobs.renames)
  assert.equal(count("handoff"), knobs.handoffs)
  assert.equal(count("delete"), knobs.deletes)
  assert.equal(count("fresh"), knobs.fresh)
  assert.equal(count("window"), knobs.windows)
  assert.equal(count("linking"), knobs.linkings)
  assert.equal(count("mcp"), knobs.mcpServers)
  assert.equal(count("sidebarView"), knobs.sidebarViews)
  assert.equal(count("zoom"), knobs.zooms)
  assert.equal(count("browserTab"), knobs.browserTabs)
  assert.equal(count("panel"), knobs.panels)
  assert.equal(count("menuPanel"), knobs.menuPanels)
  assert.equal(count("chatDetails"), knobs.chatDetails)
  assert.equal(count("seeThrough"), knobs.seeThroughs)
  assert.equal(count("menu"), knobs.menus)
  assert.equal(count("composer"), knobs.composers)
  assert.equal(count("appMode"), knobs.appModes)
  assert.equal(count("waitingRow"), knobs.waitingRows)
  assert.equal(count("stream"), knobs.streams)
  assert.equal(count("onboarding"), knobs.onboardings)
  assert.equal(count("table"), knobs.tables)
  assert.equal(count("trace"), knobs.traces)
  assert.equal(count("transcriptView"), knobs.transcriptViews)
  assert.equal(count("notice"), knobs.notices)
  assert.equal(count("gatewayPairing"), knobs.gatewayPairings)
  assert.equal(count("tunnel"), knobs.tunnels)
  assert.equal(count("drift"), knobs.drifts)
  assert.equal(count("upgrade"), knobs.upgrades)
  assert.equal(count("launch"), knobs.launches)
  assert.equal(count("github"), knobs.githubs)
  assert.equal(count("passphrase"), knobs.passphrases)
  assert.equal(count("channel"), knobs.channels)
  assert.equal(count("restore"), knobs.restores)
  assert.equal(count("swipe"), knobs.swipes)
  assert.equal(count("touchId"), knobs.touchIds)
  assert.equal(count("style"), knobs.styles)
  assert.equal(count("coordinator"), knobs.coordinators)
  assert.equal(count("accessRequest"), knobs.accessRequests)
  assert.equal(count("huddle"), knobs.huddles)
  assert.equal(count("webhook"), knobs.webhooks)
  assert.equal(count("sharedChat"), knobs.sharedChats)
  assert.equal(count("peer"), knobs.peers)
  assert.equal(count("reviews"), 1)
  assert.equal(count("long"), 1)
  assert.equal(steps.find((step) => step.kind === "long").turns, knobs.long)
  assert.ok(count("switch") >= knobs.switches)
  assert.ok(steps.length >= 40)
  assert.deepEqual(
    steps.map((step) => step.index),
    steps.map((_, index) => index + 1),
  )
})

test("a failure is always followed by a reply, and a switch never picks the mode in force", () => {
  for (let seed = 0; seed < 50; seed += 1) {
    const steps = plan(knobsFrom({ seed: String(seed), fails: "3", switches: "6" }, {}))
    steps.forEach((step, index) => {
      if (step.kind === "fail" || step.kind === "usageLimit")
        assert.equal(steps[index + 1]?.kind, "reply")
      if (step.kind === "switch") {
        assert.notEqual(step.from, step.to)
        assert.ok(
          ["permission", "reviews", "large", "waitingRow", "model", "raise"].includes(
            steps[index + 1]?.kind,
          ),
        )
        assert.equal(steps[index + 1]?.mode, step.to)
      }
      if (step.kind === "reviews" || step.kind === "large" || step.kind === "model")
        assert.notEqual(step.mode, "full")
    })
  }
})

test("no long conversation is planned when its number is 0", () => {
  const steps = plan(knobsFrom({ long: "0" }, {}))
  assert.ok(!steps.some((step) => step.kind === "long"))
})

test("each provider conversation runs at default and raised counts, including Ask-only", () => {
  for (const [agent, scenario] of [
    ["claude", "full"],
    ["codex", "ask-only"],
    ["opencode", "ask-only"],
  ]) {
    const agents = (options) =>
      selectedPlan(knobsFrom(options, {}), "providerConversation", scenario, agent).map(
        (step) => step.agent,
      )
    assert.deepEqual(agents({}), [agent])
    assert.deepEqual(agents({ providerConversations: "2" }), [agent, agent])
    assert.throws(
      () => agents({ providerConversations: "0" }),
      /No planned stress step matches/,
    )
  }
})

test("numbers come from flags, then NESSA_STRESS_*, then defaults, and a bad one throws", () => {
  assert.equal(knobsFrom({ rounds: "30" }, { NESSA_STRESS_ROUNDS: "5" }).rounds, 30)
  assert.equal(knobsFrom({}, { NESSA_STRESS_ROUNDS: "5" }).rounds, 5)
  assert.equal(knobsFrom({}, {}).rounds, KNOBS.rounds.default)
  assert.throws(() => knobsFrom({ rounds: "-1" }, {}), /whole number/)
  assert.throws(() => knobsFrom({ seed: "x" }, {}), /whole number/)
  assert.match(describe(plan(knobsFrom({}, {}))), /^1\. /)
})

test("parent Stop appears once by default and at the raised flag or environment count", () => {
  const count = (knobs) =>
    plan(knobs).filter((step) => step.kind === "parent-stop").length
  assert.equal(count(knobsFrom({}, {})), 1)
  assert.equal(count(knobsFrom({ parentstops: "3" }, {})), 3)
  assert.equal(count(knobsFrom({}, { NESSA_STRESS_PARENTSTOPS: "4" })), 4)
  assert.equal(count(knobsFrom({ parentstops: "0" }, {})), 0)
})

test("handoffs, refused ones too, run last of all, after every upgrade, whatever the seed", () => {
  for (let seed = 0; seed < 50; seed += 1) {
    const steps = plan(knobsFrom({ seed: String(seed), handoffs: "2" }, {}))
    const first = steps.findIndex((step) => step.kind === "handoff")
    assert.equal(steps.filter((step) => step.kind === "handoff").length, 2)
    assert.ok(
      steps.slice(first).every((step) => ["handoff", "unsigned"].includes(step.kind)),
    )
    assert.ok(first > steps.findLastIndex((step) => step.kind === "upgrade"))
  }
})

test("positive model steps retain default and raised counts, run last but for handoffs, and enter Ask", () => {
  for (let seed = 0; seed < 50; seed += 1) {
    for (const count of [1, 6]) {
      const steps = plan(
        knobsFrom({ seed: String(seed), modelSwitches: String(count) }, {}),
      )
      const first = steps.findIndex((step) => step.kind === "model")
      assert.equal(steps.filter((step) => step.kind === "model").length, count)
      assert.ok(
        steps
          .slice(first)
          .every((step) =>
            [
              "model",
              "picker",
              "appMode",
              "failedControl",
              "handoff",
              "unsigned",
            ].includes(step.kind),
          ),
      )
      let mode = "ask"
      for (const step of steps) {
        if (step.kind === "switch" || step.kind === "raise") {
          assert.equal(step.from, mode)
          mode = step.to
        }
        if (step.kind === "model") {
          assert.equal(step.mode, "ask")
          assert.equal(mode, "ask")
        }
      }
    }
  }
})

/** The knobs the legacy seed ran with; every step added since is off. */
const LEGACY_KNOBS = [
  "seed",
  "rounds",
  "parallel",
  "turns",
  "followers",
  "issueComments",
  "restores",
  "stops",
  "fails",
  "restarts",
  "threads",
  "watches",
  "switches",
  "modelSwitches",
  "asides",
  "large",
  "parks",
  "pairedCatalogues",
  "sharedChats",
  "providerConversations",
  "long",
  "reviews",
]

test("the legacy seed preserves the existing non-model work's relative order", () => {
  const steps = plan(
    knobsFrom(
      Object.fromEntries(
        Object.keys(KNOBS)
          .filter((knob) => !LEGACY_KNOBS.includes(knob))
          .map((knob) => [knob, "0"]),
      ),
      {},
    ),
  )
  // A forced Ask before a card has no following switch-witness permission.
  // Keep the original seed's required work and its existing witness turns.
  const original = steps.filter(
    (step, index) =>
      step.kind !== "model" &&
      step.kind !== "pairedCatalogue" &&
      step.kind !== "sharedChat" &&
      step.kind !== "providerConversation" &&
      !(step.kind === "switch" && steps[index + 1]?.after !== "switch"),
  )
  assert.deepEqual(
    original.map((step) => step.kind),
    [
      "delegate",
      "park",
      "stop",
      "long",
      "watch",
      "fail",
      "reply",
      "switch",
      "permission",
      "reviews",
      "switch",
      "permission",
      "restart",
      "aside",
      "large",
      "switch",
      "permission",
      "stop",
      "aside",
      "restore",
    ],
  )
})

test("issue comment delivery runs once by default and does not reshuffle a seed", () => {
  const deliveries = (options) =>
    plan(knobsFrom(options, {})).filter((step) => step.kind === "issueDelivery")
  assert.deepEqual(
    deliveries({}).map((step) => step.comments),
    [3],
  )
  assert.deepEqual(
    deliveries({ issueDeliveries: "2", issueComments: "24" }).map(
      (step) => step.comments,
    ),
    [24, 24],
  )
  assert.equal(deliveries({ issueDeliveries: "0" }).length, 0)
  const kinds = (options) =>
    plan(knobsFrom({ seed: "4", ...options }, {}))
      .map((step) => step.kind)
      .filter((kind) => kind !== "issueDelivery")
  assert.deepEqual(kinds({}), kinds({ issueDeliveries: "0" }))
})

test("issue work runs once by default, more at the raised count, without reshuffling a seed", () => {
  const issues = (options) =>
    plan(knobsFrom(options, {})).filter((step) => step.kind === "issue")
  assert.deepEqual(
    issues({}).map((step) => step.comments),
    [3],
  )
  assert.deepEqual(
    issues({ issues: "3", issueComments: "8" }).map((step) => step.comments),
    [8, 8, 8],
  )
  assert.equal(issues({ issues: "0" }).length, 0)
  assert.equal(knobsFrom({}, { NESSA_STRESS_ISSUECOMMENTS: "5" }).issueComments, 5)
  const kinds = (options) =>
    plan(knobsFrom({ seed: "4", ...options }, {}))
      .map((step) => step.kind)
      .filter((kind) => kind !== "issue")
  assert.deepEqual(kinds({}), kinds({ issues: "0" }))
  assert.deepEqual(kinds({ issues: "4" }), kinds({ issues: "0" }))
  assert.deepEqual(
    selectedPlan(knobsFrom({}, {}), "issue").map((step) => step.kind),
    ["issue"],
  )
})

test("a granted peer comments and drives once by default and three times at the raised count", () => {
  const count = (options) =>
    plan(knobsFrom(options, {})).filter((step) => step.kind === "peer").length
  assert.equal(count({}), 1)
  assert.equal(count({ peers: "3" }), 3)
  assert.equal(count({ peers: "0" }), 0)
  assert.equal(knobsFrom({}, { NESSA_STRESS_PEERS: "3" }).peers, 3)
})

test("webhook capture/no-send runs once by default and three times at the raised count", () => {
  const count = (options) =>
    plan(knobsFrom(options, {})).filter((step) => step.kind === "webhook").length
  assert.equal(count({}), 1)
  assert.equal(count({ webhooks: "3" }), 3)
  assert.equal(count({ webhooks: "0" }), 0)
  assert.equal(knobsFrom({}, { NESSA_STRESS_WEBHOOKS: "3" }).webhooks, 3)
})

test("native-context drift keeps its default and raised repetition counts", () => {
  assert.equal(plan(knobsFrom({}, {})).filter((step) => step.kind === "drift").length, 1)
  assert.equal(
    plan(knobsFrom({ drifts: "2" }, {})).filter((step) => step.kind === "drift").length,
    2,
  )
})

test("passphrase change count raises independently and can be disabled", () => {
  assert.equal(
    plan(knobsFrom({ passphrases: "3" }, {})).filter((step) => step.kind === "passphrase")
      .length,
    3,
  )
  assert.ok(
    !plan(knobsFrom({ passphrases: "0" }, {})).some((step) => step.kind === "passphrase"),
  )
})

test("selected stress preserves the full plan, knobs and step identities", () => {
  const knobs = knobsFrom({}, {})
  const before = structuredClone(knobs)
  assert.deepEqual(selectedPlan(knobs), plan(knobs))
  assert.deepEqual(
    selectedPlan(knobs, "passphrase"),
    plan(knobs).filter((step) => step.kind === "passphrase"),
  )
  assert.deepEqual(knobs, before)
  assert.throws(() => selectedPlan(knobs, "unknown"), /No planned stress step/)
  assert.throws(() => selectedPlan(knobs, ","), /No planned stress step/)
  assert.equal(selectedPlan({ ...knobs, passphrases: 3 }, "passphrase").length, 3)
})

test("selected Ask-only qualification filters that profile's plan without admitting Full", () => {
  for (const seed of [1, 9, 42]) {
    const knobs = knobsFrom({ seed: String(seed), switches: "9", parentstops: "3" }, {})
    const before = structuredClone(knobs)
    const complete = plan(knobs, "ask-only")
    assert.deepEqual(selectedPlan(knobs, undefined, "ask-only"), complete)
    assert.deepEqual(
      selectedPlan(knobs, "refused-access,parent-stop,permission", "ask-only"),
      complete.filter((step) =>
        ["refused-access", "parent-stop", "permission"].includes(step.kind),
      ),
    )
    assert.equal(selectedPlan(knobs, "refused-access", "ask-only").length, 9)
    assert.throws(
      () => selectedPlan(knobs, "switch", "ask-only"),
      /No planned stress step/,
    )
    assert.deepEqual(knobs, before)
  }
  assert.throws(
    () => selectedPlan(knobsFrom({}, {}), "parent-stop", "unknown"),
    /scenario/,
  )
})

test("a raise runs from Ask to Full, a switch to Ask first where Full or Auto is in force", () => {
  for (let seed = 0; seed < 50; seed += 1) {
    const steps = plan(knobsFrom({ seed: String(seed), raises: "2" }, {}))
    assert.equal(steps.filter((step) => step.kind === "raise").length, 2)
    let mode = "ask"
    for (const step of steps) {
      if (step.kind === "raise") assert.equal(mode, "ask")
      if (step.kind === "switch" || step.kind === "raise") {
        assert.equal(step.from, mode)
        mode = step.to
      }
    }
  }
})

test("the CI stress job's timeout grows with the largest shard it runs", async () => {
  const { readFile } = await import("node:fs/promises")
  const { STRESS_SHARDS } = await import("../../../../scripts/ci-plan.mjs")
  const workflow = await readFile(
    new URL("../../../../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  const job = workflow.match(
    /- name: Run the conversation stress check\n[\s\S]*?timeout-minutes: (\d+)/,
  )
  assert.ok(job, "the stress step in local-auth.yml")
  const knobs = knobsFrom({ inputFiles: "0" }, {})
  for (const count of [1, STRESS_SHARDS]) {
    const steps = Math.max(
      ...Array.from(
        { length: count },
        (_, n) =>
          selectedPlan(knobs, undefined, "full", "claude", `${n + 1}/${count}`).length,
      ),
    )
    const needed = Math.ceil(10 + (steps * 15) / 60)
    assert.ok(
      Number(job[1]) >= needed,
      `${steps} steps in a shard of ${count} need at least ${needed} minutes, the job allows ${job[1]}`,
    )
  }
})

test("the shards of a plan run every planned step once, in the plan's order", () => {
  for (const seed of [1, 7, 42]) {
    const knobs = knobsFrom(
      { seed: String(seed), switches: "9", raises: "2", fails: "3" },
      {},
    )
    const whole = plan(knobs)
    for (const count of [1, 2, 4, 7]) {
      const parts = Array.from({ length: count }, (_, n) =>
        selectedPlan(knobs, undefined, "full", "claude", `${n + 1}/${count}`).filter(
          (step) => !step.setup,
        ),
      )
      const indexes = parts.flat().map((step) => step.index)
      assert.deepEqual(
        indexes.toSorted((a, b) => a - b),
        whole.map((step) => step.index),
      )
      for (const part of parts)
        assert.deepEqual(
          part.map((step) => step.index),
          part.map((step) => step.index).toSorted((a, b) => a - b),
        )
    }
  }
})

test("every step of every shard runs at the access mode the whole plan has in force", () => {
  for (let seed = 0; seed < 30; seed += 1) {
    const knobs = knobsFrom({ seed: String(seed), switches: "9", raises: "2" }, {})
    const whole = plan(knobs)
    const inForce = new Map()
    let mode = "ask"
    for (const step of whole) {
      inForce.set(step.index, mode)
      if (step.kind === "switch" || step.kind === "raise") mode = step.to
    }
    const count = 4
    for (let n = 1; n <= count; n += 1) {
      let current = "ask"
      for (const step of selectedPlan(
        knobs,
        undefined,
        "full",
        "claude",
        `${n}/${count}`,
      )) {
        if (step.setup) {
          assert.ok(n > 1)
          assert.equal(step.kind, "switch")
          assert.equal(step.from, current)
          assert.notEqual(step.to, current)
          current = step.to
          continue
        }
        assert.equal(current, inForce.get(step.index), JSON.stringify(step))
        if ("mode" in step) assert.equal(step.mode, current, JSON.stringify(step))
        if (step.kind === "switch" || step.kind === "raise") {
          assert.equal(n, 1)
          assert.equal(step.from, current)
          current = step.to
        }
      }
    }
  }
})

test("a step that follows another runs in the same shard as it", () => {
  const knobs = knobsFrom({ fails: "3", usageLimits: "2" }, {})
  const whole = plan(knobs)
  const shards = shardOf(whole, 4)
  whole.forEach((step, n) => {
    if (step.after && n > 0) assert.equal(shards[n], shards[n - 1], JSON.stringify(step))
  })
  assert.ok(whole.some((step) => step.after && step.kind === "reply"))
})

test("a new kind of step does not move the kinds already planned between shards", () => {
  const knobs = knobsFrom({}, {})
  const whole = plan(knobs)
  const before = shardOf(whole, 4)
  const extra = [...whole, { index: whole.length + 1, kind: "zzNewKind" }]
  assert.deepEqual(shardOf(extra, 4).slice(0, whole.length), before)
})

test("a shard is i/n with i from 1 to n, and not combined with --only", () => {
  const knobs = knobsFrom({}, {})
  for (const bad of ["0/4", "5/4", "1/0", "1", "a/b", ""])
    assert.throws(
      () => selectedPlan(knobs, undefined, "full", "claude", bad),
      /shard is i\/n/,
    )
  assert.throws(() => selectedPlan(knobs, "reply", "full", "claude", "1/2"), /pick one/)
})

test("a new step is placed after the seeded shuffle, so recorded seeds replay", () => {
  const shuffled = Object.entries(stepPlans)
    .filter(([, each]) => each && Number.isFinite(each.shuffled))
    .map(([kind]) => kind)
    .sort()
  assert.deepEqual(shuffled, [
    "aside",
    "attach",
    "await",
    "background",
    "boatSignIn",
    "channel",
    "close",
    "cloudbox",
    "composer",
    "control",
    "delegate",
    "delete",
    "drift",
    "fail",
    "failedControl",
    "fresh",
    "gatewayPairing",
    "github",
    "handoff",
    "huddle",
    "inputFiles",
    "issueAnswer",
    "issueBoard",
    "issueSidebar",
    "large",
    "launch",
    "linking",
    "long",
    "mcp",
    "menu",
    "menuPanel",
    "model",
    "needsYou",
    "notice",
    "onboarding",
    "panel",
    "parent-stop",
    "park",
    "passphrase",
    "paste",
    "picker",
    "projectChats",
    "projectPlace",
    "projectTabs",
    "rename",
    "restart",
    "retryRow",
    "reviews",
    "run",
    "sidebarView",
    "signIn",
    "stop",
    "stream",
    "switch",
    "table",
    "terminal",
    "trace",
    "transcriptView",
    "tunnel",
    "turnProgress",
    "unsigned",
    "upgrade",
    "usageLimit",
    "voice",
    "waitingRow",
    "watch",
    "webLogin",
    "webhook",
    "window",
  ])
})
