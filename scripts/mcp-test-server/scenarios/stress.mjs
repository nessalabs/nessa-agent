import { readdirSync } from "node:fs"
import { demoTurns } from "./demo.mjs"
import { enterpriseTurns } from "./enterprise.mjs"
import * as shared from "./stress/shared.mjs"

export {
  ASK,
  CARRIED,
  CHILD_OUTLIVES_INPUT,
  CODE_LINES,
  ISSUE_BRIEF,
  ISSUE_PLAN,
  ISSUE_SPLIT_TITLE,
  ISSUE_UPDATE,
  ISSUE_UPDATE_BYTES,
  PROVIDER_REVIEW,
  PUBLISHED_PATH,
  STREAM_HOLD_MS,
  STREAM_WORDS,
  TRACE_CALLS,
  TRACE_HOLD_MS,
  TRACE_PAUSE_MS,
  WATCH_CALLS,
  issueSaid,
  streamWord,
} from "./stress/shared.mjs"

const directory = new URL("./stress/", import.meta.url)

async function loadStressParts(from = directory) {
  const files = readdirSync(from)
    .filter((file) => file.endsWith(".mjs") && !file.endsWith(".test.mjs"))
    .sort()
  const modules = await Promise.all(files.map((file) => import(new URL(file, from))))
  return files.map((file, at) => {
    const { PHRASES, SAID, turns } = modules[at]
    if (!PHRASES || !SAID || typeof turns !== "function")
      throw new Error(`scenarios/stress/${file} exports no PHRASES, SAID and turns`)
    return { file, PHRASES, SAID, turns }
  })
}

function mergeParts(parts, field) {
  const merged = {}
  const owner = new Map()
  for (const part of parts)
    for (const [key, value] of Object.entries(part[field])) {
      if (owner.has(key))
        throw new Error(
          `scenarios/stress/${part.file} ${field}.${key} is also in ${owner.get(key)}`,
        )
      owner.set(key, part.file)
      merged[key] = value
    }
  return merged
}

function orderedTurns(parts, context) {
  const placed = new Map()
  for (const part of parts)
    for (const [at, turns] of Object.entries(part.turns(context))) {
      if (placed.has(Number(at)))
        throw new Error(`scenarios/stress/${part.file} places a turn at ${at} twice`)
      placed.set(Number(at), turns)
    }
  return [...placed.keys()].sort((a, b) => a - b).flatMap((at) => placed.get(at))
}

const STRESS_PARTS = await loadStressParts()

export const STRESS = mergeParts(STRESS_PARTS, "PHRASES")

export const SAYS = mergeParts(STRESS_PARTS, "SAID")

export function stressScenario({
  agent = "claude",
  reviews = 20,
  largeBytes = 24_000,
  pauseMs = 3_000,
  longChunks = 40,
  longChunkBytes = 300,
  oversizedChunks = 240,
} = {}) {
  if (!["claude", "codex", "opencode", "kiro", "antigravity"].includes(agent))
    throw new Error("unsupported stress fixture agent")
  const many = Array.from({ length: Math.max(1, reviews) }, (_, index) =>
    shared.review(
      `Review ${index + 1} of ${reviews}`,
      { index },
      `Allowed ${index + 1}.`,
    ),
  )
  const providerToolReply = `${SAYS.providerTool}\${session.id}`
  const context = {
    agent,
    reviews,
    largeBytes,
    pauseMs,
    longChunks,
    longChunkBytes,
    oversizedChunks,
    many,
    providerToolReply,
  }
  return {
    turns: [
      ...orderedTurns(STRESS_PARTS, context),
      ...enterpriseTurns({ agent }, STRESS),
      ...demoTurns(),
    ],
  }
}
