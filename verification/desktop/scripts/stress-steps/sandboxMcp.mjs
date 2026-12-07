import {
  SAYS,
  STRESS,
  TRACE_CALLS,
} from "../../../../scripts/mcp-test-server/scenarios/stress.mjs"
import {
  SERVER,
  serverScript,
} from "../../../../scripts/mcp-test-server/local-gateway.mjs"
import { turnEnded } from "../../../../scripts/mcp-test-server/evidence.mjs"
import { CannotRun, log } from "../lib/cli.mjs"
import { waitFor } from "../lib/gateway-stack.mjs"
import { startSandboxGateway } from "../lib/sandbox-gateway.mjs"
import { explain, shows } from "../lib/stress-shared.mjs"

export const plan = {
  knob: "sandboxMcps",
  default: 1,
  what: "a turn in a sandbox chat calls the gateway's MCP server three times through the runner (two calls answered, one refused by the server), the gateway keeps each call with its status, the window shows the agent's answer, a second turn in the same sandbox calls it again, and a third starts a background command that runs in the sandbox and settles its tool row with its output; the gateway refused no stand-in",
  after: 358,
}

const INSTANCE = "sandbox-mcp"

async function traced(stack, conversationId, label, say) {
  const text = `${STRESS.trace} ${label}`
  if (!(await stack.type(conversationId, text))) {
    say(`the window's composer kept "${label}" after Send`)
    return
  }
  let view
  let turn
  await waitFor(async () => {
    view = await stack.client.conversation.read(conversationId)
    turn = view.messages.find((each) => each.userText === text)
    return turn && turnEnded(turn.status)
  }, 120_000)
  if (turn?.status !== "completed") {
    say(
      `the turn "${label}" ended ${turn?.status ?? "never"}: ${JSON.stringify(turn?.parts ?? [])}`,
    )
    return
  }
  const tools = view.tools.filter((tool) => tool.executionId === turn.executionId)
  if (tools.length !== TRACE_CALLS.length) {
    say(`the turn "${label}" kept ${tools.length} calls, not ${TRACE_CALLS.length}`)
    return
  }
  for (const [index, tool] of tools.entries()) {
    const call = TRACE_CALLS[index]
    if (tool.status !== call.status)
      say(
        `"${label}": call ${index + 1} (${call.tool}) is ${tool.status}, not ${call.status}`,
      )
  }
  if (!(await shows(stack.page, `${SAYS.trace}${text}`)))
    say(`the window never showed the agent's answer to "${label}"`)
}

async function backgrounded(stack, conversationId, label, say) {
  const text = `${STRESS.background} ${label}`
  if (!(await stack.type(conversationId, text))) {
    say(`the window's composer kept "${label}" after Send`)
    return
  }
  let task
  await waitFor(async () => {
    const view = await stack.client.conversation.read(conversationId)
    const turn = view.messages.find((each) => each.userText === text)
    task = view.tools.find(
      (tool) => tool.executionId === turn?.executionId && tool.backgroundTaskId,
    )
    return task && task.status !== "running"
  }, 120_000)
  if (task?.status !== "completed") {
    say(`the background task of "${label}" is ${task?.status ?? "missing"}`)
    return
  }
  if (!task.details.includes("background-stress-output"))
    say(`the background task of "${label}" lost its output: ${task.details}`)
  if (!(await shows(stack.page, SAYS.backgroundFinished)))
    say(`the window never showed the agent's word after the task of "${label}"`)
}

export default async function sandboxMcpStep(run, step, failures) {
  const say = (message) => failures.push(`sandboxMcp: ${message}`)
  let stack
  try {
    stack = await startSandboxGateway(run, {
      name: "sandboxMcp",
      instance: INSTANCE,
      servers: [{ name: SERVER, command: process.execPath, args: [serverScript] }],
    })
  } catch (error) {
    if (error instanceof CannotRun) throw error
    say(`the sandbox gateway did not start: ${explain(error)}`)
    return
  }
  try {
    const conversationId = await stack.begin(step, " before a tool call", { say })
    if (!conversationId) return
    const awake = await stack.sandbox(
      conversationId,
      (sandbox) => sandbox?.state === "awake",
    )
    if (awake?.state !== "awake") {
      say(`after the first turn the sandbox is ${JSON.stringify(awake)}`)
      return
    }
    await traced(stack, conversationId, `first ${step.index ?? 0}`, say)
    await traced(stack, conversationId, `second ${step.index ?? 0}`, say)
    await backgrounded(stack, conversationId, `task ${step.index ?? 0}`, say)
    const after = await stack.sandbox(conversationId, () => true)
    if (after?.generation !== awake.generation)
      say(
        `the tool turns moved the sandbox from ${awake.generation} to ${after?.generation}`,
      )
    const refused = stack.gateway
      .log()
      .split("\n")
      .filter((line) => line.includes("refused an MCP stand-in"))
    if (refused.length) say(`the gateway refused a stand-in: ${refused[0]}`)
    log(
      `sandboxMcp: ${TRACE_CALLS.length} calls a turn through generation ${awake.generation}'s runner, twice`,
    )
  } catch (error) {
    say(`the sandbox tool check failed: ${explain(error)}`)
  } finally {
    await stack.close()
  }
}
