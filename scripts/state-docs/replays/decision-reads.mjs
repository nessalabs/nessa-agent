import { isDeepStrictEqual } from "node:util"
import {
  readAnswered,
  readAsked,
  readFailed,
} from "../../../src/desktop/workspace/model/decision-reads.ts"

const SPEC = "docs/state/tla/services/desktop/workspace/DecisionReads.tla"
const CONFIG = "docs/state/tla/services/desktop/workspace/DecisionReads.cfg"

function decisionsFor(read) {
  return [{ id: `decision-${read}` }]
}

function findTransition(prev, next, targetOutcome) {
  if (Array.isArray(next.outcome)) {
    for (let i = 0; i < next.outcome.length; i += 1) {
      if (prev.outcome[i] === "pending" && next.outcome[i] === targetOutcome) {
        return i + 1
      }
    }
    return undefined
  }
  for (const key of Object.keys(next.outcome)) {
    if (prev.outcome[key] === "pending" && next.outcome[key] === targetOutcome) {
      return Number.parseInt(key, 10)
    }
  }
  return undefined
}

function stepWith(ops) {
  return (prev, next, impl) => {
    if (isDeepStrictEqual(prev, next)) return { action: "noop", state: impl }

    if (next.asked > prev.asked) {
      return {
        action: `Ask:${next.asked}`,
        state: { held: ops.readAsked(impl.held, next.asked) },
      }
    }

    const answered = findTransition(prev, next, "answered")
    if (answered !== undefined) {
      return {
        action: `Answer:${answered}`,
        state: { held: ops.readAnswered(impl.held, answered, decisionsFor(answered)) },
      }
    }

    const failed = findTransition(prev, next, "failed")
    if (failed !== undefined) {
      return {
        action: `Fail:${failed}`,
        state: { held: ops.readFailed(impl.held, failed) },
      }
    }

    throw new Error(
      `Unmapped DecisionReads transition: ${JSON.stringify({ prev, next })}`,
    )
  }
}

function brokenReadAnsweredOverwritesShown(held, read, decisions) {
  return {
    latest: held.latest,
    shown: read,
    state: read === held.latest ? "read" : held.state,
    decisions,
  }
}

export const decisionReadsReplay = {
  id: "desktop-workspace-decision-reads",
  name: "DecisionReads",
  spec: SPEC,
  config: CONFIG,
  sources: ["src/desktop/workspace/model/decision-reads.ts"],
  defaultSeed: 42,
  init: () => ({ held: undefined }),
  step: stepWith({ readAsked, readAnswered, readFailed }),
  observe: (impl) => ({
    asked: impl.held?.latest ?? 0,
    shown: impl.held?.shown ?? 0,
    state: impl.held?.state ?? "none",
  }),
  expect: (tla) => ({
    asked: tla.asked,
    shown: tla.shown,
    state: tla.state,
  }),
  negativeControls: [
    {
      name: "stale-answer-overwrites-shown",
      description:
        "Applies any answered read regardless of held.shown (breaks ShowsNewestAnswered).",
      step: stepWith({
        readAsked,
        readAnswered: brokenReadAnsweredOverwritesShown,
        readFailed,
      }),
    },
  ],
}
