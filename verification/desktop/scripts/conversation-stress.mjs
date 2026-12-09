#!/usr/bin/env node
/**
 * The conversation stress check: a person using one conversation for many
 * rounds through the real gateway and the desktop window, with the scripted
 * agent standing in for the model. Seeded, so a failing run is replayed by
 * its numbers.
 *
 * Every message on the main conversation is typed into the window's composer
 * and sent with its Send button, never through the client library, because
 * the client always makes fresh request ids and so hid the desktop's own
 * send bugs. Between rounds the plan (`lib/stress-plan.mjs`) mixes in the
 * steps under `stress-steps/`, one file per kind, each opening with what it
 * checks.
 *
 * Meanwhile `--parallel` background conversations take turns through the
 * gateway (every third one a watch), and `--followers` other clients follow
 * every conversation's events, the main view and the list
 * (`lib/stress-followers.mjs`), stopping and following again as they go, and
 * across every restart. At the end each follower must have applied every
 * conversation's events exactly once and in order. With `--parks` above 0 the
 * gateway parks every idle conversation nobody follows after
 * `PARK_IDLE_SECONDS`, so asides, threads and background conversations are
 * parked and started again as the run goes. At the end every conversation
 * must be at rest, every turn ended as
 * planned, and nothing denied automatically or hidden behind a display limit.
 *
 * Build the gateway first (`cargo build -p nessa-server`) and the peer
 * example the `peer` step enrolls
 * (`cargo build -p nessa-client-core --example read_only_sync`). How to add
 * a step is in CODING_STANDARDS.md, "Conversation stress".
 *
 *   pnpm test:e2e:stress                        # the pull request's run
 *   pnpm test:e2e:stress -- --rounds 60 --parallel 12 --seed 7
 *   NESSA_STRESS_ROUNDS=60 pnpm test:e2e:stress # the same, from the environment
 */
import { css } from "./lib/selectors.mjs"
import { closeAfterFailure, log } from "./lib/cli.mjs"
import { FAKE_VOICE_KEY } from "./lib/fake-realtime.mjs"
import { Follower } from "./lib/stress-followers.mjs"
import { random } from "./lib/seeded-random.mjs"
import { KNOBS, describe, knobsFrom, selectedPlan } from "./lib/stress-plan.mjs"
import { POLICY_PROBE, appConnectPolicy, assertPolicyHolds } from "./lib/app-policy.mjs"
import { Run } from "./lib/stress-run.mjs"
import { STARTING, gatewayHost } from "./lib/fake-host.mjs"
import {
  STRESS,
  stressScenario,
} from "../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import {
  connectClient,
  panelCredential,
  panelTarget,
  startGatewayStack,
  waitFor,
} from "./lib/gateway-stack.mjs"
import { join } from "node:path"
import { freePort } from "./lib/server.mjs"
import { main } from "./lib/run.mjs"
import {
  observeAccessRefusals,
  observeReviewAnswers,
} from "./lib/stress-review-answers.mjs"
import { observeGatewayRestarts } from "./lib/stress-restart.mjs"
import { openPage, withCleanup, withEngines } from "./lib/browser.mjs"
import {
  openStressConversation,
  selectedStressConversation,
} from "./lib/stress-conversation.mjs"
import { randomUUID } from "node:crypto"
import { readFailureView } from "./lib/stress-close.mjs"
import { readWithReviews } from "../../../scripts/conversation-smoke/reviews.mjs"
import { reportStressStep } from "./lib/stress-step-evidence.mjs"
import {
  requireStressCapabilities,
  selectStressFixture,
  stressProfile,
} from "./lib/stress-profile.mjs"
import { startFakeOtlp } from "./lib/fake-otlp.mjs"
import { tmpdir } from "node:os"
import { unlockRequestedVault, unlockVault } from "./lib/vault.mjs"
import windowZoom from "../../../src/host/window-zoom.json" with { type: "json" }
import { writeView } from "./lib/scripted-evidence.mjs"
import {
  INSTANCE,
  LONG_CHUNKS,
  LONG_CHUNK_BYTES,
  OVERSIZED_CHUNKS,
  atRest,
  ended,
  escapeRegExp,
  explain,
  openDialog,
  settled,
  titleOf,
  untilTurn,
  watched,
} from "./lib/stress-shared.mjs"
import { stepPlans, steps } from "./lib/stress-steps.mjs"
import { neededBy, startFixtures } from "./lib/stress-fixtures.mjs"

const meta = {
  name: "conversation-stress",
  summary:
    "many rounds in one conversation through the gateway and the window, with access switches, stops, failures, restarts, threads and side conversations",
  defaults: { engine: "chromium", layout: "columns" },
  options: {
    agent: { type: "string", default: "claude" },
    model: { type: "string" },
    accessScenario: { type: "string", default: "full" },
    evidence: { type: "string" },
    only: { type: "string" },
    desktopLiveRecord: { type: "boolean" },
    shard: { type: "string" },
    ...Object.fromEntries(Object.keys(KNOBS).map((name) => [name, { type: "string" }])),
  },
  help: `
Usage: node verification/desktop/scripts/conversation-stress.mjs [options]

Needs: the gateway built (cargo build -p nessa-server; or MCP_LIVE_NESSA)
the peer example (cargo build -p nessa-client-core --example read_only_sync)
and the app server example (cargo build -p nessa-app-package --example app_server). No
harness and no sign-in: the gateway runs scripted-agent.mjs with the stress
scenario (scripts/mcp-test-server/scenarios/stress.mjs). It starts its own
gateway; --url is not used.

Numbers (a flag, else NESSA_STRESS_<NAME>, else the default):
${Object.entries(KNOBS)
  .map(
    ([name, knob]) =>
      `  --${name.padEnd(9)} ${String(knob.default).padStart(3)}  ${knob.what}`,
  )
  .join("\n")}

Options:
  --agent claude|codex|opencode|kiro|antigravity
                        the harness protocol (default: claude)
  --model <id>          explicit scripted model; defaults to the shared agent fixture
  --accessScenario full|ask-only|ask-auto
                        full requires advertised Ask/Auto/Full; ask-only requires
                        only Ask and verifies Full refusal, never Full success;
                        ask-auto requires exactly Ask and Auto.
                        Codex examples: --model gpt-6-astra for full;
                        --model gpt-5.6-terra --accessScenario ask-only on Linux.
  --evidence <dir>      write the plan, acp.jsonl, mcp.jsonl, gateway.log and views/
  --desktopLiveRecord   qualify focused LivePage and Product resumption in sharedChat
  --only <kinds>        explicit comma-separated selected-step qualification; keeps
                        all knobs/deadlines and reports selected scope, not a full run
  --shard <i/n>         run part i of the full plan split n ways; the n parts
                        together run every planned step once (CI runs them side by side)`,
}

async function unlockAfterRestart(run) {
  const state = await run.client.vault
    .status()
    .then((status) => status.state)
    .catch(() => null)
  if (state !== "locked") return
  await run.page
    .locator('[data-vault-dialog="unlock"]')
    .waitFor({ timeout: 15_000 })
    .catch(() => {})
  await unlockVault(run.page)
}

async function noDialogLeftOpen(page, failures) {
  const named = await openDialog(page)
  if (named) failures.push(`the step left a dialog open: ${named}`)
}

/**
 * The transcript draws only the turns near the screen, so the main chat left
 * scrolled up hides the turns later steps send it: they read as never shown,
 * in a step that did nothing wrong. A step that scrolls the main chat away
 * returns it to its newest turn before it ends.
 */
async function mainNotLeftAway(run, failures) {
  if ((await selectedStressConversation(run.page, run.main.title)) !== run.main.id) return
  const away = run.page
    .locator(css.focusedPane)
    .getByRole("button", { name: "Jump to Latest" })
  if (await away.isVisible().catch(() => false))
    failures.push("the step left the main chat scrolled away from its newest turn")
}

/**
 * One background conversation: `turns` turns through the gateway, a reply
 * then a permission it allows, over and over. Waits while a restart holds
 * the gateway. Resolves with what went wrong.
 */
async function background(run, n) {
  const failures = []
  const conversationId = randomUUID()
  try {
    await run.enter()
    try {
      await run.client.conversation.create({ conversationId, agent: run.stack.agent })
    } finally {
      run.leave()
    }
    for (let turn = 0; turn < run.knobs.turns; turn += 1) {
      const permission = turn % 3 === 1
      const watch = turn % 3 === 2
      const phrase = watch ? STRESS.watch : permission ? STRESS.permission : STRESS.reply
      const text = `${phrase} b${n}.${turn} s${run.knobs.seed}`
      await run.enter()
      try {
        await run.client.conversation.submit(
          run.client.conversation.prepare(conversationId, text),
        )
        const { permissionTargets } = await import("@nessa/client")
        const answered = new Set()
        const { turn: done } = await untilTurn(
          run,
          conversationId,
          { text },
          (current, view) => {
            const waiting = view.permissions[0]
            if (waiting && !answered.has(waiting.review)) {
              answered.add(waiting.review)
              const option = waiting.options.find((each) => each.effect === "allow")
              const restarts = run.restarts
              void run.client.conversation
                .answer(permissionTargets(view)[0], option.id)
                .catch((error) => {
                  // The socket's control lanes were full, so nothing was
                  // applied; the code says to send it again, as a client must.
                  if (error?.code === "temporarily_unavailable") {
                    answered.delete(waiting.review)
                    return
                  }
                  // A restart can drop the answer's acknowledgement, not the
                  // answer: the turn must still complete, checked below.
                  if (run.restarts === restarts)
                    failures.push(
                      `background ${n} at ${new Date().toISOString()}: answer: ${explain(error)}`,
                    )
                })
            }
            return ended(current)
          },
          120,
        )
        if (done?.status !== "completed")
          failures.push(
            `background ${n} turn ${turn} ended ${done?.status ?? "missing"}${done?.error ? ` (${done.error})` : ""}`,
          )
        else if (watch) watched(done, failures)
      } finally {
        run.leave()
      }
    }
  } catch (error) {
    failures.push(`background ${n} at ${new Date().toISOString()}: ${explain(error)}`)
  }
  return { conversationId, failures }
}

async function startStack(options) {
  const profile = stressProfile(options)
  const knobs = knobsFrom(options)
  const selected = selectedPlan(
    knobs,
    options.only,
    profile.scenario,
    profile.agent,
    options.shard,
  )
  // Linking listens on every interface, as Settings sets it up, so the
  // gateway announces itself; clients on this machine dial it on loopback.
  const nativePort = await freePort()
  const nativeAddress = `127.0.0.1:${nativePort}`
  const nativeListen = `0.0.0.0:${nativePort}`
  const directory = mkdtempSync(join(tmpdir(), "nessa-stress-"))
  const sockets =
    process.platform === "win32"
      ? join(directory, "sockets")
      : mkdtempSync("/tmp/nessa-sock-")
  const nativeContext = undefined
  // Stop's dispatch assertion also runs without an exported evidence folder.
  const recordingDirectory = options.evidence ?? join(directory, "recording")
  const scenario = join(directory, "stress.json")
  writeFileSync(
    scenario,
    JSON.stringify(
      stressScenario({
        agent: profile.agent,
        longChunks: LONG_CHUNKS,
        longChunkBytes: LONG_CHUNK_BYTES,
        oversizedChunks: OVERSIZED_CHUNKS,
      }),
    ),
  )
  if (options.evidence) {
    mkdirSync(options.evidence, { recursive: true })
    writeFileSync(
      join(options.evidence, "plan.txt"),
      `${JSON.stringify({ ...knobs, profile, desktopLiveRecord: options.desktopLiveRecord })}\n${options.only ? `SELECTED SCOPE: ${options.only}\n` : options.shard ? `SHARD ${options.shard} OF THE FULL PLAN\n` : "FULL PLAN\n"}${describe(selected)}\n`,
    )
  }
  const servers = []
  const collector = knobs.telemetries > 0 ? await startFakeOtlp() : null
  const closeFixtures = async () => {
    const outcomes = await Promise.allSettled([fixtureSet?.close(), collector?.close()])
    rmSync(directory, { recursive: true, force: true })
    rmSync(sockets, { recursive: true, force: true })
    const failures = outcomes
      .filter((entry) => entry.status === "rejected")
      .map((entry) => entry.reason)
    if (failures.length)
      throw new AggregateError(failures, "stress fixture cleanup failed")
  }
  let fixtureSet
  try {
    fixtureSet = await startFixtures(
      neededBy(selected.map((step) => ({ plan: stepPlans[step.kind] }))),
      {
        directory,
        postgres: process.env.NESSA_STRESS_POSTGRES_URL,
        harness: "single",
        knobs,
        agent: profile.agent,
      },
    )
  } catch (error) {
    return closeAfterFailure(error, closeFixtures)
  }
  const environment = {
    ...fixtureSet.environment,
    ...(profile.agent === "opencode"
      ? { OPENCODE_API_KEY: "stress-fixture-placeholder" }
      : {}),
    ...(profile.agent === "kiro" ? { KIRO_API_KEY: "stress-fixture-placeholder" } : {}),
    ...(nativeContext ? { CLAUDE_CONFIG_DIR: nativeContext.baseline } : {}),
    NESSA_SOCKET_DIR: sockets,
    ...(options.desktopLiveRecord
      ? { RUST_LOG: "info,nessa_client_core::retained::carrier::grant_live=debug" }
      : {}),
  }
  let stack
  try {
    const refusals = join(directory, "refusals")
    mkdirSync(refusals, { recursive: true })
    stack = await startGatewayStack(options, INSTANCE, {
      vault: true,
      environment,
      servers,
      telemetry: collector
        ? { otel: { enabled: true, endpoint: collector.endpoint } }
        : undefined,
      as: "panel",
      scenario,
      nativeContext,
      model: profile.model,
      evidence: recordingDirectory,
      limits: { agentIdleSeconds: 0 },
      refusals,
      others: [
        ...new Set([...(nativeContext && options.agent !== "claude" ? ["claude"] : [])]),
      ],
      native: {
        enabled: false,
        listenAddress: nativeListen,
        ...(options.desktopLiveRecord ? { desktopLiveRecord: true } : {}),
        tunnel: { enabled: false, ingress: `127.0.0.1:${await freePort()}` },
      },
    })
    const { agents } = await stack.client.agents.list()
    stack.profile = selectStressFixture(profile, agents)
    stack.refusals = refusals
    stack.gatewayPath = environment.PATH ?? process.env.PATH ?? ""
  } catch (error) {
    return closeAfterFailure(error, () =>
      stack ? closeStack(stack.close) : closeFixtures(),
    )
  }
  const close = stack.close
  stack.close = () => closeStack(close)
  async function closeStack(close) {
    try {
      await close()
    } catch (error) {
      return closeAfterFailure(error, closeFixtures)
    }
    await closeFixtures()
  }
  return panelTarget(stack, () => ({
    knobs,
    profile: stack.profile,
    agent: options.agent,
    acpRecording: join(recordingDirectory, "acp.jsonl"),
    nativeAddress,
    nativeListen,
    collector,
    fixtures: fixtureSet.handles,
    scenario,
    nativeContext,
    scratch: directory,
    endpoint: stack.gateway.url.replace(/^http/, "ws"),
  }))
}

await main(
  meta,
  async ({ options, rep, target: stack }) => {
    const knobs = stack.knobs
    const planned = selectedPlan(
      knobs,
      options.only,
      stack.profile.scenario,
      stack.agent,
      options.shard,
    )
    log(
      `conversation-stress ${JSON.stringify({ ...knobs, profile: stack.profile })}\n${describe(planned)}`,
    )
    const origin = new URL(stack.url).origin
    await withEngines(options, rep, async (engine, browser) => {
      const layout = options.layouts[0]
      await stack.vault.unlock()
      let restartConsole
      let reviewAnswers
      let accessRefusals
      const gateway = new URL(stack.gateway.url)
      const contentPolicy = appConnectPolicy([gateway.origin, `ws://${gateway.host}`])
      const opened = await openPage(browser, {
        contentPolicy,
        preparePage: async (page) => {
          await stack.vault.install(page)
          restartConsole = observeGatewayRestarts(page, stack.endpoint)
          reviewAnswers = observeReviewAnswers(page, stack.endpoint)
          accessRefusals = observeAccessRefusals(page, stack.endpoint)
        },
        url: `${origin}/desktop.html`,
        layout,
        lines: { engine, layout },
        initScripts: [
          [
            gatewayHost,
            {
              endpoint: stack.endpoint,
              credential: stack.credential,
              notices: true,
              starting: STARTING,
              zoomSteps: windowZoom.steps,
            },
          ],
        ],
      })
      // The probe's own refusal is the console line it is expected to leave.
      opened.noteHarmless(new RegExp(escapeRegExp(POLICY_PROBE)))
      const run = new Run(stack, opened, knobs, restartConsole, waitFor)
      run.windowAs = async (credential) => {
        const unlocked = await waitFor(
          () =>
            stack.vault.unlock().then(
              () => true,
              () => false,
            ),
          10_000,
        )
        if (!unlocked) throw new Error("the vault does not unlock for another window")
        return openPage(browser, {
          contentPolicy,
          preparePage: (page) => stack.vault.install(page),
          url: `${origin}/desktop.html`,
          layout,
          lines: { engine, layout, person: "other" },
          initScripts: [
            [
              gatewayHost,
              {
                endpoint: stack.endpoint,
                credential,
                notices: true,
                starting: STARTING,
                zoomSteps: windowZoom.steps,
              },
            ],
          ],
        })
      }
      run.windowOn = async (other) => {
        const at = new URL(other.url)
        return openPage(browser, {
          contentPolicy: appConnectPolicy([at.origin, `ws://${at.host}`]),
          preparePage: (page) => stack.vault.install(page),
          url: `${origin}/desktop.html`,
          layout,
          lines: { engine, layout, person: "other" },
          initScripts: [
            [
              gatewayHost,
              {
                endpoint: other.url.replace(/^http/, "ws"),
                credential: panelCredential(other),
                notices: true,
                starting: STARTING,
                zoomSteps: windowZoom.steps,
              },
            ],
          ],
        })
      }
      run.reviewAnswers = reviewAnswers
      run.reviewAnswerEvidence = []
      run.accessRefusals = accessRefusals
      run.accessRefusalEvidence = []
      run.evidence = options.evidence
      run.desktopLiveRecord = options.desktopLiveRecord
      run.engine = engine
      const base = {
        engine,
        layout,
        scope: options.only
          ? `selected:${options.only}`
          : options.shard
            ? `shard:${options.shard}`
            : "full",
      }
      let followers = []
      const execute = async () => {
        await assertPolicyHolds(opened.page, contentPolicy)
        const id = randomUUID()
        const first = `${STRESS.reply} main s${knobs.seed} ${engine}`
        const setup = []
        await run.client.conversation.create({ conversationId: id, agent: stack.agent })
        await run.client.conversation.submit(run.client.conversation.prepare(id, first))
        await settled(run, id, new Set(), first, "completed", setup)
        run.main = { id, title: await titleOf(run, id) }
        // A previous engine's restart can leave the shared gateway vault locked.
        await unlockRequestedVault(run.client, run.page)
        await openStressConversation(run.page, run.main.id, run.main.title)
        const initial = await readWithReviews(run.client, run.main.id)
        const verifiedProfile = requireStressCapabilities(stack.profile, {
          modelId: initial.runtime?.model,
          approvalModes: initial.approvalModes,
        })
        if (initial.approvalMode !== "ask")
          setup.push("the stress fixture did not start in Ask")
        if (run.evidence)
          writeView(run.evidence, `views/${engine}-profile.json`, verifiedProfile)
        if (setup.length) {
          rep.add({ name: "setup", ...base, failures: setup })
          return
        }
        run.background = Array.from({ length: knobs.parallel }, (_, n) =>
          background(run, n),
        )
        const { subscriptionLimits } = await import("@nessa/client")
        followers = Array.from(
          { length: knobs.followers },
          (_, n) =>
            new Follower({
              n,
              connect: () => connectClient(stack.gateway, INSTANCE, "panel"),
              limits: subscriptionLimits,
              random: random(knobs.seed * 1_000 + n + 1),
              mainId: run.main.id,
              deleted: run.deleted,
            }),
        )
        await Promise.all(followers.map((each) => each.start()))
        let stopped = null
        for (const step of planned) {
          const name = `${String(step.index).padStart(3, "0")} ${step.kind}`
          if (stopped) {
            rep.add({ name, ...base, cannotRun: true, error: `not run: ${stopped}` })
            continue
          }
          run.failureConversationId = null
          const entry = await reportStressStep(
            rep,
            { name, ...base },
            step,
            async (failures) => {
              const restarts = run.restarts
              await steps[step.kind](run, step, failures)
              if (run.restarts !== restarts) await unlockAfterRestart(run)
              await noDialogLeftOpen(run.page, failures)
              await mainNotLeftAway(run, failures)
            },
          )
          if (!entry.ok) {
            stopped = `${name} did not hold`
            if (options.evidence) {
              const view = await readFailureView(run, readWithReviews).catch(() => null)
              if (view)
                writeView(
                  options.evidence,
                  `views/${engine}-${name.replace(" ", "-")}.json`,
                  view,
                )
              await run.page
                .screenshot({
                  path: join(options.evidence, `${engine}-${name.replace(" ", "-")}.png`),
                })
                .catch(() => {})
            }
          }
        }
        const done = await Promise.all(run.background)
        rep.add({
          name: "background",
          ...base,
          seen: { conversations: done.length, turns: knobs.turns },
          failures: done.flatMap((each) => each.failures),
        })
        rep.add({
          name: "at rest",
          ...base,
          failures: await atRest(run, [
            run.main.id,
            ...run.owned,
            ...run.checked,
            ...done.map((each) => each.conversationId),
          ]),
        })
        await Promise.all(followers.map((each) => each.settle()))
        const followed = []
        for (const each of followers) followed.push(...(await each.check(run.client)))
        rep.add({
          name: "followers",
          ...base,
          seen: followers.map((each) => ({
            conversations: each.events.size,
            ...each.counts,
          })),
          failures: followed,
        })
        if (options.evidence) {
          const view = await readWithReviews(run.client, run.main.id).catch(() => null)
          if (view) writeView(options.evidence, `views/${engine}-main.json`, view)
        }
      }
      const closeEngine = async () => {
        await Promise.allSettled(run.background)
        await Promise.allSettled(followers.map((each) => each.close()))
        stack.client = run.client
        try {
          await opened.close()
        } finally {
          restartConsole.dispose()
          reviewAnswers.dispose()
          accessRefusals.dispose()
        }
      }
      await withCleanup(execute, closeEngine)
    })
  },
  startStack,
  (text) => text.replaceAll(FAKE_VOICE_KEY, "[fake key omitted]"),
)
