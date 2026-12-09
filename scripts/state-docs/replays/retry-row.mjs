import {
  retryCaption,
  retryChains,
  showsTerminal,
} from "../../../src/desktop/workspace/model/retry.ts"

const MAX_RESUMES = 3

const STATUS_MAP = new Map([
  ["running", "running"],
  ["completed", "completed"],
  ["passing", "failed"],
  ["final", "failed"],
  ["stopped", "cancelled"],
])

function isRetryOwed(tla) {
  const latest = tla.tries[tla.tries.length - 1]
  const declined = tla.edges.length > 1
  return (
    latest === "passing" &&
    tla.tries.length <= MAX_RESUMES &&
    !tla.moved &&
    !declined &&
    !tla.spent
  )
}

function buildTurns(tla) {
  const owed = isRetryOwed(tla)
  return tla.tries.map((status, index) => {
    const mapped = STATUS_MAP.get(status)
    if (mapped === undefined) throw new Error(`Unknown RetryRow status ${status}`)
    const isLatest = index === tla.tries.length - 1
    return {
      executionId: `try-${index + 1}`,
      ...(index === 0 ? {} : { resumedFrom: `try-${index}` }),
      resumeAttempt: index,
      status: mapped,
      ...(mapped === "failed" ? { error: "transient" } : {}),
      ...(isLatest && owed ? { retryOwed: true } : {}),
    }
  })
}

function actionName(prev, next) {
  if (next.tries.length > prev.tries.length) return "Resume"
  if (next.moved && !prev.moved) return "MoveOn"
  if (next.spent && !prev.spent) return "GiveUp"
  if (!next.spent && prev.spent) return "Reopen"
  if (next.edges.length > prev.edges.length && prev.edges.length === 1) {
    return next.tries.length === MAX_RESUMES + 1 ? "Exhaust" : "Decline"
  }
  const prevLatest = prev.tries[prev.tries.length - 1]
  const nextLatest = next.tries[next.tries.length - 1]
  if (prevLatest !== nextLatest) return `Settle:${nextLatest}`
  return "noop"
}

function expectedCaption(tla) {
  const latest = tla.tries[tla.tries.length - 1]
  const endingStage = tla.edges.length === 0 ? "open" : tla.edges[0]
  const shown = endingStage === "cancelled" ? "stopped" : latest
  if (isRetryOwed(tla)) return "waiting"
  if (shown === "passing" || shown === "final") return "failed"
  if (tla.tries.length === 1) return "none"
  if (shown === "running") return "running"
  if (shown === "completed") return "recovered"
  return "stopped"
}

function observeWith(captionFn) {
  return (turns) => {
    const chains = retryChains(turns)
    const chain = chains[0] ?? []
    const caption = captionFn(chain)
    return {
      chainCount: chains.length,
      captionPhase: caption ? caption.phase : "none",
      showsTerminal: showsTerminal(chain),
    }
  }
}

function brokenRetryCaption(chain) {
  const latest = chain[chain.length - 1]
  if (latest?.status === "failed") {
    return {
      phase: "failed",
      tries: (latest.resumeAttempt ?? 0) + 1,
      errors: latest.error ? [latest.error] : [],
    }
  }
  return retryCaption(chain)
}

export const retryRowReplay = {
  id: "sdk-retry-row",
  name: "RetryRow",
  spec: "docs/state/tla/services/sdk/RetryRow.tla",
  config: "docs/state/tla/services/sdk/RetryRow.cfg",
  sources: ["src/desktop/workspace/model/retry.ts"],
  defaultSeed: 204303,
  init: (tla) => buildTurns(tla),
  step: (prev, next) => ({
    action: actionName(prev, next),
    state: buildTurns(next),
  }),
  observe: observeWith(retryCaption),
  expect: (tla) => ({
    chainCount: 1,
    captionPhase: expectedCaption(tla),
    showsTerminal: !isRetryOwed(tla),
  }),
  negativeControls: [
    {
      name: "failed-caption-ignores-retry-owed",
      description:
        "Renders a failed caption while retryOwed is still true, breaking WaitingIsOwed and NoFailureWhileOwed.",
      observe: observeWith(brokenRetryCaption),
    },
  ],
}
