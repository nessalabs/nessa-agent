import { isDeepStrictEqual } from "node:util"
import {
  noChanges,
  shownGuide,
  stepChanges,
} from "../../../src/desktop/workspace/model/changes.ts"

const NO_GUIDE = 99

function makeListing(root, version) {
  return {
    state: "ready",
    version: String(version),
    root,
    repository: {
      name: root,
      branch: "main",
      baseRef: "main",
      baseCommit: "0000000",
    },
    files: [],
    totals: { files: 0, additions: 0, deletions: 0 },
    truncated: false,
  }
}

function makeGuideAnswer(root, version) {
  return {
    root,
    version: String(version),
    guide: {
      overview: {
        title: String(version),
        summary: `guide-${root}-${version}`,
        points: [],
        flow: {},
      },
      parts: [],
    },
  }
}

function answerKey(answer) {
  return `${answer.seq}:${answer.root}:${answer.ver}`
}

function findRemovedAnswer(prevAnswers, nextAnswers) {
  const remaining = new Map()
  for (const ans of nextAnswers) {
    const key = answerKey(ans)
    remaining.set(key, (remaining.get(key) ?? 0) + 1)
  }
  for (const ans of prevAnswers) {
    const key = answerKey(ans)
    const count = remaining.get(key) ?? 0
    if (count === 0) return ans
    remaining.set(key, count - 1)
  }
  return null
}

function isEnvOnlyTransition(prev, next) {
  return (
    prev.gissued === next.gissued &&
    isDeepStrictEqual(prev.shown, next.shown) &&
    isDeepStrictEqual(prev.gAns, next.gAns) &&
    isDeepStrictEqual(prev.kept, next.kept) &&
    isDeepStrictEqual(prev.guide, next.guide) &&
    isDeepStrictEqual(prev.latest, next.latest) &&
    prev.before === next.before
  )
}

function stepWith(reducer) {
  return (prev, next, impl) => {
    if (next.gissued > prev.gissued) {
      return {
        action: `read:${next.gissued}`,
        state: reducer(impl, { kind: "read", seq: next.gissued, own: true }),
      }
    }
    if (next.shown.root !== prev.shown.root || next.shown.ver !== prev.shown.ver) {
      return {
        action: `listed:${next.shown.root}@${next.shown.ver}`,
        state: reducer(impl, {
          kind: "listed",
          seq: impl.issued,
          listing: makeListing(next.shown.root, next.shown.ver),
        }),
      }
    }
    if (next.gAns.length < prev.gAns.length) {
      const arrived = findRemovedAnswer(prev.gAns, next.gAns)
      if (!arrived) throw new Error("GuideArrives transition missing removed answer")
      const answer =
        arrived.ver === NO_GUIDE ? null : makeGuideAnswer(arrived.root, arrived.ver)
      return {
        action: `guideRead:${arrived.seq}:${arrived.root}@${arrived.ver}`,
        state: reducer(impl, { kind: "guideRead", seq: arrived.seq, answer }),
      }
    }
    if (isEnvOnlyTransition(prev, next)) {
      return { action: "env", state: impl }
    }
    throw new Error(
      `Unmapped ChangeGuideView transition: ${JSON.stringify({ prev, next })}`,
    )
  }
}

function brokenStepChanges(state, event) {
  if (event.kind === "guideRead") {
    return { ...state, guideApplied: event.seq, guide: event.answer }
  }
  return stepChanges(state, event)
}

export const changeGuideViewReplay = {
  id: "desktop-change-guide-view",
  name: "ChangeGuideView",
  spec: "docs/state/tla/services/desktop/workspace/ChangeGuideView.tla",
  config: "docs/state/tla/services/desktop/workspace/ChangeGuideView.cfg",
  sources: ["src/desktop/workspace/model/changes.ts"],
  defaultSeed: 204302,
  init: () => noChanges,
  step: stepWith(stepChanges),
  observe: (impl) => {
    const shown = shownGuide(impl)
    return {
      guideIssued: impl.guideIssued,
      guideApplied: impl.guideApplied,
      hasGuide: shown !== null,
      guideRoot: shown !== null && impl.guide ? impl.guide.root : null,
      guideVersion: shown !== null ? shown.guide.overview.title : null,
      current: shown !== null ? shown.current : false,
    }
  },
  expect: (tla) => {
    const hasGuide = tla.guide.ver !== NO_GUIDE
    return {
      guideIssued: tla.gissued,
      guideApplied: tla.kept.seq,
      hasGuide,
      guideRoot: hasGuide ? tla.guide.root : null,
      guideVersion: hasGuide ? String(tla.guide.ver) : null,
      current:
        hasGuide && tla.guide.root === tla.shown.root && tla.guide.ver === tla.shown.ver,
    }
  },
  negativeControls: [
    {
      name: "stale-guide-overwrites-latest",
      description:
        "Applies out-of-order guideRead responses without checking guideIssued, breaking GuideNeverOlder.",
      step: stepWith(brokenStepChanges),
    },
  ],
}
