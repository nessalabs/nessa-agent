import { isDeepStrictEqual } from "node:util"
import { threadAsksShown } from "../../../src/desktop/workspace/model/artifact-thread-asks.ts"

const SPEC = "docs/state/tla/services/desktop/workspace/ArtifactThreadWorking.tla"
const CONFIG = "docs/state/tla/services/desktop/workspace/ArtifactThreadWorking.cfg"
const ARTIFACT_ID = "a1"
const COMMENT_ID = "c1"

function messagesFrom(known, ended) {
  const endedSet = new Set(ended)
  return [...known]
    .sort((a, b) => a - b)
    .map((id) => ({
      id: `m-${id}`,
      role: "user",
      artifact: { artifactId: ARTIFACT_ID, commentId: COMMENT_ID },
      threadAsk: { working: !endedSet.has(id), executions: [] },
    }))
}

function actionName(prev, next) {
  if (isDeepStrictEqual(prev, next)) return "noop"
  if (next.n > prev.n) return `Ask:${next.n}`
  if (next.done.length > prev.done.length) {
    const endedId = next.done.find((id) => !prev.done.includes(id))
    return `End:${endedId}`
  }
  if (next.events.length < prev.events.length) {
    const delivered = prev.events.find(
      (entry) => !next.events.some((left) => isDeepStrictEqual(left, entry)),
    )
    return `Receive:${delivered.k}:${delivered.i}`
  }
  if (
    !isDeepStrictEqual(prev.known, next.known) ||
    !isDeepStrictEqual(prev.ended, next.ended)
  ) {
    return "Resync"
  }
  throw new Error(
    `Unmapped ArtifactThreadWorking transition: ${JSON.stringify({ prev, next })}`,
  )
}

function observeWith(shownFn) {
  return (state) => {
    const comments = [{ commentId: COMMENT_ID, replies: [] }]
    const shown = shownFn(
      messagesFrom(state.known, state.ended),
      ARTIFACT_ID,
      comments,
      false,
    )
    return {
      working: shown.get(COMMENT_ID) === "working",
    }
  }
}

function brokenLastAskWins(messages, artifactId, comments) {
  const latest = new Map()
  for (const message of messages) {
    if (message.role !== "user") continue
    const thread = message.artifact?.commentId
    const turn = message.threadAsk
    if (!thread || !turn || message.artifact?.artifactId !== artifactId) continue
    latest.set(thread, turn.working)
  }
  const shown = new Map()
  for (const comment of comments) {
    if (latest.get(comment.commentId) === true) {
      shown.set(comment.commentId, "working")
    }
  }
  return shown
}

export const artifactThreadWorkingReplay = {
  id: "desktop-workspace-artifact-thread-working",
  name: "ArtifactThreadWorking",
  spec: SPEC,
  config: CONFIG,
  sources: ["src/desktop/workspace/model/artifact-thread-asks.ts"],
  defaultSeed: 42,
  init: (tla) => tla,
  step: (prev, next) => ({
    action: actionName(prev, next),
    state: next,
  }),
  observe: observeWith(threadAsksShown),
  expect: (tla) => {
    const endedSet = new Set(tla.ended)
    return {
      working: tla.known.some((id) => !endedSet.has(id)),
    }
  },
  negativeControls: [
    {
      name: "last-ask-overwrites-earlier-working",
      description:
        "Only checks whether the last ask in the thread is working instead of whether any known ask has not ended (breaks CaughtUpShowsTruth).",
      observe: observeWith(brokenLastAskWins),
    },
  ],
}
