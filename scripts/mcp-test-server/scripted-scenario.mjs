/**
 * A scripted turn as ordered steps, and the state table those steps run.
 * `scripted-agent.mjs` is the process; this module is the rule, so a test
 * can run a turn without a gateway. The recorded claude and codex frames
 * are not a scenario file: with no `--scenario`, the agent's first completed
 * prompt replays them, and a later prompt is text and no tool call.
 *
 * One prompt is one turn. A scenario's `turns` each name the prompt they
 * answer (`when`, a substring of the prompt's text) or answer any prompt
 * that named no turn. The first named match wins. One unnamed turn is the
 * fallback; a second is rejected, as two turns with the same `when` are.
 *
 * | state | event | next |
 * | --- | --- | --- |
 * | running | text | one `agent_message_chunk` per chunk, one message id, still running |
 * | running | tool | the MCP call, then its completion, still running |
 * | running | permission | the call is announced, the request is sent, waiting |
 * | running | opencode-resource-review | OpenCode 1.18.31's read of one MCP resource: the call is announced with no input, the request names the server and URI, waiting |
 * | waiting, OpenCode resource review | Allow once | the read completes with the resource text, then the `allow-once` branch |
 * | waiting, OpenCode resource review | Reject, or the review is withdrawn | the read fails as OpenCode reports a rejection, then the `deny-once` branch |
 * | running | permission, session in its full-access mode | the call is announced, no request: the allow-once branch runs |
 * | waiting | selected, and the branch does not end or fail the turn | that answer's steps, then the steps after the request |
 * | waiting | selected, and the branch ends or fails the turn | stop there; the steps after the request do not run |
 * | waiting | selected, and the turn is already cancelled | stop `cancelled`; the answer's steps do not run |
 * | waiting | outcome cancelled, a `cancelled` branch, turn not cancelled | that branch |
 * | waiting | outcome cancelled, no branch, or the turn is cancelled | stop `cancelled` |
 * | waiting | an answer that is not a selection or a cancellation | the turn fails |
 * | running | question | ACP's form elicitation is sent, one field per thing asked, waiting |
 * | waiting, question | accepted, declined or cancelled | the result is kept under `save` when given, then the steps after |
 * | waiting, permission or question | `session/cancel` | stop `cancelled`; a later reply is ignored |
 * | running | model | `calls` upstream requests through the launch's provider endpoint (at once when `parallel`); with `say` each answer's text is a message chunk; with `save` the results are kept; a request still not 2xx after its retries, or one whose answer was cut off, fails the turn unless `keepErrors` |
 * | running | fail | the turn fails; chunks and calls already sent stay sent |
 * | running | usage-limit | the selected harness's terminal usage-limit RPC error; no successful completion |
 * | running | auth-required | ACP's `-32000` Authentication required, as a signed-out harness answers; no successful completion |
 * | running | sign-in-expired | the selected harness's own expired-login frame: Claude's `-32603` with `errorKind: "authentication_failed"`, Codex's `-32603` with `codexErrorInfo: "unauthorized"`; no successful completion |
 * | running | edit | `newText` is written to `path` in the session's folder, then one completed `edit` tool call carrying that file's diff from `oldText` (null for a new file) |
 * | running | pause | waits `ms`, or until `session/cancel`, then the next step |
 * | running | wait-cancel | waiting for `session/cancel` |
 * | waiting for cancel | `session/cancel` | stop `cancelled` |
 * | running | end, or the steps run out | stop `end_turn` |
 * | running | end with `usage` | stop `end_turn`, the prompt result carrying those token counts |
 * | running | `session/cancel` between steps | stop `cancelled`; nothing further is sent |
 *
 * A session in its harness's full-access mode (Claude's `bypassPermissions`,
 * Codex's `agent-full-access`, set by `session/set_config_option` `mode`)
 * asks for nothing, as the real harness does: a permission step runs its
 * allow-once branch unasked. That is how a check sees an access change reach
 * the agent.
 *
 * A tool step calls `mcptest` unless it names another of the session's MCP
 * servers (`server`, such as the gateway's own `nessa-agents`). With `save`,
 * its result's `structuredContent` (or, without one, a JSON object its
 * first text block holds) is kept under that name for the rest of the turn, and a result that is an error fails the turn, unless the step says
 * `keepErrors: true`: then the error's `structuredContent` is kept as any
 * other result, so a check can say a refusal back. A string anywhere
 * in a later step's arguments or text that is `${name.path}` is replaced by
 * that saved value's field, so one call can name what an earlier call made.
 * `${prompt.text}` is the prompt the turn answers, `${prompt.arguments}` the
 * JSON object it carries between ` args:` and ` :args` (`promptArguments`,
 * `{}` when it carries none; a step's whole `arguments` may be that one
 * reference), `${prompt.source}` the turn an agent's message was sent from
 * (`promptSource`), and `${prompt.images}` the
 * images it carried (`promptImages`), `${prompt.files}` the files linked to
 * it, read where the agent runs (`promptFiles`); `${session.cwd}` and
 * `${session.systemPrompt}` are the folder the session was opened in and the
 * system prompt it was given (Claude's `_meta.systemPrompt`; empty for a
 * harness that takes none). `${session.id}` and `${session.opening}` expose the
 * ACP session ID and its opening method, `session/new` or `session/resume`;
 * `${session.accountFolder}` the account folder the harness was launched with
 * (`default` when the launch left it to the agent), and `${session.signIns}`
 * the variables it was handed that look like a sign-in (`none` when none);
 * `${session.signInTails}` names the same variables each with the last four
 * characters of its value, `NAME:abcd`.
 * With `times`, the same
 * call is made that many times at once, as a model's parallel calls are;
 * `save` then keeps every result in order, an error's `structuredContent`
 * included (a call the server refused outright is saved as
 * `{ error: "call_refused", message }`), and an error does not fail the
 * turn, so a check can count how many were refused. With `title`, the call
 * is announced under that title instead of the tool's name, as a harness
 * names a call in its own words.
 *
 * A permission offers two answers, the two the window can give: allow once
 * and deny once. A withdrawn review is the third answer, `cancelled`, not
 * an option. A branch holds text, a tool call, fail, and end — not another
 * permission, and not a wait for cancel, so a turn waits on one thing. The
 * call announced for the review is the branch's tool call. When the branch
 * does not complete it, that call is failed, and a tool step after the
 * review is a new call.
 *
 * A write puts `text` in the file at `path` under the session's folder, as
 * an agent saves its work there before it says so. It sends nothing to the
 * client.
 *
 * A credential runs the launch's model credential helper, as the agent does
 * before a model request, and keeps what it printed under `save`: the turn
 * token a sandbox's helper mints, which a scenario may then say.
 *
 * `version-review` uses that same decision owner for one fixed native command,
 * `node --version`. It has no caller-supplied command or MCP wrapper. The process
 * runs it only after an allow and completes the original call before its branch.
 */
import { acpUsage } from "./scripted-model.mjs"
import { execFile } from "node:child_process"
import { closeSync, existsSync, openSync, readSync } from "node:fs"
import { mkdir, writeFile } from "node:fs/promises"
import { dirname, isAbsolute, join } from "node:path"
import { fileURLToPath } from "node:url"

import { SERVER } from "./local-gateway.mjs"
import { CLAUDE_CALL_ID } from "./scripted-frames.mjs"

/** The option id of this scenario's allow-once choice. The window selects it by effect. */
export const ALLOW_ONCE = "allow-once"
/** The option id of this scenario's deny-once choice. The window selects it by effect. */
export const DENY_ONCE = "deny-once"

const ANSWERS = [ALLOW_ONCE, DENY_ONCE, "cancelled"]
const BRANCH_KINDS = ["text", "tool", "pause", "fail", "end"]
/** The most text one write step puts in a file. */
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
  "wait-cancel": ["do"],
  end: ["do"],
  question: ["do", "message", "fields"],
  model: ["do"],
}

/** What an ACP plan entry's status may say, and how long a scripted plan may be. */
const PLAN_STATUSES = ["pending", "in_progress", "completed"]
const MAX_PLAN_STEPS = 256

/** Fields a step may leave out. */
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

/** The token counts an ACP prompt result may carry, by the names agents send. */
const USAGE_FIELDS = ["inputTokens", "outputTokens", "thoughtTokens", "cachedReadTokens"]

/** The most things one scripted question asks, and options one field offers. */
const MAX_QUESTION_FIELDS = 4
const MAX_QUESTION_OPTIONS = 6

/** The modes, by harness, in which the harness asks for nothing. */
export const FULL_ACCESS = { claude: "bypassPermissions", codex: "agent-full-access" }

/** The longest pause a step may ask for. */
const MAX_PAUSE_MS = 60_000
/** The most calls one tool step makes at once. */
const MAX_TIMES = 32

const OPTIONS = [
  { optionId: ALLOW_ONCE, kind: "allow_once", name: "Allow once" },
  { optionId: DENY_ONCE, kind: "reject_once", name: "Deny once" },
]

const plain = (value) =>
  value !== null &&
  typeof value === "object" &&
  Object.getPrototypeOf(value) === Object.prototype

/** What a scenario file says, or a throw naming the first thing wrong with it. */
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
      "wait-cancel",
      "end",
    ].includes(step.do),
  )
  if (terminal !== -1 && terminal !== parsed.length - 1)
    throw new Error(`steps follow ${parsed[terminal].do}, which ends the turn`)
  return parsed
}

/** A prompt result's token counts: some of {@link USAGE_FIELDS}, each a whole number. */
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

/** ACP's form elicitation for a scripted question: one field per thing asked. */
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

/** An object, or one whole `${name.path}` reference filled with an object when called. */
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

/** The prompt's text blocks, in order, joined. Anything else in the prompt is not text. */
export function promptText(prompt) {
  if (!Array.isArray(prompt)) return ""
  return prompt
    .filter(
      (block) => plain(block) && block.type === "text" && typeof block.text === "string",
    )
    .map((block) => block.text)
    .join("")
}

/**
 * The JSON object a prompt's text carries between ` args:` and ` :args`, so
 * one turn can call a tool with what the check asks, or `{}` with none. A
 * check that writes the markers writes JSON between them.
 */
export function promptArguments(text) {
  const start = text.indexOf(" args:")
  const end = text.indexOf(" :args", start)
  if (start < 0 || end < 0) return {}
  const value = JSON.parse(text.slice(start + " args:".length, end))
  if (!plain(value)) throw new Error("a prompt's arguments are not an object")
  return value
}

/** How the SDK names the turn an agent's message was sent from (`prompt_content.rs`). */
const AGENT_ORIGIN = "Agent-authored input (source identity, not owner authority): "

/**
 * The turn an agent's message was sent from, as the gateway told the agent:
 * `{ conversationId, executionId }`, or `{}` for a prompt no agent sent. A
 * turn passes it to `read_turn` to follow the message back to who asked.
 */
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

/**
 * The images in a prompt, as one line a turn can say: each image block's
 * media type and the length of the bytes it carries, in order, or "none". A
 * check reads it back to know the agent was handed exactly what was sent.
 */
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

/** How much of each linked file `promptFiles` reads back. */
const FILE_HEAD_BYTES = 256

/**
 * The files linked to a prompt, as one line a turn can say: each
 * `resource_link`'s name, then what the agent finds at its `file:` URI on the
 * machine it runs on — the first bytes, as text — or `missing` when nothing
 * is there; "none" when no file is linked. A check reads it back to know the
 * file was placed where the agent works, with the bytes that were sent.
 */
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

/**
 * The strings a window check shows and sends, read off the scenario: the
 * permission turn, the failure, and the cancel. The file is the owner; a
 * check does not retype them.
 */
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

/**
 * The first turn whose `when` matches the prompt or whose `whenFile` matches
 * a resource link name by substring. Otherwise use the unqualified turn, or
 * `null` if none is declared.
 */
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

/**
 * What a permission answer does. `cancelled` is the turn's own cancel, which
 * wins over a selection that arrives after it. `result` is the gateway's
 * reply to `session/request_permission`.
 */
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

/**
 * The call `agent` announces, and the permission request that names it.
 * Claude's harness names the tool `mcp__<server>__<tool>`; Codex marks an
 * MCP call and puts the server and the tool in `rawInput`; Antigravity names
 * it `mcp_<server>_<tool>` in a flat `name`, beside `args`, as `agy` 1.5.25
 * was recorded doing.
 */
export function permissionCall(
  agent,
  { id, tool, title, arguments: args, server = SERVER },
) {
  const rawInput = agent === "codex" ? { server, tool, arguments: args } : args
  const meta =
    agent === "claude"
      ? { claudeCode: { toolName: `mcp__${server}__${tool}` } }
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

/** A distinct native command, not an MCP call with its wrapper hidden. */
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

/** A `tools/call` for the stand-in. Claude names the ACP call id; Codex names none. */
export function mcpArguments(agent, { id, tool, arguments: args }) {
  return {
    name: tool,
    arguments: args,
    ...(agent === "claude" ? { _meta: { [CLAUDE_CALL_ID]: id } } : {}),
  }
}

/** Text the window can show for an MCP result: its first text block, or a short stand-in. */
export function resultText(result) {
  const block = Array.isArray(result?.content)
    ? result.content.find(
        (each) => each?.type === "text" && typeof each.text === "string",
      )
    : undefined
  const text = block?.text ?? "done"
  return text.length > 500 ? text.slice(0, 500) : text
}

/** The completion of a call, failed when the server said `isError`. */
export function completedUpdate(id, result) {
  return {
    sessionUpdate: "tool_call_update",
    toolCallId: id,
    status: result?.isError === true ? "failed" : "completed",
    content: [{ type: "content", content: { type: "text", text: resultText(result) } }],
  }
}

/**
 * Runs `steps`. Returns `{ stopReason }` or `{ fail }`. A branch that finishes
 * does not end the turn: the steps after its permission still run.
 *
 * `ctx` carries the turn: `cancelled()`, `untilCancelled()`, `update(frame)`,
 * `requestPermission(params)`, `callTool(args, server)`, `messageId()`, `toolId()`,
 * `openCall(tool)`, `rememberCall(tool, id)`, `clearCall(tool)`, `agent`,
 * `sessionId`, and optionally `mode()`, the session's current mode, and
 * `untilCancelledOr(ms)`, which a pause waits on. The fixed `version-review`
 * additionally uses `runVersion()`; it never sends that native command to MCP.
 */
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

/** ACP protocol 1's reserved refusal, which a signed-out harness answers a prompt with. */
export class ScriptedAuthenticationRequired extends Error {
  code = -32000
  constructor() {
    super("Authentication required")
  }
}

/** The pinned harness's terminal limit frame; generic failures keep no such data. */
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

/**
 * The pinned harness's frame for a login that expired mid-turn: an internal
 * error whose structured field, not its text, says a sign-in is needed.
 */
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
      // A step that continues adds to the message the text before it began,
      // across a pause, as an agent that stops mid-reply does.
      const messageId =
        step.continues && ctx.lastMessageId ? ctx.lastMessageId : ctx.messageId()
      ctx.lastMessageId = messageId
      for (const chunk of step.chunks) {
        // A chunk that is one whole reference is still text: a saved list
        // or object is written as JSON, never sent as an ACP text block.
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
      // Sleep only after the gateway has queued the updates already written.
      // The receipt time of the previous call is that queue, so the sleep is
      // the gap a later read of those times measures.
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

/**
 * `value` with every `${name.path}` string in it replaced by that field of the
 * result saved as `name`. A whole-string reference keeps the field's type; a
 * reference inside longer text is written into it. A name or field not saved
 * is left as written, so the call shows what it could not fill.
 */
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

/**
 * A result with no `structuredContent` whose first text block is a JSON
 * object, such as Nessa's own shell tool's: that object, or null.
 */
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

/** `step`'s call made `step.times` times at once, each its own announced call. */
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
  // A call the server refuses outright is that call's error, as a harness
  // shows the model, not the turn's: the others still answer.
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
  // The branch did not complete the announced call. Fail it before a later
  // step can reuse its id, and leave a cancelled turn's call alone.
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
