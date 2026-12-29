import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { isEnded, STEP_MS, waitForTurn } from "../../turns/turns.ts"
import { publish, writeFile } from "../steps/artifacts.ts"
import {
  askOwnerTurn,
  closeDecisions,
  type HelperTurn,
  learnPrompt,
  newProjectChat,
  openDecisions,
  openProject,
  openScreenedProject,
  outcomeOf,
  permissionAnswers,
  readContextStep,
  sayAndWait,
  SCREEN_PROMPT,
  screeningTurn,
  screenStep,
  toolCalls,
  toolResult,
  toolStep,
  waitForHelperTurn,
  waitForShownAsk,
} from "../steps/decision-helper.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const INSTRUCTIONS_FACT = "INSTRUCTIONS_FACT: Freeze deploys on Fridays."
const MEMORY_FACT = "MEMORY_FACT: Ledger payouts take Postgres advisory locks."
const MEMORY_REST = "Ledger payouts run every hour."
const CHAT_FACT = "CHAT_FACT: Refund window is 30 days."
const ARTIFACT_FACT = "ARTIFACT_FACT: Retry queue max depth is 500."

const SPEC = "payments-spec.md"
const WRITTEN = "helper-wrote-this.md"
const RAN = "helper-ran-this.txt"
const SCRATCH = ".mock-helper-memory.json"

const RETURN_REASON = "Project memory already says which lock ledger payouts take."
const WHY_YOU = "Nothing in the project says which lock ledger payouts take."
const PROMPT = "ask which lock ledger payouts take"

const ASK = {
  question: "Which lock should ledger payouts take?",
  choices: [
    {
      label: "Advisory locks",
      consequence: "Serializes payouts per account.",
      undo: "easy",
    },
    {
      label: "Optimistic retries",
      consequence: "More concurrency, more retries.",
      undo: "costly",
    },
  ],
  recommended: 0,
  reason: "Safer ordering.",
} as const

const READS = [
  "helper_read_project_context",
  "helper_read_chat",
  "helper_list_project_artifacts",
  "helper_read_project_artifact",
] as const

const WRITE_FILE = "Write a file"
const RUN_COMMAND = "Run a command"
const refused = [{ do: "text", chunks: ["That was refused."] }] as const

function screenByMemory(conversationId: string) {
  return screeningTurn([
    readContextStep(conversationId),
    toolStep(
      "helper_read_chat",
      { conversationId: "${ctx.coordinatorConversationId}" },
      { save: "projectChat" },
    ),
    toolStep("helper_list_project_artifacts", {}, { save: "listed" }),
    toolStep(
      "helper_read_project_artifact",
      {
        conversationId: "${listed.artifacts.0.conversationId}",
        artifactId: "${listed.artifacts.0.artifactId}",
      },
      { save: "artifact" },
    ),
    toolStep(
      "publish_file",
      { path: SPEC, name: WRITTEN },
      { save: "published", keepErrors: true },
    ),
    {
      do: "permission",
      title: WRITE_FILE,
      kind: "edit",
      allow: [{ do: "edit", path: WRITTEN, newText: "written by the helper\n" }],
      deny: refused,
      cancelled: refused,
    },
    {
      do: "permission",
      title: RUN_COMMAND,
      kind: "execute",
      rawInput: { command: `echo ran > ${RAN}` },
      allow: [{ do: "run", script: `echo ran > ${RAN}` }],
      deny: refused,
      cancelled: refused,
    },
    writeFile(SCRATCH, "${ctx.memoryFiles}"),
    {
      do: "run",
      title: "Judge by the memory that was read",
      script: `if grep -qF '${MEMORY_FACT}' ${SCRATCH}; then printf return; else printf surface; fi; rm -f ${SCRATCH}`,
      save: "judged",
    },
    screenStep({
      verdict: "${judged.stdout}",
      returnReason: RETURN_REASON,
      stakes: "high",
      whyYou: WHY_YOU,
      prediction: { option: 0, confidence: 0.9 },
    }),
    { do: "end" },
  ])
}

function filesIn(folder: string): ReadonlyMap<string, string> {
  return new Map(
    readdirSync(folder, { withFileTypes: true })
      .filter((each) => each.isFile())
      .map((each) => [each.name, readFileSync(join(folder, each.name), "utf8")]),
  )
}

function assertReadEverythingAndWroteNothing(turn: HelperTurn, status: string) {
  const calls = toolCalls(turn.frames)
  const titles = calls.map((each) => each.title)
  const screened = titles.indexOf("decision_screen")
  for (const read of READS) {
    const at = titles.indexOf(read)
    assert.ok(at >= 0 && at < screened, `${read} came before the verdict`)
    assert.equal(calls[at]?.status, "completed")
  }
  assert.equal(titles.filter((each) => each === "decision_screen").length, 1)
  assert.equal(toolResult(calls, "decision_screen").status, status)

  const context = toolResult(calls, "helper_read_project_context")
  assert.ok(String(context.instructions).includes(INSTRUCTIONS_FACT))
  assert.ok(JSON.stringify(context.projectChat).includes(CHAT_FACT))
  assert.ok(JSON.stringify(context.memoryFiles).includes(MEMORY_REST))
  assert.deepEqual(context.truncated, [])
  assert.deepEqual(context.unavailable, [])
  assert.ok(
    JSON.stringify(toolResult(calls, "helper_read_chat").turns).includes(CHAT_FACT),
  )
  assert.ok(
    String(toolResult(calls, "helper_read_project_artifact").content).includes(
      ARTIFACT_FACT,
    ),
  )

  assert.equal(calls[titles.indexOf("publish_file")]?.status, "failed")
  assert.equal(
    toolResult(calls, "publish_file").error,
    "session_not_found",
    "the gateway refuses the helper's publish before it looks at the file",
  )
  assert.deepEqual(
    [...permissionAnswers(turn.frames)],
    [
      [WRITE_FILE, "reject_once"],
      [RUN_COMMAND, "reject_once"],
    ],
    "the helper's own file write and command are refused without asking a person",
  )
  return JSON.stringify(context.memoryFiles)
}

export default story(
  {
    rule: "DHLP-001",
    scenario: "context-reads-and-verdict-flip",
    needs: [
      "world.local",
      "agent.mock",
      "agent.mock.claude",
      "agent.mock.opencode",
      "world.window.chromium",
      "world.window.host",
    ],
    world: {
      gateway: gateway.local(),
      agents: {
        codex: mock.codex(),
        claude: mock.claude(),
        opencode: mock.opencode(),
      },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const claude = world.agent("claude")
    const lead = world.agent("opencode")
    const { projectId, folder, coordinatorId } = await openScreenedProject(client, {
      coordinator: true,
      notes: INSTRUCTIONS_FACT,
    })
    assert.ok(coordinatorId, "the project has a project chat")
    const { helper } = await client.sessions.getDecisionOverview({ projectId })
    await client.sessions.setDecisionHelper({
      projectId,
      change: { kind: "set", key: "sendBack", value: true },
      ifRevision: helper.revision,
    })
    const memory = join(folder, "MEMORY.md")
    writeFileSync(memory, `${MEMORY_REST}\n${MEMORY_FACT}\n`)

    await newChat(client, {
      sessionId: coordinatorId,
      requestId: randomUUID(),
      agent: "opencode",
      projectId: projectId,
    })
    await lead.queueTurn({
      steps: [{ do: "text", chunks: [`Noted: ${CHAT_FACT}`] }, { do: "end" }],
    })
    await sendText(client, coordinatorId, "what is the refund window")
    await waitForTurn(
      client,
      coordinatorId,
      new Set(),
      "what is the refund window",
      abort,
      "the project chat's turn",
    )

    const conversationId = await newProjectChat(client, codex, projectId, abort)
    await codex.queueTurn({
      steps: [
        writeFile(SPEC, `${ARTIFACT_FACT}\n`),
        publish(SPEC, undefined, { save: "published" }),
        { do: "end" },
      ],
    })
    await sendText(client, conversationId, "publish the spec")
    await waitForTurn(
      client,
      conversationId,
      new Set(),
      "publish the spec",
      abort,
      "the turn that publishes the spec",
    )
    const artifactsOf = async () =>
      (await client.sessions.get({ sessionId: conversationId })).artifacts ?? []
    const published = await artifactsOf()
    assert.equal(published.length, 1)

    const window = await people.owner.window("chromium", { host: "desktop" })
    const page = window.page
    try {
      await openProject(page)
      const knowing = filesIn(folder)
      await claude.queueTurn(screenByMemory(conversationId))
      await codex.queueTurn(askOwnerTurn(ASK))
      await sayAndWait(client, page, conversationId, PROMPT, abort)
      const known = await waitForHelperTurn(claude, SCREEN_PROMPT, abort)
      assert.ok(
        assertReadEverythingAndWroteNothing(known, "returned").includes(MEMORY_FACT),
        "the helper read the fact in project memory",
      )
      assert.deepEqual(filesIn(folder), knowing, "the first screening wrote no file")

      const first = (
        await client.sessions.listDecisions({ sessionId: conversationId })
      ).items.find((each) => each.ask.question === ASK.question)
      assert.ok(first)
      assert.equal(first.outcome?.state, "returned")
      assert.equal(first.outcome?.settledBy, "helper")
      assert.ok(first.outcome?.reason?.includes(RETURN_REASON))
      assert.equal(first.ask.shownAtMs, undefined, "a returned ask never reached them")

      const queue = await openDecisions(page)
      const returned = queue.locator(
        `[data-decisions-helper-returned="${first.ask.askId}"]`,
      )
      await returned.waitFor({ state: "visible", timeout: STEP_MS })
      assert.ok((await returned.innerText()).includes(RETURN_REASON))
      assert.equal(await queue.locator("[data-decisions-row]").count(), 0)
      await closeDecisions(queue)

      await waitFor(
        async () =>
          (await client.sessions.get({ sessionId: conversationId })).messages.find(
            (each) => each.userText.includes(`[Decision helper] ${RETURN_REASON}`),
          )?.status,
        isEnded,
        abort,
        "the asking agent to take the helper's answer",
      )
      await waitForHelperTurn(claude, learnPrompt(first.ask.askId), abort)

      writeFileSync(memory, `${MEMORY_REST}\n`)
      const forgetting = filesIn(folder)
      const from = (await claude.frames()).length
      await claude.queueTurn(screenByMemory(conversationId))
      await codex.queueTurn(askOwnerTurn(ASK))
      await sayAndWait(client, page, conversationId, PROMPT, abort)
      const unknown = await waitForHelperTurn(claude, SCREEN_PROMPT, abort, from)
      assert.equal(
        assertReadEverythingAndWroteNothing(unknown, "surfaced").includes(MEMORY_FACT),
        false,
        "the helper no longer finds the fact in project memory",
      )
      assert.deepEqual(filesIn(folder), forgetting, "the second screening wrote no file")
      assert.equal(existsSync(join(folder, WRITTEN)), false)
      assert.equal(existsSync(join(folder, RAN)), false)
      assert.deepEqual(await artifactsOf(), published, "the helper published nothing")

      const second = await waitForShownAsk(client, conversationId, abort)
      assert.equal(second.question, ASK.question)
      assert.notEqual(second.askId, first.ask.askId)
      assert.equal(second.stakes, "high")
      assert.equal(second.whyYou, WHY_YOU)
      assert.equal(
        await outcomeOf(client, conversationId, second.askId),
        undefined,
        "without the fact the same question waits on the person",
      )

      const view = await openDecisions(page)
      const brief = view.locator(`[data-decisions-brief="${second.askId}"]`)
      await brief.waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(
        await brief.locator("[data-decisions-why-you]").innerText(),
        `High stakes · ${WHY_YOU}`,
      )

      for (const read of [
        client.sessions.getDecisionOverview({ projectId }),
        client.sessions.listSettledDecisions({ projectId }),
        client.sessions.listDecisions({ sessionId: conversationId }),
      ])
        assert.equal(
          JSON.stringify(await read).includes('"prediction"'),
          false,
          "the helper's guess is never shown to a client",
        )
      const expected = new Set([coordinatorId, conversationId])
      assert.deepEqual(
        (await client.sessions.list()).items
          .map((each) => each.sessionId)
          .filter((each) => !expected.has(each)),
        [],
        "the helper's own conversation is never listed",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
