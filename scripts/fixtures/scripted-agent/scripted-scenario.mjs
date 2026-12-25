import { acpUsage } from "./scripted-model.mjs"
import { execFile } from "node:child_process"
import { closeSync, existsSync, openSync, readSync } from "node:fs"
import { mkdir, writeFile } from "node:fs/promises"
import { dirname, isAbsolute, join } from "node:path"
import { fileURLToPath } from "node:url"

import { CLAUDE_CALL_ID } from "./scripted-frames.mjs"

const SERVER = "mcptest"

export const ALLOW_ONCE = "allow-once"
export const DENY_ONCE = "deny-once"

const ANSWERS = [ALLOW_ONCE, DENY_ONCE, "cancelled"]
const BRANCH_KINDS = ["text", "tool", "pause", "fail", "end"]
const MAX_WRITE_CHARS = 65_536
const RUN_TIMEOUT_MS = 30_000
const MAX_RUN_OUTPUT = 65_536

const FIELDS = {
  text: ["do", "chunks"],
  permission: ["do", "tool", "arguments", "title", "on"],
  "version-review": ["do", "on"],
  "opencode-resource-review": ["do", "on"],
  tool: ["do", "tool", "arguments"],
  write: ["do", "path", "text"],
  run: ["do", "script", "save"],
  credential: ["do", "save"],
  edit: ["do", "path", "oldText", "newText"],
  pause: ["do", "ms"],
  plan: ["do", "steps"],
  fail: ["do", "message"],
  "usage-limit": ["do"],
  "auth-required": ["do"],
  "sign-in-expired": ["do"],
  "session-failure": ["do", "category", "title", "actions"],
  "wait-cancel": ["do"],
  end: ["do"],
  question: ["do", "message", "fields"],
  model: ["do"],
}

const PLAN_STATUSES = ["pending", "in_progress", "completed"]
const MAX_PLAN_STEPS = 256

const OPTIONAL = {
  text: ["continues"],
  tool: ["server", "save", "times", "title", "keepErrors"],
  question: ["save"],
  end: ["usage"],
  model: [
    "calls",
    "parallel",
    "tools",
    "stream",
    "retries",
    "save",
    "keepErrors",
    "say",
    "text",
    "model",
  ],
}

const MAX_MODEL_CALLS = 32
const MODEL_TOOLS = ["web_search"]

const USAGE_FIELDS = ["inputTokens", "outputTokens", "thoughtTokens", "cachedReadTokens"]

const MAX_QUESTION_FIELDS = 4
const MAX_QUESTION_OPTIONS = 6

export const FULL_ACCESS = { claude: "bypassPermissions", codex: "agent-full-access" }

const MAX_PAUSE_MS = 60_000
const MAX_TIMES = 32

const OPTIONS = [
  { optionId: ALLOW_ONCE, kind: "allow_once", name: "Allow once" },
  { optionId: DENY_ONCE, kind: "reject_once", name: "Deny once" },
]

const plain = (value) =>
  value !== null &&
  typeof value === "object" &&
  Object.getPrototypeOf(value) === Object.prototype

export function parseScenario(value) {
  if (!plain(value) || !Array.isArray(value.turns) || value.turns.length === 0)
    throw new Error("a scenario has a non-empty turns array")
  const extra = Object.keys(value).filter((key) => key !== "turns")
  if (extra.length > 0) throw new Error(`unknown scenario field ${extra[0]}`)
  const seen = { when: new Set(), whenFile: new Set() }
  let fallback = false
  const turns = value.turns.map((turn, index) => {
    if (!plain(turn) || !Array.isArray(turn.steps))
      throw new Error(`turn ${index + 1} has no steps`)
    if (Object.hasOwn(turn, "when") && Object.hasOwn(turn, "whenFile"))
      throw new Error(`turn ${index + 1} has both when and whenFile`)
    const selector = Object.hasOwn(turn, "whenFile") ? "whenFile" : "when"
    const value = Object.hasOwn(turn, selector) ? turn[selector] : undefined
    if (value !== undefined && (typeof value !== "string" || value === ""))
      throw new Error(`turn ${index + 1} has an empty ${selector}`)
    if (value === undefined) {
      if (fallback) throw new Error("two turns match any prompt")
      fallback = true
    } else if (seen[selector].has(value)) {
      throw new Error(`two turns match ${value}`)
    } else {
      for (const earlier of seen[selector])
        if (value.includes(earlier))
          throw new Error(`a turn matching ${value} already matches ${earlier}`)
      seen[selector].add(value)
    }
    const unknown = Object.keys(turn).filter((key) => key !== selector && key !== "steps")
    if (unknown.length > 0) throw new Error(`unknown turn field ${unknown[0]}`)
    return {
      ...(value === undefined ? {} : { [selector]: value }),
      steps: parseSteps(turn.steps, false),
    }
  })
  return { turns }
}

function parseSteps(steps, branch) {
  if (!Array.isArray(steps) || steps.length === 0) throw new Error("a step list is empty")
  const parsed = steps.map((step) => parseStep(step, branch))
  const terminal = parsed.findIndex((step) =>
    [
      "fail",
      "usage-limit",
      "auth-required",
      "sign-in-expired",
      "session-failure",
      "wait-cancel",
      "end",
    ].includes(step.do),
  )
  if (terminal !== -1 && terminal !== parsed.length - 1)
    throw new Error(`steps follow ${parsed[terminal].do}, which ends the turn`)
  return parsed
}

function usageOf(usage) {
  if (
    !plain(usage) ||
    Object.keys(usage).length === 0 ||
    Object.entries(usage).some(
      ([key, value]) =>
        !USAGE_FIELDS.includes(key) || !Number.isSafeInteger(value) || value < 0,
    )
  )
    throw new Error(`an end's usage holds whole counts of: ${USAGE_FIELDS.join(", ")}`)
  return { ...usage }
}

function parseStep(step, branch) {
  if (!plain(step) || typeof step.do !== "string" || !Object.hasOwn(FIELDS, step.do))
    throw new Error(`a step's do is one of: ${Object.keys(FIELDS).join(", ")}`)
  if (branch && !BRANCH_KINDS.includes(step.do))
    throw new Error(`a permission answer cannot ${step.do}`)
  const allowed = FIELDS[step.do]
  const optional = OPTIONAL[step.do] ?? []
  const unknown = Object.keys(step).filter(
    (key) => !allowed.includes(key) && !optional.includes(key),
  )
  if (unknown.length > 0) throw new Error(`unknown ${step.do} field ${unknown[0]}`)
  for (const key of allowed)
    if (key !== "do" && !Object.hasOwn(step, key))
      throw new Error(`a ${step.do} step needs ${key}`)
  switch (step.do) {
    case "text":
      if (
        !Array.isArray(step.chunks) ||
        step.chunks.length === 0 ||
        step.chunks.some((chunk) => typeof chunk !== "string" || chunk === "")
      )
        throw new Error("text chunks are a non-empty list of non-empty strings")
      if (Object.hasOwn(step, "continues") && step.continues !== true)
        throw new Error("a text step's continues is true or left out")
      return {
        do: "text",
        chunks: [...step.chunks],
        ...(step.continues ? { continues: true } : {}),
      }
    case "tool":
      return {
        do: "tool",
        tool: toolName(step.tool),
        arguments: argumentsOf(step.arguments),
        ...(Object.hasOwn(step, "server") ? { server: toolName(step.server) } : {}),
        ...(Object.hasOwn(step, "save") ? { save: toolName(step.save) } : {}),
        ...(Object.hasOwn(step, "times") ? { times: timesOf(step.times) } : {}),
        ...(Object.hasOwn(step, "title") ? { title: titleOf(step.title) } : {}),
        ...(Object.hasOwn(step, "keepErrors") ? { keepErrors: keepErrorsOf(step) } : {}),
      }
    case "write":
      if (
        typeof step.path !== "string" ||
        !/^[A-Za-z0-9_.-]+(?:\/[A-Za-z0-9_.-]+)*$/.test(step.path) ||
        step.path.split("/").some((part) => part === "." || part === "..")
      )
        throw new Error("a write's path is relative, inside the session's folder")
      if (typeof step.text !== "string" || step.text.length > MAX_WRITE_CHARS)
        throw new Error(`a write's text is a string of at most ${MAX_WRITE_CHARS}`)
      return { do: "write", path: step.path, text: step.text }
    case "run":
      if (
        typeof step.script !== "string" ||
        step.script === "" ||
        step.script.length > MAX_WRITE_CHARS ||
        step.script.includes("${")
      )
        throw new Error(
          "a run's script is fixed text the scenario wrote, with no reference",
        )
      return { do: "run", script: step.script, save: toolName(step.save) }
    case "edit":
      if (
        typeof step.path !== "string" ||
        !/^[A-Za-z0-9_.-]+(?:\/[A-Za-z0-9_.-]+)*$/.test(step.path) ||
        step.path.split("/").some((part) => part === "." || part === "..")
      )
        throw new Error("an edit's path is relative, inside the session's folder")
      if (
        (step.oldText !== null && typeof step.oldText !== "string") ||
        typeof step.newText !== "string" ||
        (step.oldText?.length ?? 0) + step.newText.length > MAX_WRITE_CHARS
      )
        throw new Error(
          `an edit's oldText is a string or null and its newText a string, at most ${MAX_WRITE_CHARS} together`,
        )
      return { do: "edit", path: step.path, oldText: step.oldText, newText: step.newText }
    case "credential":
      if (typeof step.save !== "string" || step.save === "")
        throw new Error("a credential step saves what the helper printed")
      return { do: "credential", save: step.save }
    case "pause":
      if (!Number.isInteger(step.ms) || step.ms < 0 || step.ms > MAX_PAUSE_MS)
        throw new Error(`a pause is a whole number of ms from 0 to ${MAX_PAUSE_MS}`)
      return { do: "pause", ms: step.ms }
    case "plan":
      if (
        !Array.isArray(step.steps) ||
        step.steps.length === 0 ||
        step.steps.length > MAX_PLAN_STEPS ||
        step.steps.some((status) => !PLAN_STATUSES.includes(status))
      )
        throw new Error(
          `a plan's steps are 1 to ${MAX_PLAN_STEPS} of: ${PLAN_STATUSES.join(", ")}`,
        )
      return { do: "plan", steps: [...step.steps] }
    case "fail":
      if (typeof step.message !== "string" || step.message === "")
        throw new Error("a failure needs a message")
      return { do: "fail", message: step.message }
    case "session-failure":
      if (
        typeof step.category !== "string" ||
        step.category === "" ||
        typeof step.title !== "string" ||
        step.title === "" ||
        !Array.isArray(step.actions) ||
        step.actions.some((action) => typeof action !== "string" || action === "")
      )
        throw new Error("a session failure needs a category, a title and its actions")
      return {
        do: "session-failure",
        category: step.category,
        title: step.title,
        actions: [...step.actions],
      }
    case "permission":
      return {
        do: "permission",
        tool: toolName(step.tool),
        arguments: argumentsOf(step.arguments),
        title: titleOf(step.title),
        on: answers(step.on),
      }
    case "version-review":
    case "opencode-resource-review":
      return { do: step.do, on: answers(step.on) }
    case "question":
      return questionStep(step)
    case "model":
      return modelStep(step)
    case "end":
      return Object.hasOwn(step, "usage")
        ? { do: "end", usage: usageOf(step.usage) }
        : { do: "end" }
    default:
      return { do: step.do }
  }
}

function questionStep(step) {
  if (typeof step.message !== "string" || step.message === "")
    throw new Error("a question needs a message")
  if (
    !Array.isArray(step.fields) ||
    step.fields.length === 0 ||
    step.fields.length > MAX_QUESTION_FIELDS
  )
    throw new Error(`a question asks 1 to ${MAX_QUESTION_FIELDS} fields`)
  const keys = new Set()
  const fields = step.fields.map((field) => {
    if (!plain(field) || typeof field.key !== "string" || field.key === "")
      throw new Error("a question field has a key")
    if (keys.has(field.key)) throw new Error(`two question fields are ${field.key}`)
    keys.add(field.key)
    if (typeof field.prompt !== "string" || field.prompt === "")
      throw new Error("a question field has a prompt")
    if (
      !Array.isArray(field.options) ||
      field.options.length === 0 ||
      field.options.length > MAX_QUESTION_OPTIONS ||
      field.options.some(
        (option) =>
          !plain(option) ||
          typeof option.value !== "string" ||
          option.value === "" ||
          typeof option.label !== "string" ||
          option.label === "",
      )
    )
      throw new Error(
        `a question field offers 1 to ${MAX_QUESTION_OPTIONS} options with a value and label`,
      )
    return {
      key: field.key,
      prompt: field.prompt,
      options: field.options.map(({ value, label }) => ({ value, label })),
    }
  })
  return {
    do: "question",
    message: step.message,
    fields,
    ...(Object.hasOwn(step, "save") ? { save: saveName(step.save) } : {}),
  }
}

function saveName(name) {
  if (typeof name !== "string" || !/^[A-Za-z0-9_-]+$/.test(name))
    throw new Error("a saved name is letters, digits, - and _")
  return name
}

export function questionParams(step, sessionId) {
  return {
    sessionId,
    mode: "form",
    message: step.message,
    requestedSchema: {
      type: "object",
      properties: Object.fromEntries(
        step.fields.map((field) => [
          field.key,
          {
            type: "string",
            description: field.prompt,
            oneOf: field.options.map((option) => ({
              const: option.value,
              title: option.label,
            })),
          },
        ]),
      ),
    },
  }
}

function modelStep(step) {
  const calls = step.calls ?? 1
  if (!Number.isInteger(calls) || calls < 1 || calls > MAX_MODEL_CALLS)
    throw new Error(`a model step's calls is a whole number from 1 to ${MAX_MODEL_CALLS}`)
  const retries = step.retries ?? 0
  if (!Number.isInteger(retries) || retries < 0 || retries > 3)
    throw new Error("a model step's retries is a whole number from 0 to 3")
  const tools = step.tools ?? []
  if (!Array.isArray(tools) || tools.some((tool) => !MODEL_TOOLS.includes(tool)))
    throw new Error(`a model step's tools are some of: ${MODEL_TOOLS.join(", ")}`)
  for (const flag of ["parallel", "stream", "say"])
    if (Object.hasOwn(step, flag) && typeof step[flag] !== "boolean")
      throw new Error(`a model step's ${flag} is true or false`)
  if (
    Object.hasOwn(step, "keepErrors") &&
    (step.keepErrors !== true || !Object.hasOwn(step, "save"))
  )
    throw new Error("keepErrors is true, on a model step that saves its result")
  for (const field of ["text", "model"])
    if (
      Object.hasOwn(step, field) &&
      (typeof step[field] !== "string" || step[field] === "")
    )
      throw new Error(`a model step's ${field} is a non-empty string`)
  return {
    do: "model",
    calls,
    retries,
    tools: [...tools],
    parallel: step.parallel === true,
    stream: step.stream === true,
    say: step.say === true,
    keepErrors: step.keepErrors === true,
    text: step.text ?? "${prompt.text}",
    ...(Object.hasOwn(step, "model") ? { model: step.model } : {}),
    ...(Object.hasOwn(step, "save") ? { save: toolName(step.save) } : {}),
  }
}

async function modelCalls(step, ctx) {
  if (!ctx.model) return { fail: "this agent has no model endpoint in its launch" }
  if (ctx.cancelled()) return { stopReason: "cancelled" }
  const filledText = filled(step.text, ctx.saved)
  const request = {
    text: typeof filledText === "string" ? filledText : JSON.stringify(filledText),
    model: step.model ?? ctx.saved.get("configuration")?.model,
    tools: step.tools,
    stream: step.stream,
    retries: step.retries,
  }
  const abort = new AbortController()
  ctx.untilCancelled?.().then(() => abort.abort())
  const one = () => ctx.model(request, abort.signal)
  let results
  try {
    if (step.parallel)
      results = await Promise.all(
        Array.from({ length: step.calls }, () =>
          one().catch((error) => {
            abort.abort()
            throw error
          }),
        ),
      )
    else {
      results = []
      for (let at = 0; at < step.calls; at += 1) {
        if (ctx.cancelled()) return { stopReason: "cancelled" }
        results.push(await one())
      }
    }
  } catch (error) {
    if (ctx.cancelled()) return { stopReason: "cancelled" }
    return { fail: `the model call failed: ${error.message}` }
  }
  if (ctx.cancelled()) return { stopReason: "cancelled" }
  ctx.modelResults ??= []
  ctx.modelResults.push(...results)
  if (step.save) ctx.saved.set(step.save, step.calls === 1 ? results[0] : results)
  const refused = results.find((result) => !result.complete)
  if (refused && !step.keepErrors)
    return {
      fail: refused.cut
        ? `the model's ${refused.status} answer was cut off`
        : `the model answered ${refused.status}`,
    }
  if (step.say) {
    const messageId = ctx.messageId()
    ctx.lastMessageId = messageId
    for (const result of results)
      if (result.text)
        ctx.update({
          sessionUpdate: "agent_message_chunk",
          content: { type: "text", text: result.text },
          messageId,
        })
  }
  return null
}

function keepErrorsOf(step) {
  if (step.keepErrors !== true || !Object.hasOwn(step, "save"))
    throw new Error("keepErrors is true, on a tool step that saves its result")
  return true
}

function timesOf(times) {
  if (!Number.isInteger(times) || times < 2 || times > MAX_TIMES)
    throw new Error(`a tool step's times is a whole number from 2 to ${MAX_TIMES}`)
  return times
}

function toolName(name) {
  if (typeof name !== "string" || !/^[A-Za-z0-9_-]+$/.test(name))
    throw new Error(
      `a tool name is letters, digits, "_" and "-": ${JSON.stringify(name)}`,
    )
  return name
}

function argumentsOf(value) {
  const reference =
    typeof value === "string" && /^\$\{[A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]+)*\}$/.test(value)
  if (!plain(value) && !reference) throw new Error("a tool's arguments are an object")
  return value
}

function titleOf(title) {
  if (typeof title !== "string" || title.trim() === "")
    throw new Error("a title is a non-empty string")
  return title
}

function answers(on) {
  if (!plain(on)) throw new Error("a permission's on is an object")
  const unknown = Object.keys(on).filter((key) => !ANSWERS.includes(key))
  if (unknown.length > 0) throw new Error(`unknown permission answer ${unknown[0]}`)
  const parsed = {}
  for (const name of ANSWERS) {
    if (!Object.hasOwn(on, name)) continue
    parsed[name] = parseSteps(on[name], true)
  }
  if (Object.keys(parsed).length === 0) throw new Error("a permission names no answer")
  return parsed
}

export function promptText(prompt) {
  if (!Array.isArray(prompt)) return ""
  return prompt
    .filter(
      (block) => plain(block) && block.type === "text" && typeof block.text === "string",
    )
    .map((block) => block.text)
    .join("")
}

export function promptArguments(text) {
  const start = text.indexOf(" args:")
  const end = text.indexOf(" :args", start)
  if (start < 0 || end < 0) return {}
  const value = JSON.parse(text.slice(start + " args:".length, end))
  if (!plain(value)) throw new Error("a prompt's arguments are not an object")
  return value
}

const AGENT_ORIGIN = "Agent-authored input (source identity, not owner authority): "

export function promptSource(text) {
  const start = text.indexOf(AGENT_ORIGIN)
  if (start < 0) return {}
  const from = start + AGENT_ORIGIN.length
  const end = text.indexOf("}", from)
  if (end < 0) return {}
  const value = JSON.parse(text.slice(from, end + 1))
  if (!plain(value)) throw new Error("an agent source is not an object")
  return value
}

export function promptImages(prompt) {
  const images = Array.isArray(prompt)
    ? prompt.filter((block) => plain(block) && block.type === "image")
    : []
  if (images.length === 0) return "none"
  return images
    .map(
      (block) =>
        `${block.mimeType} ${typeof block.data === "string" ? Buffer.from(block.data, "base64").length : 0} bytes`,
    )
    .join(", ")
}

const FILE_HEAD_BYTES = 256

export function promptFiles(prompt) {
  const links = Array.isArray(prompt)
    ? prompt.filter((block) => plain(block) && block.type === "resource_link")
    : []
  if (links.length === 0) return "none"
  return links
    .map((block) => `${block.name} = ${JSON.stringify(fileHead(block.uri))}`)
    .join(", ")
}

function fileHead(uri) {
  let fd
  try {
    fd = openSync(fileURLToPath(String(uri)), "r")
    const buffer = Buffer.alloc(FILE_HEAD_BYTES)
    const read = readSync(fd, buffer, 0, FILE_HEAD_BYTES, 0)
    return buffer.subarray(0, read).toString("utf8")
  } catch {
    return "missing"
  } finally {
    if (fd !== undefined) closeSync(fd)
  }
}

export function scenarioScript(scenario) {
  const turn = (kind) =>
    scenario.turns.find((each) => each.steps.some((step) => step.do === kind))
  const permission = turn("permission")
  const failure = turn("fail")
  const cancel = turn("wait-cancel")
  if (!permission?.when || !failure?.when || !cancel?.when)
    throw new Error("the scenario has no permission, failure and cancel turns")
  const ask = permission.steps.find((step) => step.do === "permission")
  const asked = permission.steps.find((step) => step.do === "text")
  const allowed = ask.on[ALLOW_ONCE]?.find((step) => step.do === "text")
  const beforeFailure = failure.steps.find((step) => step.do === "text")
  const beforeCancel = cancel.steps.find((step) => step.do === "text")
  if (!ask || !asked || !allowed || !beforeFailure || !beforeCancel)
    throw new Error("the scenario's turns do not say what the window should show")
  return {
    permission: permission.when,
    asking: asked.chunks.join(""),
    title: ask.title,
    allowed: allowed.chunks.join(""),
    fail: failure.when,
    beforeFailure: beforeFailure.chunks.join(""),
    cancel: cancel.when,
    beforeCancel: beforeCancel.chunks.join(""),
  }
}

export function turnFor(scenario, text, blocks = []) {
  return (
    scenario.turns.find(({ when, whenFile }) =>
      when !== undefined
        ? text.includes(when)
        : whenFile !== undefined &&
          Array.isArray(blocks) &&
          blocks.some(
            (block) =>
              plain(block) &&
              block.type === "resource_link" &&
              typeof block.name === "string" &&
              block.name.includes(whenFile),
          ),
    ) ??
    scenario.turns.find(
      ({ when, whenFile }) => when === undefined && whenFile === undefined,
    ) ??
    null
  )
}

export function branchFor(result, cancelled, on) {
  if (cancelled) return { kind: "stop", stopReason: "cancelled" }
  const outcome = plain(result) ? result.outcome : undefined
  if (!plain(outcome))
    return { kind: "fail", message: "the permission answer was not an outcome" }
  if (outcome.outcome === "cancelled") {
    if (Object.hasOwn(on, "cancelled")) return { kind: "branch", steps: on.cancelled }
    return { kind: "stop", stopReason: "cancelled" }
  }
  if (outcome.outcome === "selected" && typeof outcome.optionId === "string") {
    if (!Object.hasOwn(on, outcome.optionId))
      return { kind: "fail", message: `no branch for ${outcome.optionId}` }
    return { kind: "branch", steps: on[outcome.optionId] }
  }
  return {
    kind: "fail",
    message: "the permission answer was not a selection or a cancellation",
  }
}

export function permissionCall(
  agent,
  { id, tool, title, arguments: args, server = SERVER },
) {
  const rawInput = agent === "codex" ? { server, tool, arguments: args } : args
  const meta =
    agent === "claude"
      ? { claudeCode: { toolName: tool === "Write" ? tool : `mcp__${server}__${tool}` } }
      : agent === "kiro"
        ? { kiro: { toolName: tool, mcpServerName: server } }
        : { is_mcp_tool_call: true }
  const toolCall =
    agent === "antigravity"
      ? {
          toolCallId: id,
          name: `mcp_${server}_${tool}`,
          args,
          title,
          kind: "other",
          status: "pending",
          rawInput,
        }
      : {
          toolCallId: id,
          title,
          kind: "other",
          status: "pending",
          rawInput,
          _meta: meta,
        }
  return {
    update: { sessionUpdate: "tool_call", ...toolCall },
    request: (sessionId) => ({ sessionId, toolCall, options: OPTIONS }),
  }
}

export const OPENCODE_RESOURCE = { server: SERVER, uri: "stress://provider-alpha" }
export const OPENCODE_RESOURCE_TEXT = "OpenCode stress fixture resource."
const OPENCODE_REJECTED = "The user rejected permission to use this specific tool call."
const OPENCODE_OPTIONS = [
  { optionId: "once", kind: "allow_once", name: "Allow once" },
  { optionId: "always", kind: "allow_always", name: "Always allow" },
  { optionId: "reject", kind: "reject_once", name: "Reject" },
]

async function resourceReview(step, ctx) {
  if (ctx.agent !== "opencode") return { fail: "the resource review requires OpenCode" }
  if (ctx.mode?.() !== "plan") return { fail: "the resource review requires plan mode" }
  const id = ctx.toolId()
  const announced = {
    toolCallId: id,
    title: "read_mcp_resource",
    kind: "other",
    status: "pending",
    locations: [],
  }
  ctx.update({ sessionUpdate: "tool_call", ...announced, rawInput: {} })
  let result
  try {
    result = await ctx.requestPermission({
      sessionId: ctx.sessionId,
      toolCall: {
        toolCallId: id,
        title: "read",
        kind: "read",
        status: "pending",
        locations: [],
        rawInput: { ...OPENCODE_RESOURCE },
      },
      options: OPENCODE_OPTIONS,
    })
  } catch (error) {
    if (ctx.cancelled()) return { stopReason: "cancelled" }
    return { fail: error.message }
  }
  if (ctx.cancelled()) return { stopReason: "cancelled" }
  const outcome = plain(result) ? result.outcome : undefined
  const allowed =
    outcome?.outcome === "selected" && ["once", "always"].includes(outcome.optionId)
  const running = {
    ...announced,
    status: "in_progress",
    rawInput: { ...OPENCODE_RESOURCE },
  }
  ctx.update({ sessionUpdate: "tool_call_update", ...running })
  const text = allowed
    ? `Resource: ${OPENCODE_RESOURCE.uri}\nMIME: text/plain\n${OPENCODE_RESOURCE_TEXT}`
    : OPENCODE_REJECTED
  ctx.update({
    sessionUpdate: "tool_call_update",
    ...(allowed
      ? { toolCallId: id, title: `MCP resource: ${OPENCODE_RESOURCE.uri}` }
      : running),
    status: allowed ? "completed" : "failed",
    content: [{ type: "content", content: { type: "text", text } }],
  })
  for (const branch of step.on[allowed ? ALLOW_ONCE : DENY_ONCE] ?? []) {
    if (ctx.cancelled()) return { stopReason: "cancelled" }
    const ended = await runStep(branch, ctx)
    if (ended) return ended
  }
  return null
}

export function versionReviewCall(agent, id, cwd = "/workspace") {
  if (agent !== "codex") throw new Error("the native version review requires Codex")
  const toolCall = {
    toolCallId: id,
    title: "Node version",
    kind: "execute",
    status: "pending",
    name: "exec_command",
  }
  return {
    update: {
      sessionUpdate: "tool_call",
      ...toolCall,
      rawInput: { command: "/bin/zsh -lc 'node --version'", cwd },
    },
    request: (sessionId) => ({
      sessionId,
      toolCall: {
        ...toolCall,
        rawInput: {
          command: "node --version",
          cwd,
          additionalPermissions: { network: { enabled: true } },
        },
      },
      options: OPTIONS,
    }),
  }
}

export function mcpArguments(agent, { id, tool, arguments: args }) {
  return {
    name: tool,
    arguments: args,
    ...(agent === "claude" ? { _meta: { [CLAUDE_CALL_ID]: id } } : {}),
  }
}

export function resultText(result) {
  const block = Array.isArray(result?.content)
    ? result.content.find(
        (each) => each?.type === "text" && typeof each.text === "string",
      )
    : undefined
  const text = block?.text ?? "done"
  return text.length > 500 ? text.slice(0, 500) : text
}

export function completedUpdate(id, result) {
  return {
    sessionUpdate: "tool_call_update",
    toolCallId: id,
    status: result?.isError === true ? "failed" : "completed",
    content: [{ type: "content", content: { type: "text", text: resultText(result) } }],
  }
}

export async function runSteps(steps, ctx) {
  ctx.saved ??= new Map()
  for (const step of steps) {
    if (ctx.cancelled()) return { stopReason: "cancelled" }
    const outcome = await runStep(step, ctx)
    if (outcome) return withModelUsage(outcome, ctx)
  }
  return withModelUsage({ stopReason: "end_turn" }, ctx)
}

function withModelUsage(outcome, ctx) {
  if (outcome.stopReason !== "end_turn" || outcome.usage || !ctx.modelResults?.length)
    return outcome
  return { ...outcome, usage: acpUsage(ctx.modelResults) }
}

export class ScriptedAuthenticationRequired extends Error {
  code = -32000
  constructor() {
    super("Authentication required")
  }
}

export class ScriptedUsageLimitError extends Error {
  constructor(agent) {
    switch (agent) {
      case "claude":
        super("You've hit your weekly limit")
        break
      case "codex":
        super("Usage limit exceeded")
        this.data = { codexErrorInfo: "usageLimitExceeded" }
        break
      case "antigravity":
        super("5-hour usage limit reached")
        break
      default:
        throw new Error(`no scripted usage-limit frame for ${agent}`)
    }
  }
}

export class ScriptedSignInExpired extends Error {
  code = -32603
  constructor(agent) {
    switch (agent) {
      case "claude":
        super("Failed to authenticate: OAuth session expired and could not be refreshed")
        this.data = { errorKind: "authentication_failed" }
        break
      case "codex":
        super("unauthorized")
        this.data = { message: "unauthorized", codexErrorInfo: "unauthorized" }
        break
      default:
        throw new Error(`no scripted expired-login frame for ${agent}`)
    }
  }
}

async function runStep(step, ctx) {
  switch (step.do) {
    case "text": {
      const messageId =
        step.continues && ctx.lastMessageId ? ctx.lastMessageId : ctx.messageId()
      ctx.lastMessageId = messageId
      for (const chunk of step.chunks) {
        const value = filled(chunk, ctx.saved)
        const text = typeof value === "string" ? value : JSON.stringify(value)
        if (ctx.cancelled()) return { stopReason: "cancelled" }
        ctx.update({
          sessionUpdate: "agent_message_chunk",
          content: { type: "text", text },
          messageId,
        })
      }
      return null
    }
    case "opencode-resource-review":
      return resourceReview(step, ctx)
    case "permission":
    case "tool":
      if (ctx.agent === "opencode")
        return { fail: "OpenCode's fixed policy denies MCP tools" }
      if (step.do === "permission") return ask(step, ctx)
      return step.times
        ? callMany(step, ctx)
        : callTool(step, ctx, ctx.openCall(step.tool))
    case "version-review":
      return ask(step, ctx)
    case "write": {
      const cwd = ctx.saved.get("session")?.cwd
      if (typeof cwd !== "string" || !isAbsolute(cwd))
        return { fail: "a write needs the folder the session was opened in" }
      const target = join(cwd, step.path)
      const text = filled(step.text, ctx.saved)
      await mkdir(dirname(target), { recursive: true })
      await writeFile(target, typeof text === "string" ? text : JSON.stringify(text))
      return null
    }
    case "credential": {
      if (ctx.cancelled()) return { stopReason: "cancelled" }
      if (!ctx.credential)
        return { fail: "this agent has no model endpoint in its launch" }
      try {
        ctx.saved.set(step.save, await ctx.credential())
      } catch (error) {
        return { fail: `the credential helper failed: ${error.message}` }
      }
      return null
    }
    case "run": {
      if (ctx.cancelled()) return { stopReason: "cancelled" }
      const opened = ctx.saved.get("session")?.cwd
      if (typeof opened !== "string" || !isAbsolute(opened))
        return { fail: "a run needs the folder the session was opened in" }
      const cwd = existsSync(opened) ? opened : process.cwd()
      const ran = await new Promise((resolve) =>
        execFile(
          "/bin/sh",
          ["-c", step.script],
          { cwd, timeout: RUN_TIMEOUT_MS, maxBuffer: MAX_RUN_OUTPUT, encoding: "utf8" },
          (error, stdout, stderr) =>
            resolve({
              code: error ? (typeof error.code === "number" ? error.code : -1) : 0,
              stdout,
              stderr: typeof error?.code === "number" || !error ? stderr : error.message,
            }),
        ),
      )
      ctx.saved.set(step.save, ran)
      return null
    }
    case "edit": {
      if (ctx.cancelled()) return { stopReason: "cancelled" }
      const cwd = ctx.saved.get("session")?.cwd
      if (typeof cwd !== "string" || !isAbsolute(cwd))
        return { fail: "an edit needs the folder the session was opened in" }
      const target = join(cwd, step.path)
      await mkdir(dirname(target), { recursive: true })
      await writeFile(target, step.newText)
      ctx.update({
        sessionUpdate: "tool_call",
        toolCallId: ctx.toolId(),
        title: `Edit ${step.path}`,
        kind: "edit",
        status: "completed",
        locations: [{ path: target }],
        content: [
          { type: "diff", path: target, oldText: step.oldText, newText: step.newText },
        ],
      })
      return null
    }
    case "pause": {
      if (ctx.accepted) {
        try {
          await ctx.accepted()
        } catch (error) {
          if (ctx.cancelled()) return { stopReason: "cancelled" }
          return { fail: error.message }
        }
      }
      if (ctx.cancelled()) return { stopReason: "cancelled" }
      await (ctx.untilCancelledOr
        ? ctx.untilCancelledOr(step.ms)
        : new Promise((resolve) => setTimeout(resolve, step.ms)))
      return ctx.cancelled() ? { stopReason: "cancelled" } : null
    }
    case "plan":
      if (ctx.cancelled()) return { stopReason: "cancelled" }
      ctx.update({
        sessionUpdate: "plan",
        entries: step.steps.map((status, index) => ({
          content: `Step ${index + 1}`,
          priority: "medium",
          status,
        })),
      })
      return null
    case "fail":
      return { fail: step.message }
    case "usage-limit":
      throw new ScriptedUsageLimitError(ctx.agent)
    case "auth-required":
      throw new ScriptedAuthenticationRequired()
    case "sign-in-expired":
      throw new ScriptedSignInExpired(ctx.agent)
    case "session-failure":
      if (ctx.agent !== "codex")
        return { fail: "only Codex reports a typed session failure" }
      return {
        stopReason: "end_turn",
        meta: {
          jetbrains: {
            air: {
              version: 1,
              sessionFailure: {
                id: "turn:error",
                revision: 1,
                category: step.category,
                severity: "error",
                title: step.title,
                actions: [...step.actions],
              },
            },
          },
        },
      }
    case "wait-cancel":
      await ctx.untilCancelled()
      return { stopReason: "cancelled" }
    case "model":
      return modelCalls(step, ctx)
    case "end":
      return step.usage
        ? { stopReason: "end_turn", usage: { ...step.usage } }
        : { stopReason: "end_turn" }
    case "question": {
      if (ctx.cancelled()) return { stopReason: "cancelled" }
      if (!ctx.requestQuestion) return { fail: "this agent cannot ask a question" }
      let result
      try {
        result = await ctx.requestQuestion(questionParams(step, ctx.sessionId))
      } catch (error) {
        if (ctx.cancelled()) return { stopReason: "cancelled" }
        return { fail: error.message }
      }
      if (ctx.cancelled()) return { stopReason: "cancelled" }
      if (step.save) ctx.saved.set(step.save, result)
      return null
    }
    default:
      return { fail: `unknown step ${step.do}` }
  }
}

export function filled(value, saved) {
  if (typeof value === "string") {
    const whole = /^\$\{([A-Za-z0-9_-]+)((?:\.[A-Za-z0-9_-]+)*)\}$/.exec(value)
    if (whole) {
      const found = lookup(saved, whole[1], whole[2])
      return found === undefined ? value : found
    }
    return value.replace(
      /\$\{([A-Za-z0-9_-]+)((?:\.[A-Za-z0-9_-]+)*)\}/g,
      (all, name, path) => {
        const found = lookup(saved, name, path)
        return found === undefined
          ? all
          : typeof found === "string"
            ? found
            : JSON.stringify(found)
      },
    )
  }
  if (Array.isArray(value)) return value.map((each) => filled(each, saved))
  if (plain(value))
    return Object.fromEntries(
      Object.entries(value).map(([key, each]) => [key, filled(each, saved)]),
    )
  return value
}

function lookup(saved, name, path) {
  if (!saved?.has(name)) return undefined
  let value = saved.get(name)
  for (const key of path.split(".").filter(Boolean)) {
    if (value === null || typeof value !== "object" || !Object.hasOwn(value, key))
      return undefined
    value = value[key]
  }
  return value
}

async function callTool(step, ctx, existing) {
  const id = existing ?? ctx.toolId()
  const args = filled(step.arguments, ctx.saved)
  if (!existing) {
    const announced = permissionCall(ctx.agent, {
      id,
      tool: step.tool,
      title: step.title ?? step.tool,
      arguments: args,
      server: step.server,
    })
    ctx.update(announced.update)
  }
  let result
  try {
    result = await ctx.callTool(
      mcpArguments(ctx.agent, { id, tool: step.tool, arguments: args }),
      step.server ?? SERVER,
    )
  } catch (error) {
    if (ctx.cancelled()) return { stopReason: "cancelled" }
    return { fail: error.message }
  }
  if (ctx.cancelled()) return { stopReason: "cancelled" }
  ctx.update(completedUpdate(id, result))
  ctx.clearCall(step.tool)
  if (step.save) {
    if (result?.isError === true && !step.keepErrors)
      return { fail: `${step.tool} failed: ${resultText(result)}` }
    ctx.saved.set(step.save, result?.structuredContent ?? textObject(result))
  }
  return null
}

function textObject(result) {
  const block = Array.isArray(result?.content)
    ? result.content.find(
        (each) => each?.type === "text" && typeof each.text === "string",
      )
    : undefined
  try {
    const value = JSON.parse(block?.text ?? "")
    return value && typeof value === "object" && !Array.isArray(value) ? value : null
  } catch {
    return null
  }
}

async function callMany(step, ctx) {
  const args = filled(step.arguments, ctx.saved)
  const calls = Array.from({ length: step.times }, () => {
    const id = ctx.toolId()
    ctx.update(
      permissionCall(ctx.agent, {
        id,
        tool: step.tool,
        title: step.title ?? step.tool,
        arguments: args,
        server: step.server,
      }).update,
    )
    return id
  })
  const results = await Promise.all(
    calls.map((id) =>
      Promise.resolve()
        .then(() =>
          ctx.callTool(
            mcpArguments(ctx.agent, { id, tool: step.tool, arguments: args }),
            step.server ?? SERVER,
          ),
        )
        .catch((error) => ({
          isError: true,
          content: [{ type: "text", text: error.message }],
          structuredContent: { error: "call_refused", message: error.message },
        })),
    ),
  )
  if (ctx.cancelled()) return { stopReason: "cancelled" }
  calls.forEach((id, index) => ctx.update(completedUpdate(id, results[index])))
  if (step.save)
    ctx.saved.set(
      step.save,
      results.map((result) => result?.structuredContent ?? null),
    )
  return null
}

async function ask(step, ctx) {
  const id = ctx.toolId()
  const native = step.do === "version-review"
  const tool = native ? "native-node-version" : step.tool
  const call = native
    ? versionReviewCall(ctx.agent, id, ctx.saved.get("session")?.cwd || undefined)
    : permissionCall(ctx.agent, {
        id,
        tool: step.tool,
        title: step.title,
        arguments: step.arguments,
      })
  ctx.update(call.update)
  ctx.rememberCall(tool, id)
  const unattended = ctx.mode?.() === FULL_ACCESS[ctx.agent]
  const abandon = () => {
    if (ctx.cancelled() || ctx.openCall(tool) !== id) return
    ctx.update({
      sessionUpdate: "tool_call_update",
      toolCallId: id,
      status: "failed",
    })
    ctx.clearCall(tool)
  }
  let result
  if (unattended) result = { outcome: { outcome: "selected", optionId: ALLOW_ONCE } }
  else
    try {
      result = await ctx.requestPermission(call.request(ctx.sessionId))
    } catch (error) {
      if (ctx.cancelled()) return { stopReason: "cancelled" }
      abandon()
      return { fail: error.message }
    }
  const decision = branchFor(result, ctx.cancelled(), step.on)
  if (decision.kind === "stop") return { stopReason: decision.stopReason }
  if (decision.kind === "fail") {
    abandon()
    return { fail: decision.message }
  }
  if (
    native &&
    result.outcome?.outcome === "selected" &&
    result.outcome.optionId === ALLOW_ONCE
  ) {
    if (ctx.cancelled()) return { stopReason: "cancelled" }
    try {
      const version = await ctx.runVersion()
      if (ctx.cancelled()) return { stopReason: "cancelled" }
      ctx.update(completedUpdate(id, version))
      ctx.clearCall(tool)
    } catch (error) {
      abandon()
      return { fail: error.message }
    }
  }
  let outcome = null
  for (const branch of decision.steps) {
    if (ctx.cancelled()) {
      outcome = { stopReason: "cancelled" }
      break
    }
    outcome = await runStep(branch, ctx)
    if (outcome) break
  }
  abandon()
  return outcome
}
