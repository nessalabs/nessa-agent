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
 * Build the gateway first (`cargo build -p nessa-server`), the peer
 * example the `peer` step enrolls
 * (`cargo build -p nessa-client-core --example read_only_sync`) and the app
 * server runner the `dynamicApps` step starts
 * (`cargo build -p nessa-app-package --example app_server`). How to add
 * a step is in CODING_STANDARDS.md, "Conversation stress".
 *
 *   pnpm test:e2e:stress                        # the pull request's run
 *   pnpm test:e2e:stress -- --rounds 60 --parallel 12 --seed 7
 *   NESSA_STRESS_ROUNDS=60 pnpm test:e2e:stress # the same, from the environment
 */
import { css } from "./lib/selectors.mjs"
import { CannotRun, closeAfterFailure, log } from "./lib/cli.mjs"
import { FAKE_VOICE_KEY, startFakeRealtime } from "./lib/fake-realtime.mjs"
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
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import {
  connectClient,
  panelTarget,
  startGatewayStack,
  waitFor,
} from "./lib/gateway-stack.mjs"
import { dirname, join } from "node:path"
import { disposableGithubEnvironment, startFakeGithub } from "./lib/fake-github.mjs"
import { endBoxes, prepareCloudBoxHost } from "./lib/cloud-box-host.mjs"
import { freePort } from "./lib/server.mjs"
import {
  inspectVoiceShutdown,
  voiceFixtureEvidence,
} from "./lib/voice-fixture-evidence.mjs"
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
import { phoneFilesVerifier } from "./lib/stress-input-files.mjs"
import { preparePairedCatalogue } from "./lib/stress-paired-catalogue.mjs"
import { randomUUID } from "node:crypto"
import { readFailureView } from "./lib/stress-close.mjs"
import { readWithReviews } from "../../../scripts/conversation-smoke/reviews.mjs"
import { repoRoot } from "../../../scripts/mcp-test-server/local-gateway.mjs"
import { reportStressStep } from "./lib/stress-step-evidence.mjs"
import {
  requireStressCapabilities,
  selectStressFixture,
  stressProfile,
} from "./lib/stress-profile.mjs"
import { spawnSync } from "node:child_process"
import { startFakeBoat } from "./lib/fake-boat.mjs"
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
  PARK_IDLE_SECONDS,
  atRest,
  ended,
  escapeRegExp,
  explain,
  otherAgent,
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
  --agent claude|codex|opencode|kiro
                        the harness protocol (default: claude); OpenCode and
                        Kiro run only providerConversation with Ask-only access
  --model <id>          explicit scripted model; defaults to the shared agent fixture
  --accessScenario full|ask-only
                        full requires advertised Ask/Auto/Full; ask-only requires
                        only Ask and verifies Full refusal, never Full success.
                        Codex examples: --model gpt-6-astra for full;
                        --model gpt-5.6-terra --accessScenario ask-only on Linux.
  --evidence <dir>      write the plan, acp.jsonl, mcp.jsonl, gateway.log and views/
  --only <kinds>        explicit comma-separated selected-step qualification; keeps
                        all knobs/deadlines and reports selected scope, not a full run`,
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
  const open = page.locator('[data-slot="dialog-overlay"][data-state="open"]')
  if (await waitFor(async () => (await open.count()) === 0, 3_000)) return
  const named = await page
    .locator(
      '[role="dialog"][data-state="open"], [role="alertdialog"][data-state="open"]',
    )
    .first()
    .evaluate(
      (dialog) =>
        dialog.getAttribute("aria-label") ??
        dialog.querySelector('[data-slot="dialog-title"], h1, h2')?.textContent ??
        dialog.className,
    )
    .catch(() => "unnamed")
  failures.push(`the step left a dialog open: ${named}`)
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
    failures.push(
      `the step left the main chat scrolled away from its newest turn; ${await scrollWatchReport(run.page)}`,
    )
}

async function scrollWatchStart(page) {
  await page
    .evaluate(() => {
      const watch = { log: [], stop: false, last: new Map() }
      if (window.__scrollWatch) window.__scrollWatch.stop = true
      window.__scrollWatch = watch
      const t0 = performance.now()
      const note = (ev, el, index) => {
        const entry = [
          ev,
          Math.round(performance.now() - t0),
          index,
          Math.round(el.scrollTop),
          Math.round(el.scrollHeight),
          Math.round(el.clientHeight),
          (() => {
            const floor = el.querySelector("[data-virtual-floor]")
            const stack = el.querySelector('[data-slot="virtual-stack"]')
            return floor && stack
              ? `fl${floor.style.top}/st${Math.round(stack.getBoundingClientRect().height)}`
              : "nofloor"
          })(),
        ]
        watch.log.push(entry.join(","))
        if (watch.log.length > 400) watch.log.splice(0, watch.log.length - 400)
      }
      const scrollers = () =>
        Array.from(document.querySelectorAll(".workspace-transcript"))
      document.addEventListener(
        "scroll",
        (event) => {
          const list = scrollers()
          const index = list.indexOf(event.target)
          if (index >= 0) note("s", event.target, index)
        },
        { capture: true, passive: true },
      )
      const frame = () => {
        if (watch.stop) return
        scrollers().forEach((el, index) => {
          const key = `${Math.round(el.scrollTop)},${Math.round(el.scrollHeight)},${el.clientHeight}`
          if (watch.last.get(index) !== key) {
            watch.last.set(index, key)
            note("f", el, index)
          }
        })
        requestAnimationFrame(frame)
      }
      requestAnimationFrame(frame)
    })
    .catch(() => {})
}

async function scrollWatchReport(page) {
  return page
    .evaluate(() => {
      const watch = window.__scrollWatch
      const panes = Array.from(document.querySelectorAll(".workspace-transcript")).map(
        (el, index) => {
          const stack = el.querySelector('[data-slot="virtual-stack"]')
          const rows = stack
            ? Array.from(stack.children)
                .slice(-8)
                .map(
                  (row) =>
                    `${row.dataset.key ?? (row.dataset.virtualSpace !== undefined ? "space" : row.tagName)}:${Math.round(row.getBoundingClientRect().height)}`,
                )
            : []
          const after = stack
            ? Array.from(stack.parentElement?.children ?? [])
                .slice(Array.from(stack.parentElement.children).indexOf(stack) + 1)
                .map(
                  (child) =>
                    `${child.className || child.tagName}:${Math.round(child.getBoundingClientRect().height)}`,
                )
            : []
          return `pane${index}{top ${Math.round(el.scrollTop)} height ${el.scrollHeight} client ${el.clientHeight} rows ${stack?.children.length ?? 0} last [${rows.join(" ")}] after [${after.join(" ")}] view ${el.dataset.transcriptView ?? ""} focused ${!!el.closest("[data-focused], .focused")}}`
        },
      )
      return `${panes.join(" ")} log ${(watch?.log ?? []).slice(-160).join(" | ")}`
    })
    .catch((error) => `no scroll report: ${error.message}`)
}

/**
 * Nessa's own shell tool as the gateway's managed `nessa` server: the
 * `nessa-mcp` built beside the gateway, working in a directory of the run's.
 */
function shellServer(directory) {
  const gateway = process.env.MCP_LIVE_NESSA ?? join(repoRoot, "target/debug/nessa")
  const command = join(dirname(gateway), "nessa-mcp")
  if (!existsSync(command))
    throw new CannotRun(
      `build the shell tool first (cargo build -p nessa-mcp): ${command}`,
    )
  const workspace = join(directory, "shell-workspace")
  mkdirSync(workspace)
  return {
    name: "nessa",
    command,
    args: ["--workspace", workspace, "--audit-directory", join(directory, "shell-audit")],
  }
}

/**
 * How far the fake GitHub's clock runs behind this machine's: past the issue
 * sync's five-minute margin, so a scan that started on this machine's clock
 * would miss an edit (nessa-agent#1557).
 */
const GITHUB_CLOCK_BEHIND = 600

/**
 * The places the gateway offers a new conversation (`agents.list`
 * `environments`), once `holds` is true of them; what they last were after
 * 30 s otherwise. A worker that connects or leaves changes them.
 */
/**
 * The `tunnel` step's stand-in cloudflared (`lib/fake-cloudflared.mjs`),
 * written into `directory` with this node as its interpreter: the gateway
 * starts it with no PATH, and one exec keeps the name it records.
 */
function fakeCloudflared(directory) {
  const source = readFileSync(
    new URL("./lib/fake-cloudflared.mjs", import.meta.url),
    "utf8",
  )
  const program = join(directory, "cloudflared")
  writeFileSync(program, `#!${process.execPath}\n${source.replace(/^#!.*\n/, "")}`)
  chmodSync(program, 0o755)
  return program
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
  const selected = selectedPlan(knobs, options.only, profile.scenario, profile.agent)
  if (
    ["opencode", "kiro"].includes(profile.agent) &&
    (profile.scenario !== "ask-only" ||
      selected.some((step) => step.kind !== "providerConversation") ||
      knobs.parallel > 0)
  )
    throw new CannotRun(
      `${profile.agent} requires --only providerConversation --accessScenario ask-only --parallel 0`,
    )
  if (selected.some((step) => step.kind === "inputFiles")) phoneFilesVerifier()
  if (selected.some((step) => step.kind === "pairedCatalogue"))
    await preparePairedCatalogue()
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
  const nativeContext =
    knobs.drifts > 0
      ? (() => {
          const paths = Object.fromEntries(
            ["directory", "workspace", "baseline"].map((key) => {
              const path = join(directory, `native-context-${key}`)
              mkdirSync(path)
              return [key, realpathSync(path)]
            }),
          )
          return { ...paths, channel: null }
        })()
      : undefined
  // Stop's dispatch assertion also runs without an exported evidence folder.
  const recordingDirectory = options.evidence ?? join(directory, "recording")
  const scenario = join(directory, "stress.json")
  writeFileSync(
    scenario,
    JSON.stringify(
      stressScenario({
        agent: profile.agent,
        reviews: knobs.reviews,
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
      `${JSON.stringify({ ...knobs, profile })}\n${options.only ? `SELECTED SCOPE: ${options.only}\n` : "FULL PLAN\n"}${describe(selected)}\n`,
    )
  }
  // The `github` step's GitHub, on this machine, which the gateway reads its
  // app from, and Nessa's own shell tool, where an agent's git and gh run.
  let servers = []
  try {
    if (knobs.githubs > 0) servers = [shellServer(directory)]
    // A second app server, so the window step's chat can hold two panel tabs.
    if (selected.some((step) => step.kind === "window"))
      servers.push({
        name: "panelpin",
        command: process.execPath,
        args: [join(repoRoot, "scripts/mcp-test-server/panel-pin.mjs")],
      })
  } catch (error) {
    rmSync(directory, { recursive: true, force: true })
    rmSync(sockets, { recursive: true, force: true })
    throw error
  }
  const github =
    knobs.githubs > 0
      ? await startFakeGithub({ clockBehindSeconds: GITHUB_CLOCK_BEHIND })
      : null
  // The `boatSignIn` step's Boat. Its access tokens last a minute, inside
  // the gateway's five-minute renewal margin, so every read of the
  // connection after sign-in renews it through the fake.
  const boat =
    knobs.boatSignIns > 0 || knobs.projectPlaces > 0 || knobs.cloudBoxes > 0
      ? await startFakeBoat({ expiresIn: 60 })
      : null
  // The `cloudbox` step's cloud: each box a directory here, running the
  // real bootstrap helper, this checkout's gateway and the tunnel stand-in.
  const cloudBoxHost =
    knobs.cloudBoxes > 0 || knobs.projectPlaces > 0
      ? prepareCloudBoxHost(directory, { cloudflared: fakeCloudflared(directory) })
      : null
  // The `voice` step's realtime provider, on this machine.
  const realtime = knobs.voices > 0 ? await startFakeRealtime() : null
  // The `telemetry` step's collector. With it the gateway exports for the
  // whole run, so every other step also runs with telemetry on.
  const collector = knobs.telemetries > 0 ? await startFakeOtlp() : null
  const closeFixtures = async () => {
    const outcomes = await Promise.allSettled([
      fixtureSet?.close(),
      github?.close(),
      boat?.close(),
      realtime?.close(),
      collector?.close(),
    ])
    if (cloudBoxHost) endBoxes(cloudBoxHost)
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
    ...(realtime
      ? {
          NESSA_VOICE_REALTIME: realtime.provider(join(directory, "voice-realtime.json")),
        }
      : {}),
    ...(github
      ? {
          ...disposableGithubEnvironment(),
          NESSA_GITHUB_APP: github.app(join(directory, "github-app.json")),
        }
      : {}),
    ...(boat ? { NESSA_BOAT_APP: boat.app(join(directory, "boat-app.json")) } : {}),
    // The `tunnel` step's cloudflared (debug builds only).
    NESSA_TUNNEL_PROGRAM: fakeCloudflared(directory),
    // The `namespaceLock` step's unix socket, beside the TCP port.
    NESSA_SOCKET_DIR: sockets,
    // The `cloudbox` step's cloud, on this machine (debug builds only).
    ...(cloudBoxHost ? { NESSA_CLOUD_BOX_HOST: cloudBoxHost } : {}),
  }
  let stack
  try {
    let restoreReport = null
    const refusals = join(directory, "refusals")
    mkdirSync(refusals, { recursive: true })
    stack = await startGatewayStack(options, INSTANCE, {
      vault: true,
      // The `webLogin` step opens the window the gateway itself serves.
      web: selected.some((step) => ["webLogin", "publicOrigin"].includes(step.kind)),
      beforeListen:
        knobs.restores > 0
          ? async ({ directory, stage, instance }) => {
              const bin = join(repoRoot, "target/debug/nessa-backup-restore")
              const destination = join(directory, "stress-restore")
              const namespace = join(directory, stage, "instances", instance)
              const result = spawnSync(
                bin,
                [
                  "prepare",
                  "--destination",
                  destination,
                  "--namespace",
                  namespace,
                  "--count",
                  String(knobs.restores),
                ],
                { encoding: "utf8" },
              )
              if (result.status !== 0) {
                throw new Error(
                  `stress restore prepare failed: ${result.stdout ?? ""}\n${result.stderr ?? ""}`,
                )
              }
              const line = result.stdout
                .trim()
                .split("\n")
                .filter((each) => each.includes('"prepared"'))
                .at(-1)
              restoreReport = JSON.parse(line)
            }
          : undefined,
      inspectFinalEvidence:
        realtime && selected.some((step) => step.kind === "voice")
          ? (gateway) => inspectVoiceShutdown(gateway, realtime, INSTANCE)
          : undefined,
      environment,
      servers,
      telemetry: collector
        ? { otel: { enabled: true, endpoint: collector.endpoint } }
        : undefined,
      webhooks:
        knobs.webhooks > 0
          ? [
              {
                principalId: "stress-webhook",
                url: "https://localhost/synthetic",
                macKey: Buffer.alloc(32, 7).toString("base64"),
              },
            ]
          : undefined,
      as: "panel",
      scenario,
      nativeContext,
      model: profile.model,
      evidence: recordingDirectory,
      limits: { agentIdleSeconds: knobs.parks > 0 ? PARK_IDLE_SECONDS : 0 },
      // Where the `unsigned` and `failedControl` steps ask the scripted agents
      // to refuse a call (`scripted-agent.mjs` `--refusals`).
      refusals,
      // The agent a `handoff` step switches its conversation to.
      others: [
        ...new Set([
          ...(knobs.handoffs > 0 || knobs.unsigned > 0
            ? [otherAgent(options.agent)]
            : []),
          ...(nativeContext && options.agent !== "claude" ? ["claude"] : []),
        ]),
      ],
      // Off, at a port of its own: the `linking` step turns it on from
      // Settings. Its tunnel too, at a loopback port of its own.
      native: {
        enabled: false,
        listenAddress: nativeListen,
        tunnel: { enabled: false, ingress: `127.0.0.1:${await freePort()}` },
      },
    })
    const { agents } = await stack.client.agents.list()
    stack.profile = selectStressFixture(profile, agents)
    stack.refusals = refusals
    // The PATH the gateway was started with: a step that changes it adds to
    // this one.
    stack.gatewayPath = environment.PATH ?? process.env.PATH ?? ""
    stack.restore = restoreReport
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
    github,
    boat,
    cloudBoxHost,
    realtime,
    collector,
    fixtures: fixtureSet.handles,
    scenario,
    nativeContext,
    // Removed when the stack closes.
    scratch: directory,
    endpoint: stack.gateway.url.replace(/^http/, "ws"),
  }))
}

await main(
  meta,
  async ({ options, rep, target: stack }) => {
    const knobs = stack.knobs
    const planned = selectedPlan(knobs, options.only, stack.profile.scenario, stack.agent)
    log(
      `conversation-stress ${JSON.stringify({ ...knobs, profile: stack.profile })}\n${describe(planned)}`,
    )
    const origin = new URL(stack.url).origin
    await withEngines(options, rep, async (engine, browser) => {
      const layout = options.layouts[0]
      // Each engine opens a fresh simulated app. Re-establish its owned
      // disposable vault session after the prior engine's gateway restarts.
      if (stack.realtime && planned.some((step) => step.kind === "voice")) {
        const fixture = await reportStressStep(
          rep,
          { name: "voice fixture", engine, layout },
          { kind: "voice fixture" },
          (failures) =>
            voiceFixtureEvidence(stack, INSTANCE, failures, async () => {
              await stack.vault.unlock()
              if (!(await waitFor(() => !stack.realtime.open(), 10_000)))
                throw new Error("the prior engine left a fake voice call open")
              if (
                (await stack.client.voice.status()).keySaved &&
                (await stack.client.voice.forgetKey()).keySaved
              )
                throw new Error("the prior engine left a fake voice key saved")
            }),
        )
        if (!fixture.ok) return
      } else await stack.vault.unlock()
      let restartConsole
      let reviewAnswers
      let accessRefusals
      const gateway = new URL(stack.gateway.url)
      // The packaged window's connect-src, plus the ports only this check
      // has: its own gateway's, and the fake voice provider the window's
      // scripted transport calls in place of WebRTC. A read the app's policy
      // blocks fails here too (`paste`, `attach`). A Cloud Box's tunnel
      // stand-in answers on a loopback port of its own over plain ws, where
      // the app reaches a real box at a wss:// address its `https:` allows.
      const contentPolicy = appConnectPolicy([
        gateway.origin,
        `ws://${gateway.host}`,
        ...(stack.realtime ? [stack.realtime.socketOrigin] : []),
        ...(stack.cloudBoxHost ? ["ws://127.0.0.1:*"] : []),
      ])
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
      run.reviewAnswers = reviewAnswers
      run.reviewAnswerEvidence = []
      run.accessRefusals = accessRefusals
      run.accessRefusalEvidence = []
      run.evidence = options.evidence
      run.engine = engine
      const base = {
        engine,
        layout,
        scope: options.only ? `selected:${options.only}` : "full",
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
          const label = step.kind === "providerConversation" ? ` ${step.agent}` : ""
          const name = `${String(step.index).padStart(3, "0")} ${step.kind}${label}`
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
              await scrollWatchStart(run.page)
              const action = () => steps[step.kind](run, step, failures)
              await (step.kind === "voice" && stack.realtime
                ? voiceFixtureEvidence(stack, INSTANCE, failures, action)
                : action())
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
