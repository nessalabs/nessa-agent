import { CannotRun } from "../lib/cli.mjs"
import { MODELS } from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { SAYS, STRESS } from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import { basename, isAbsolute, join } from "node:path"
import catalog from "../../../../crates/nessa-sdk/data/models.json" with { type: "json" }
import {
  chmodSync,
  existsSync,
  lstatSync,
  mkdtempSync,
  readFileSync,
  symlinkSync,
  writeFileSync,
} from "node:fs"
import { composerControls, css } from "../lib/selectors.mjs"
import { connectClient, waitFor } from "../lib/gateway-stack.mjs"
import {
  contextAudit,
  nativeContextEvents,
  nativeContextExists,
  newContextEvidence,
} from "../lib/stress-native-context.mjs"
import {
  openStressConversation,
  selectedStressConversation,
} from "../lib/stress-conversation.mjs"
import { setTimeout as sleep } from "node:timers/promises"
import { tmpdir } from "node:os"
import {
  INSTANCE,
  makeChannel,
  prompt,
  send,
  settled,
  titleOf,
} from "../lib/stress-shared.mjs"
import replyStep from "./reply.mjs"

/** How many times the plan runs this step, and where (`lib/stress-plan.mjs`). */
export const plan = {
  knob: "drifts",
  default: 1,
  what: "gateway restarts with a changed agent PATH and TMPDIR, then a send completes; a focused Claude context with old history also survives a fingerprint change and cold restart before its first input",
  shuffled: 480,
}

/**
 * drift: the gateway is stopped and started again with its staged
 * runtime directory moved and a different agent PATH and
 * TMPDIR, the way an app update stages a new tree and
 * re-registers the launchd job; the next message sent in the
 * window to the existing conversation is answered
 */
export default async function driftStep(run, step, failures) {
  await run.exclusive(async () => {
    await run.restartConsole.during(run.opened, async () => {
      const before = failures.length
      // The composer is already on screen. The window has come back only
      // once its new session socket has received a frame.
      let stop = () => {}
      const recovered = new Promise((resolve) => {
        const onSocket = (socket) => {
          if (!socket.url().endsWith("/session")) return
          const received = () => resolve(true)
          stop = () => {
            socket.off("framereceived", received)
            run.page.off("websocket", onSocket)
          }
          socket.once("framereceived", received)
        }
        run.page.on("websocket", onSocket)
        stop = () => run.page.off("websocket", onSocket)
      })
      const old = run.client
      run.restarts += 1
      const drifted = mkdtempSync(join(tmpdir(), "nessa-stress-drift-"))
      const path = `/opt/homebrew/bin:${run.stack.gatewayPath}`
      try {
        await run.stack.gateway.restart("SIGTERM", {
          overlay: {
            NESSA_AGENT_PATH: path,
            PATH: path,
            TMPDIR: drifted,
          },
          whileStopped: async () => moveStagedRuntime(run.stack.gateway.directory),
        })
        old.close()
        run.client = await connectClient(run.stack.gateway, INSTANCE, "panel")
        const back = await Promise.race([recovered, sleep(60_000).then(() => false)])
        if (!back)
          failures.push("the window did not come back after the agent path changed")
      } finally {
        stop()
      }
      return failures.length === before
    })
  })
  // The existing conversation still takes a message, in the window.
  if (failures.length === 0) await replyStep(run, step, failures)
  if (failures.length === 0) await unusedNativeContext(run, step, failures)
}

/**
 * Points the selected agent's command and its absolute file arguments at a
 * new directory. A script becomes a wrapper there that runs the real file:
 * a symlink would make `process.argv[1]` differ from the path the script
 * records, so it would never start, and a copy would break a root it
 * derives from its own path. The node binary and every other file are
 * symlinks, so the bytes stay where they are.
 */
function moveStagedRuntime(directory) {
  const configPath = join(directory, "ci", "instances", INSTANCE, "config.json")
  const config = JSON.parse(readFileSync(configPath, "utf8"))
  const runtime = config.agents.runtimes[config.agents.selected]
  const staged = mkdtempSync(join(tmpdir(), "nessa-stress-runtime-"))
  let n = 0
  const wrapScript = (path) => {
    const dest = join(staged, `${n++}-${basename(path)}`)
    writeFileSync(
      dest,
      `import { spawnSync } from "node:child_process"
import { realpathSync } from "node:fs"
const result = spawnSync(realpathSync(process.execPath), [${JSON.stringify(path)}, ...process.argv.slice(2)], { stdio: "inherit" })
process.exit(result.status ?? 1)
`,
    )
    return dest
  }
  const relocate = (path) => {
    if (typeof path !== "string" || !isAbsolute(path) || !existsSync(path)) return path
    if (lstatSync(path).isDirectory()) return path
    if (/\.(?:mjs|cjs|js)$/.test(path)) return wrapScript(path)
    const dest = join(staged, `${n++}-${basename(path)}`)
    symlinkSync(path, dest)
    return dest
  }
  runtime.command = relocate(runtime.command)
  // Only the staged runtime moves. An absolute argument such as
  // `--config /profiles/staging.toml` is the restoration identity.
  runtime.stagedRuntime = (runtime.stagedRuntime ?? []).map(relocate)
  writeFileSync(configPath, JSON.stringify(config))
  chmodSync(configPath, 0o600)
}

/** C13: a new native context with old SDK history is closed before its first input. */
async function unusedNativeContext(run, step, failures) {
  const native = run.stack.nativeContext
  if (!native) throw new Error("drift requires its focused native context fixture")
  await run.exclusive(async () => {
    let created = false
    if (!native.channel) {
      const model = catalog.models.find((each) => each.modelId === MODELS.claude)
      if (!model) throw new CannotRun("the catalog has no focused Claude model")
      native.channel = await makeChannel(run, failures, {
        name: `native-context-s${run.knobs.seed}`,
        folder: native.workspace,
        model,
      })
      if (!native.channel || failures.length) return
      if (native.channel.folder !== native.workspace)
        throw new Error("focused native channel did not retain its canonical workspace")
      created = true
    } else {
      await run.page
        .locator(`${css.sidebar} nav`)
        .getByText(native.channel.name, { exact: true })
        .first()
        .click({ timeout: 10_000 })
      await openStressConversation(
        run.page,
        native.channel.coordinatorConversationId,
        await titleOf(run, native.channel.coordinatorConversationId),
      )
    }
    const id = native.channel.coordinatorConversationId
    const oldText = prompt(run, STRESS.reply, step, ` native old ${run.engine}`)
    const home = run.page.locator(`${css.focusedPane} ${css.paneHome}`)
    // Creating the channel reserves its coordinator ID. The first UI send
    // materializes that conversation, so there is no snapshot to read yet.
    const previous = created
      ? new Set()
      : new Set(
          (await run.client.conversation.read(id)).messages.map(
            (each) => each.executionId,
          ),
        )
    if (created) {
      await home.locator(css.field).waitFor({ timeout: 15_000 })
      await home.locator(css.field).fill(oldText)
      await home.getByRole(...composerControls.send).click({ timeout: 10_000 })
      const selected = await waitFor(
        () => selectedStressConversation(run.page, oldText),
        30_000,
      )
      if (selected !== id)
        throw new Error("native context step did not send to its channel coordinator")
      run.sent.set(id, (run.sent.get(id) ?? 0) + 1)
    } else await send(run, id, oldText, failures, previous)
    if (!run.checked.includes(id)) run.checked.push(id)
    const { view: before } = await settled(
      run,
      id,
      previous,
      oldText,
      "completed",
      failures,
    )
    if (failures.length || !before) return
    if (before.model !== MODELS.claude)
      throw new Error("native context step did not select Claude")
    const { conversations } = await run.client.conversation.list({})
    if (
      conversations.filter((each) => each.channelId === native.channel.channelId)
        .length !== 1
    )
      throw new Error(
        "focused native workspace has more than its coordinator conversation",
      )
    const title = await titleOf(run, id)
    const reopen = async () => {
      await run.page
        .locator(`${css.sidebar} nav`)
        .getByText(native.channel.name, { exact: true })
        .first()
        .click({ timeout: 10_000 })
      await openStressConversation(run.page, id, title)
    }
    const auditDirectory = join(
      run.stack.gateway.directory,
      "ci",
      "instances",
      INSTANCE,
      "conversations",
      "audit",
    )
    const auditBefore = contextAudit(auditDirectory, id)
    const eventsBefore = nativeContextEvents(native.directory)
    const oldNative = eventsBefore
      .filter((each) => each.method === "session/prompt" && each.outcome === "accepted")
      .at(-1)?.sessionId
    if (!oldNative || !nativeContextExists(native.directory, oldNative))
      throw new Error("focused old input did not establish actual used native history")
    const changed = mkdtempSync(join(run.stack.scratch, "claude-context-changed-"))
    const oldIds = before.messages.map((each) => each.executionId)
    const sameIds = (view) =>
      JSON.stringify(view.messages.map((each) => each.executionId)) ===
      JSON.stringify(oldIds)
    let changedEnvironment = false
    const restart = async (overlay) => {
      await run.restartConsole.during(run.opened, async () => {
        const client = run.client
        run.restarts += 1
        await run.stack.gateway.restart("SIGTERM", overlay ? { overlay } : undefined)
        client.close()
        run.client = await connectClient(run.stack.gateway, INSTANCE, "panel")
        if (!(await run.restartConsole.readable(60_000)))
          throw new Error(
            "native context: browser workspace did not acknowledge restart recovery",
          )
        return true
      })
    }
    const published = async (audit, offset) =>
      waitFor(async () => {
        const events = nativeContextEvents(native.directory).slice(offset)
        const missing = events.find(
          (each) => each.method === "session/resume" && each.outcome === "missing",
        )
        if (missing) return { missing }
        const current = contextAudit(auditDirectory, id)
        if (newContextEvidence(audit.published, current.published).length !== 1)
          return null
        const openings = events.filter(
          (each) => each.method === "session/new" && each.outcome === "opened",
        )
        if (openings.length !== 1) return null
        const view = await run.client.conversation.read(id).catch(() => null)
        return view ? { view, audit: current, sessionId: openings[0].sessionId } : null
      }, 60_000)
    try {
      changedEnvironment = true
      await restart({ CLAUDE_CONFIG_DIR: changed })
      await reopen()
      await run.client.conversation.read(id).catch(() => null)
      const fresh = await published(auditBefore, eventsBefore.length)
      if (!fresh || fresh.missing) {
        failures.push(
          "native context: fingerprint change did not publish one fresh native context",
        )
        return
      }
      if (
        !sameIds(fresh.view) ||
        newContextEvidence(auditBefore.admitted, fresh.audit.admitted).length
      )
        throw new Error("fresh context acquired an input before the cold-reopen boundary")
      if (
        fresh.sessionId === oldNative ||
        nativeContextExists(native.directory, fresh.sessionId)
      )
        throw new Error(
          "fresh unused native context already has history or reused the old identity",
        )
      if (
        nativeContextEvents(native.directory)
          .slice(eventsBefore.length)
          .some((each) => each.method === "session/prompt")
      )
        throw new Error("a prompt reached the fresh context before its cold restart")
      const coldOffset = nativeContextEvents(native.directory).length
      // The same changed directory is retained: this is a cold reopen of the
      // published context, not another fingerprint change.
      await restart()
      const recordColdRefusal = () => {
        if (!run.evidence) return
        writeFileSync(
          join(run.evidence, `native-context-${run.engine}-${step.index}-refusal.json`),
          JSON.stringify(
            {
              conversationId: id,
              oldExecutionIds: oldIds,
              firstUnusedNative: fresh.sessionId,
              firstPhase: nativeContextEvents(native.directory).slice(
                eventsBefore.length,
                coldOffset,
              ),
              coldPhase: nativeContextEvents(native.directory).slice(coldOffset),
              coldAdmissions: newContextEvidence(
                fresh.audit.admitted,
                contextAudit(auditDirectory, id).admitted,
              ),
            },
            null,
            2,
          ),
        )
      }
      // The UI remains the restoration trigger. If native restoration removes
      // its composer, report the exact focused protocol failure instead of
      // attributing the existing opening deadline to an unrelated selector.
      try {
        await reopen()
      } catch (error) {
        const missing = nativeContextEvents(native.directory)
          .slice(coldOffset)
          .some(
            (each) =>
              each.method === "session/resume" &&
              each.outcome === "missing" &&
              each.sessionId === fresh.sessionId,
          )
        if (!missing) throw error
        recordColdRefusal()
        failures.push(
          "native context: cold reopen tried to resume the missing unused native ID",
        )
        return
      }
      await run.client.conversation.read(id).catch(() => null)
      const replacement = await published(fresh.audit, coldOffset)
      if (!replacement || replacement.missing) {
        recordColdRefusal()
        failures.push(
          replacement?.missing
            ? "native context: cold reopen tried to resume the missing unused native ID"
            : "native context: cold reopen did not publish a replacement native context",
        )
        return
      }
      if (
        replacement.sessionId === fresh.sessionId ||
        !sameIds(replacement.view) ||
        newContextEvidence(fresh.audit.admitted, replacement.audit.admitted).length
      )
        throw new Error(
          "cold replacement changed retained executions or admitted work before Send",
        )
      const coldEvents = nativeContextEvents(native.directory).slice(coldOffset)
      if (
        coldEvents.some(
          (each) => each.method === "session/resume" || each.method === "session/prompt",
        )
      )
        throw new Error("cold unused context was resumed or prompted before Send")
      const newText = prompt(run, STRESS.reply, step, ` native new ${run.engine}`)
      const known = await send(run, id, newText, failures, new Set(oldIds))
      const { view: after } = await settled(
        run,
        id,
        known,
        newText,
        "completed",
        failures,
      )
      if (failures.length || !after) return
      const added = after.messages.filter((each) => !oldIds.includes(each.executionId))
      if (
        after.messages.length !== before.messages.length + 1 ||
        added.length !== 1 ||
        added[0].userText !== newText ||
        added[0].status !== "completed" ||
        JSON.stringify(
          after.messages.slice(0, oldIds.length).map((each) => each.executionId),
        ) !== JSON.stringify(oldIds)
      )
        failures.push(
          "native context: cold reopen did not retain old executions and complete exactly one new input",
        )
      const pane = run.page.locator(css.focusedPane)
      const count = async (role, text) =>
        pane
          .locator(css.message)
          .filter({ hasText: text })
          .evaluateAll(
            (rows, role) =>
              rows.filter((row) => row.getAttribute("data-role") === role).length,
            role,
          )
      const shown = await waitFor(
        async () =>
          (await count("user", oldText)) === 1 &&
          (await count("agent", `${SAYS.echo}${oldText}`)) === 1 &&
          (await count("user", newText)) === 1 &&
          (await count("agent", `${SAYS.echo}${newText}`)) === 1,
        15_000,
      )
      if (!shown)
        failures.push(
          "native context: focused pane does not show the retained old exchange and exactly one new reply",
        )
      const finalEvents = nativeContextEvents(native.directory).slice(coldOffset)
      const prompts = finalEvents.filter((each) => each.method === "session/prompt")
      if (
        prompts.length !== 1 ||
        prompts[0].sessionId !== replacement.sessionId ||
        !nativeContextExists(native.directory, replacement.sessionId)
      )
        failures.push(
          "native context: replacement did not receive exactly the new prompt with persisted native history",
        )
      if (run.evidence) {
        writeFileSync(
          join(run.evidence, `native-context-${run.engine}-${step.index}.json`),
          JSON.stringify(
            {
              conversationId: id,
              oldExecutionIds: oldIds,
              newExecutionId: added[0]?.executionId,
              oldNative,
              firstUnusedNative: fresh.sessionId,
              replacementNative: replacement.sessionId,
              firstPhase: nativeContextEvents(native.directory).slice(
                eventsBefore.length,
                coldOffset,
              ),
              coldPhase: finalEvents,
              focusedPane: shown,
            },
            null,
            2,
          ),
        )
        await pane.screenshot({
          path: join(run.evidence, `native-context-${run.engine}-${step.index}.png`),
          scale: "css",
        })
      }
    } finally {
      if (changedEnvironment) await restart({ CLAUDE_CONFIG_DIR: native.baseline })
      await run.page
        .locator(`${css.sidebar} nav`)
        .getByText("Conversations", { exact: true })
        .first()
        .click({ timeout: 10_000 })
      await openStressConversation(run.page, run.main.id, run.main.title)
    }
  })
}
