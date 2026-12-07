/**
 * What `scripted-agent.mjs` says, as pure functions: the handshake answers a
 * harness gives the gateway, and one MCP tool call reported in the frames a
 * harness was recorded sending. Pure, so `scripted-frames.test.mjs` checks
 * them without a gateway.
 *
 * The frames are the recording's, not this module's: the SDK's parser
 * fixtures hold each harness's live run, and a call is reported as one
 * recorded call was — the same frames, in the same order, each value as
 * recorded — with only the call's id, its tool's name and its result written
 * at the places that harness carries them (`PLACES`). Claude, and a Codex
 * call other than the one Codex ran without asking, copy the recorded
 * `show_chart` call. Codex ran `review_rows` without asking; that recording
 * (`toolSearchTurn`) is what a replay of that tool copies: `tool_call`, then
 * `tool_call_update` `completed`, and no bare `in_progress` update. What this
 * knows of a harness is those places; the test checks them against the
 * `show_chart` recordings, so a recording that carries the call anywhere else
 * fails it, and replaying a recorded call reproduces that recording.
 * `scripted-frames.test.mjs` holds a replay of the unasked call to
 * `toolSearchTurn`. One thing it knows comes from elsewhere: where Claude's
 * harness names a call in its `tools/call` (`CLAUDE_CALL_ID`), which the test
 * holds to the SDK's `CALL_ID`, not to the recordings.
 */
import { readFileSync } from "node:fs"
import { join } from "node:path"

import { SERVER, repoRoot } from "./local-gateway.mjs"
import { TOOLS } from "./server.mjs"

/** The harnesses with recordings. */
export const AGENTS = ["codex", "claude"]
export const SCENARIO_AGENTS = [...AGENTS, "opencode", "kiro", "antigravity", "quokka"]

/** Antigravity's thinking levels and approval modes, as `agy` 1.5.25 lists them. */
export const ANTIGRAVITY_THOUGHT_LEVELS = ["low", "medium", "high", "xhigh"]
export const ANTIGRAVITY_MODES = ["default", "accept-edits", "auto", "plan"]

/** The agents Kiro offers as ACP session modes, as its built-in agents. */
export const KIRO_AGENTS = ["kiro_default", "kiro_planner", "kiro_guide"]

/**
 * Where Claude's harness names a forwarded call in its `tools/call` params'
 * `_meta`: the call's ACP `toolCallId`. The SDK's `CALL_ID` (`stand_in.rs`) is
 * the copy that matters, as the gateway's stand-in reads it; the test holds
 * this one to it, naming both values when they differ.
 */
export const CLAUDE_CALL_ID = "claudecode/toolUseId"

/**
 * The recorded call a replay copies, except Codex's unasked call (`framesOf`).
 * A replayed call is made with its arguments (`recordedArguments`).
 */
export const RECORDED_TOOL = "show_chart"

/** `agent`'s recorded frames, as the SDK's parser fixtures hold them. */
export function recording(agent) {
  const file = join(
    repoRoot,
    `crates/nessa-sdk/tests/infrastructure/acp/vendors/${agent}/tools/fixtures/mcp_live_frames.json`,
  )
  return JSON.parse(readFileSync(file, "utf8"))
}

/** The recorded frames of a call of `tool` (by default the one this replays), from `recorded` (`recording(agent)`). */
export function recordedCall(agent, recorded, tool = RECORDED_TOOL) {
  const name = agent === "claude" ? `mcp__${SERVER}__${tool}` : tool
  const frames = recorded.calls?.[name]
  if (!Array.isArray(frames) || frames.length === 0)
    throw new Error(`the ${agent} recording has no ${name} call`)
  return frames
}

/**
 * The arguments the recorded call was made with, as its frames carry them:
 * Codex's `rawInput.arguments`, Claude's last `rawInput` (its announcement's
 * comes before the model's arguments). A replayed call is made with these,
 * since the frames copy them from the recording.
 */
export function recordedArguments(agent, recorded) {
  const inputs = recordedCall(agent, recorded)
    .filter((frame) => frame.rawInput !== undefined)
    .map((frame) => (agent === "codex" ? frame.rawInput.arguments : frame.rawInput))
  if (inputs.length === 0) throw new Error(`the ${agent} recording has no arguments`)
  return inputs.at(-1)
}

/**
 * The harness `agent`'s gateway runs, as its package pins it: the name and
 * version the SDK requires of `initialize`'s `agentInfo`, and the version the
 * recording came from (`scripted-frames.test.mjs` fails when they part).
 */
export function harnessInfo(agent) {
  if (agent === "quokka") return { name: "Quokka ACP", version: "1.0.0" }
  const pinned = {
    opencode: "OpenCode",
    kiro: "Kiro CLI Agent",
    antigravity: "Antigravity ACP Server",
  }
  if (Object.hasOwn(pinned, agent)) {
    const file = join(repoRoot, "crates/nessa-agent-install/data/agent-releases.json")
    const versions = new Set(
      JSON.parse(readFileSync(file, "utf8")).agents[agent].map(({ version }) => version),
    )
    if (versions.size !== 1) throw new Error(`${file} does not pin one ${agent} release`)
    return { name: pinned[agent], version: [...versions][0] }
  }
  const file = join(repoRoot, `crates/nessa-sdk/harnesses/${agent}-acp/package.json`)
  const dependencies = Object.entries(JSON.parse(readFileSync(file, "utf8")).dependencies)
  if (dependencies.length !== 1)
    throw new Error(`${file} pins ${dependencies.length} packages, not one harness`)
  const [[name, version]] = dependencies
  return { name, version }
}

/**
 * `initialize` reports the pinned harness and the fixture's implemented
 * capabilities. The SDK restores through `session/resume`, so the fixture
 * does not offer OpenCode's other session methods.
 */
export const initializeResult = (agent) => ({
  protocolVersion: 1,
  agentInfo: harnessInfo(agent),
  agentCapabilities: {
    loadSession: false,
    promptCapabilities: { image: true },
    sessionCapabilities: { resume: {} },
  },
  authMethods: [],
  _meta: { steering: { supported: STEERS.has(agent) } },
})

/** The harnesses whose adapter answers `_session/steering`. */
export const STEERS = new Set(["claude", "codex"])

/**
 * The config options a session of each harness has, by id, with the ACP
 * category each is listed under (`null`: none): `model` and `mode`, and the
 * harness's own effort option, where offered.
 */
const OPTIONS = {
  codex: { model: null, mode: null, reasoning_effort: "thought_level" },
  claude: { model: null, mode: null, effort: "thought_level" },
  opencode: { model: "model", mode: "mode" },
  kiro: { mode: "mode" },
  antigravity: { model: "model", thought_level: "thought_level", mode: "mode" },
  quokka: {},
}
const OPENCODE_MODES = [
  { value: "build", name: "Build" },
  { value: "plan", name: "Plan" },
]

/**
 * `agent`'s session's config options as ACP lists them, from `values` (option
 * id → current value). The model option offers the SDK catalog for its current provider; other
 * options report their current value. The fixture acknowledges the requested
 * native selection; it does not decide the window's choice.
 */
const catalog = JSON.parse(
  readFileSync(join(repoRoot, "crates/nessa-sdk/data/models.json"), "utf8"),
).models

export const configOptions = (agent, values) =>
  Object.entries(values).map(([id, value]) => ({
    id,
    name: id,
    type: "select",
    ...(OPTIONS[agent][id] ? { category: OPTIONS[agent][id] } : {}),
    currentValue: value,
    options:
      id === "model"
        ? catalog
            .filter(
              (model) =>
                model.provider ===
                catalog.find((current) => current.modelId === value)?.provider,
            )
            .map((model) => ({ value: model.modelId, name: model.displayName }))
        : agent === "opencode" && id === "mode"
          ? OPENCODE_MODES
          : agent === "kiro" && id === "mode"
            ? KIRO_AGENTS.map((agent) => ({ value: agent, name: agent }))
            : agent === "antigravity" && id !== "model"
              ? (id === "mode" ? ANTIGRAVITY_MODES : ANTIGRAVITY_THOUGHT_LEVELS).map(
                  (choice) => ({ value: choice, name: choice }),
                )
              : [{ value, name: value }],
  }))

/** The recorded antigravity file `name` under `verification/agents/recordings`. */
function antigravityRecording(name) {
  return JSON.parse(
    readFileSync(join(repoRoot, `verification/agents/recordings/${name}`), "utf8"),
  )
}

/** The plan agy 1.5.25 names in `session/new`'s `_meta`. */
export const ANTIGRAVITY_TIER = antigravityRecording("antigravity-1.5.25.json").frames
  .sessionNew._meta.antigravity.tier

/** How long after `agy usage` the scripted Gemini five-hour window refreshes. */
export const ANTIGRAVITY_RESET_AFTER_MS = 2 * 60 * 60 * 1000

/**
 * What the scripted `agy usage --output-format json` prints at `nowMs`: the
 * recorded answer with the Gemini five-hour window spent and refreshing
 * `ANTIGRAVITY_RESET_AFTER_MS` later.
 */
export function antigravityUsage(nowMs) {
  const usage = antigravityRecording("antigravity-usage-1.5.25.json")
  delete usage.recorded
  const reset = new Date(nowMs + ANTIGRAVITY_RESET_AFTER_MS)
    .toISOString()
    .replace(/\.\d{3}Z$/, "Z")
  for (const group of usage.command.data.groups)
    for (const bucket of group.buckets)
      if (bucket.id === "gemini-5h") {
        bucket.remaining_fraction = 0
        bucket.reset_time = reset
      }
  return usage
}

/**
 * The options a new session starts with: `model` as the gateway configured
 * it (Codex: `CODEX_CONFIG`'s `model`; Claude: `session/new`'s
 * `_meta.claudeCode.options.model`), and `mode` as Codex's
 * `INITIAL_AGENT_MODE` or Claude's `permissionMode`, else `default`.
 * OpenCode opens on the SDK fixture's default model in `build`; the SDK
 * selects the configured model and then `plan` over ACP.
 */
export function initialOptions(agent, env, params) {
  if (agent === "opencode") return { model: "opencode/big-pickle", mode: "build" }
  if (agent === "kiro") return { mode: "kiro_default" }
  if (agent === "antigravity")
    return { model: "gemini-4-neon", thought_level: "high", mode: "default" }
  if (agent === "quokka") return {}
  if (agent === "codex") {
    const config = JSON.parse(env.CODEX_CONFIG ?? "{}")
    if (!config.model) throw new Error("CODEX_CONFIG names no model")
    return { model: config.model, mode: env.INITIAL_AGENT_MODE ?? "default" }
  }
  const options = params?._meta?.claudeCode?.options ?? {}
  if (!options.model) throw new Error("session/new names no model")
  return { model: options.model, mode: options.permissionMode ?? "default" }
}

/** `agent`'s options `values` with `configId` set to `value`; `null` for an option its session does not have. */
export function setOption(agent, values, configId, value) {
  if (!Object.hasOwn(OPTIONS[agent], configId)) return null
  if (
    ["opencode", "kiro", "antigravity"].includes(agent) &&
    !configOptions(agent, values)
      .find(({ id }) => id === configId)
      .options.some((choice) => choice.value === value)
  )
    return null
  return { ...values, [configId]: value }
}

/**
 * What Kiro's `session/new` answers in place of config options: the agents it
 * offers as session modes and the one the session started in, and its model
 * left to Kiro's own routing.
 */
export const kiroSession = (values) => ({
  modes: {
    currentModeId: values.mode,
    availableModes: KIRO_AGENTS.map((id) => ({ id, name: id, description: "" })),
  },
  models: {
    currentModelId: "auto",
    availableModels: [{ modelId: "auto", name: "Auto" }],
  },
})

/** The recorded call's result: the test server's own answer for the recorded tool. */
export const recordedResult = () => TOOLS[RECORDED_TOOL].call({})

const plainObject = (value) =>
  value !== null &&
  typeof value === "object" &&
  Object.getPrototypeOf(value) === Object.prototype

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)
const sameKeys = (a, b) => same(Object.keys(a).sort(), Object.keys(b).sort())

/**
 * Why a call of `tool` that returned `result` cannot be replayed in the
 * recorded call's frames, or `null` when it can: it can when the tool is one
 * of the test server's own, under a name no harness rewrites, and its result
 * is shaped as the recorded call's is — the same keys, as many content blocks,
 * each of the recorded block's keys and type with text, and
 * `structuredContent` a non-empty object. Anything else (a failure, a text-only result, `_meta`, an image, a
 * dotted name) a harness reports in frames of its own, which no replay of
 * the recorded call would match.
 */
export function unreplayable(tool, result) {
  if (!Object.hasOwn(TOOLS, tool)) return `${tool} is not one of the test server's tools`
  if (!/^[A-Za-z0-9_-]+$/.test(tool)) return `${tool}: a harness may rewrite this name`
  const recorded = recordedResult()
  if (!plainObject(result) || !sameKeys(result, recorded))
    return `${tool}'s result is not shaped as the recorded call's (${Object.keys(recorded).join(", ")})`
  const [block] = recorded.content
  if (
    !Array.isArray(result.content) ||
    result.content.length !== recorded.content.length ||
    !result.content.every(
      (each) =>
        plainObject(each) &&
        sameKeys(each, block) &&
        each.type === block.type &&
        typeof each.text === "string",
    )
  )
    return `${tool}'s content is not the recorded call's kind of block`
  if (
    !plainObject(result.structuredContent) ||
    Object.keys(result.structuredContent).length === 0
  )
    return `${tool}'s structuredContent is not a non-empty object, as the recorded call's is`
  return null
}

/** The recorded name, with the recorded tool's put in its place. */
const renamed = (recorded, { tool }) => recorded.replaceAll(RECORDED_TOOL, () => tool)
/** Claude's rendering of a result: the JSON of its `structuredContent`. */
const claudeSays = (_, { result }) => JSON.stringify(result.structuredContent)

/**
 * Where each harness's frames carry the call, as paths into a frame: its id,
 * its tool's name, and (`result: true`) its result. A replay writes the new
 * call at these places, in the frames that have them, and copies everything
 * else from the recording; `scripted-frames.test.mjs` checks the recordings
 * carry the recorded call nowhere else.
 */
export const PLACES = {
  codex: [
    { path: ["toolCallId"], put: (_, { id }) => id },
    { path: ["title"], put: renamed },
    { path: ["rawInput", "tool"], put: renamed },
    {
      path: ["rawOutput", "result", "content"],
      put: (_, { result }) => result.content,
      result: true,
    },
    {
      path: ["rawOutput", "result", "structuredContent"],
      put: (_, { result }) => result.structuredContent,
      result: true,
    },
  ],
  claude: [
    { path: ["toolCallId"], put: (_, { id }) => id },
    { path: ["title"], put: renamed },
    { path: ["_meta", "claudeCode", "toolName"], put: renamed },
    { path: ["_meta", "claudeCode", "toolResponse"], put: claudeSays, result: true },
    { path: ["rawOutput"], put: claudeSays, result: true },
    { path: ["content", 0, "content", "text"], put: claudeSays, result: true },
  ],
}

const holds = (value, key) =>
  value !== null && typeof value === "object" && Object.hasOwn(value, key)

/** The value at `path` in `value`, or `undefined` where it has none. */
export const at = (value, path) =>
  path.reduce((each, key) => (holds(each, key) ? each[key] : undefined), value)

/** `value` with `to` at `path` (which it holds), copied rather than changed. */
export function withAt(value, [key, ...rest], to) {
  const copy = Array.isArray(value) ? [...value] : { ...value }
  copy[key] = rest.length === 0 ? to : withAt(value[key], rest, to)
  return copy
}

/**
 * The frames a replay of `tool` copies. Codex's unasked call is the one
 * `toolSearchTurn` names (two frames, no bare status). Every other call is
 * the recorded `show_chart` call.
 */
function framesOf(agent, recorded, tool) {
  if (agent === "codex" && Object.hasOwn(recorded, "toolSearchTurn")) {
    const frames = recorded.toolSearchTurn?.frames
    if (
      Array.isArray(frames) &&
      frames.some((frame) => at(frame, ["rawInput", "tool"]) === tool)
    )
      return frames
  }
  return recordedCall(agent, recorded)
}

/**
 * The frames reporting one call of `tool`, with id `id`, which returned
 * `result` (an MCP `CallToolResult`): the frames `framesOf` selects, with
 * this call written at the places its harness carries a call (`PLACES`).
 * Throws for a call the recorded one cannot stand for (`unreplayable`), and
 * for a recording with no place for the result.
 */
export function callFrames(agent, recorded, { id, tool, result }) {
  const refused = unreplayable(tool, result)
  if (refused) throw new Error(`cannot replay: ${refused}`)
  const call = { id, tool, result }
  let results = 0
  const frames = framesOf(agent, recorded, tool).map((frame) =>
    PLACES[agent].reduce((each, place) => {
      const recordedValue = at(each, place.path)
      if (recordedValue === undefined) return each
      if (place.result) results += 1
      return withAt(each, place.path, place.put(recordedValue, call))
    }, frame),
  )
  if (results === 0)
    throw new Error(`the ${agent} recording has no place for ${tool}'s result`)
  return frames
}
