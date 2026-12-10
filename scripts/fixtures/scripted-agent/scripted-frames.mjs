import { readFileSync } from "node:fs"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"

import { TOOLS } from "../../../verification/eval/fixtures/mcp-server/server.mjs"

const SERVER = "mcptest"
const repoRoot = resolve(dirname(fileURLToPath(import.meta.url)), "../../..")

export const AGENTS = ["codex", "claude"]
export const SCENARIO_AGENTS = [...AGENTS, "opencode", "kiro", "antigravity", "quokka"]

export const ANTIGRAVITY_THOUGHT_LEVELS = ["low", "medium", "high", "xhigh"]
export const ANTIGRAVITY_MODES = ["default", "accept-edits", "auto", "plan"]

export const KIRO_AGENTS = ["kiro_default", "kiro_planner", "kiro_guide"]

export const CLAUDE_CALL_ID = "claudecode/toolUseId"

export const RECORDED_TOOL = "show_chart"

export function recording(agent) {
  const file = join(
    repoRoot,
    `crates/nessa-sdk/tests/infrastructure/acp/vendors/${agent}/tools/fixtures/mcp_live_frames.json`,
  )
  return JSON.parse(readFileSync(file, "utf8"))
}

export function recordedCall(agent, recorded, tool = RECORDED_TOOL) {
  const name = agent === "claude" ? `mcp__${SERVER}__${tool}` : tool
  const frames = recorded.calls?.[name]
  if (!Array.isArray(frames) || frames.length === 0)
    throw new Error(`the ${agent} recording has no ${name} call`)
  return frames
}

export function recordedArguments(agent, recorded) {
  const inputs = recordedCall(agent, recorded)
    .filter((frame) => frame.rawInput !== undefined)
    .map((frame) => (agent === "codex" ? frame.rawInput.arguments : frame.rawInput))
  if (inputs.length === 0) throw new Error(`the ${agent} recording has no arguments`)
  return inputs.at(-1)
}

export function harnessInfo(agent) {
  if (agent === "quokka") return { name: "Quokka ACP", version: "1.0.0" }
  const pinned = {
    opencode: "OpenCode",
    kiro: "Kiro CLI Agent",
    antigravity: "Antigravity ACP Server",
  }
  if (Object.hasOwn(pinned, agent)) {
    const file = join(repoRoot, "catalog/runtimes.json")
    const versions = new Set(
      JSON.parse(readFileSync(file, "utf8")).agents[agent].bands.map(
        ({ maxTestedCliVersion }) => maxTestedCliVersion,
      ),
    )
    if (versions.size !== 1) throw new Error(`${file} does not test one ${agent} version`)
    return { name: pinned[agent], version: [...versions][0] }
  }
  const file = join(repoRoot, `crates/nessa-sdk/harnesses/${agent}-acp/package.json`)
  const dependencies = Object.entries(JSON.parse(readFileSync(file, "utf8")).dependencies)
  if (dependencies.length !== 1)
    throw new Error(`${file} pins ${dependencies.length} packages, not one harness`)
  const [[name, version]] = dependencies
  return { name, version }
}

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

export const STEERS = new Set(["claude", "codex"])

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

function antigravityRecording(name) {
  return JSON.parse(
    readFileSync(join(repoRoot, `verification/agents/recordings/${name}`), "utf8"),
  )
}

export const ANTIGRAVITY_TIER = antigravityRecording("antigravity-1.5.25.json").frames
  .sessionNew._meta.antigravity.tier

export const ANTIGRAVITY_RESET_AFTER_MS = 2 * 60 * 60 * 1000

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

export const recordedResult = () => TOOLS[RECORDED_TOOL].call({})

const plainObject = (value) =>
  value !== null &&
  typeof value === "object" &&
  Object.getPrototypeOf(value) === Object.prototype

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b)
const sameKeys = (a, b) => same(Object.keys(a).sort(), Object.keys(b).sort())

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

const renamed = (recorded, { tool }) => recorded.replaceAll(RECORDED_TOOL, () => tool)
const claudeSays = (_, { result }) => JSON.stringify(result.structuredContent)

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

export const at = (value, path) =>
  path.reduce((each, key) => (holds(each, key) ? each[key] : undefined), value)

export function withAt(value, [key, ...rest], to) {
  const copy = Array.isArray(value) ? [...value] : { ...value }
  copy[key] = rest.length === 0 ? to : withAt(value[key], rest, to)
  return copy
}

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
