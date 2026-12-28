import { isDeepStrictEqual } from "node:util"
import {
  changesArrived,
  detailOpened,
  detailRead,
  emptyCopy,
  feedDown,
  feedLive,
  following,
  moveSent,
  moveSettled,
  startArrived,
} from "../../../src/desktop/issues/model/issue-copy.ts"

const SPEC = "docs/state/tla/services/desktop/workspace/IssuesMoves.tla"
const CONFIG = "docs/state/tla/services/desktop/workspace/IssuesMoves.cfg"

function atIssue(fn, issue) {
  return Array.isArray(fn) ? fn[issue - 1] : fn[String(issue)]
}

function makeCard(issueId, version) {
  return {
    issueId,
    changeSeq: version,
    version,
    status: "todo",
  }
}

function initCopy() {
  let copy = emptyCopy()
  copy = following(copy)
  copy = startArrived(copy, {
    feed: copy.feed,
    issues: [makeCard("1", 1), makeCard("2", 1)],
  })
  copy = feedLive(copy, { feed: copy.feed })
  copy = detailOpened(copy, "1")
  copy = detailRead(copy, {
    feed: copy.feed,
    card: makeCard("1", 1),
    data: { version: 1 },
  })
  return copy
}

function stepWith(ops) {
  return (prev, next, impl) => {
    if (isDeepStrictEqual(prev, next)) return { action: "noop", state: impl }

    if (prev.phase === "Live" && next.phase === "Down") {
      const down = ops.feedDown(impl.copy, { feed: impl.copy.feed })
      const copy = [...impl.reqIds].reduce(
        (held, [issue, requestId]) =>
          ops.moveSettled(held, { issueId: String(issue), requestId }),
        down,
      )
      return {
        action: "Drop",
        state: { ...impl, copy, reqIds: new Map() },
      }
    }

    if (next.overlay.length > prev.overlay.length) {
      const moved = next.overlay.find((id) => !prev.overlay.includes(id))
      const nextReq = impl.nextReq + 1
      const reqId = `move-${moved}-${nextReq}`
      const copy = ops.moveSent(impl.copy, {
        issueId: String(moved),
        requestId: reqId,
        to: "review",
      })
      const reqIds = new Map(impl.reqIds)
      reqIds.set(moved, reqId)
      return {
        action: `Move:${moved}`,
        state: { ...impl, copy, nextReq, reqIds },
      }
    }

    if (next.reqs.length < prev.reqs.length) {
      const settled = prev.reqs.find(
        (entry) => !next.reqs.some((left) => isDeepStrictEqual(left, entry)),
      )
      const reqId = impl.reqIds.get(settled.i)
      const reqIds = new Map(impl.reqIds)
      reqIds.delete(settled.i)
      const copy = ops.moveSettled(impl.copy, {
        issueId: String(settled.i),
        requestId: reqId,
        ...(settled.st === "ok" ? { issue: makeCard(String(settled.i), settled.v) } : {}),
      })
      return {
        action: `Answer:${settled.i}:${settled.st}`,
        state: { ...impl, copy, reqIds },
      }
    }

    if (!isDeepStrictEqual(prev.reqs, next.reqs)) {
      return { action: "Serve", state: impl }
    }

    if (!isDeepStrictEqual(prev.ver, next.ver)) {
      return { action: "Change", state: impl }
    }

    if (
      atIssue(next.held, 1) !== atIssue(prev.held, 1) ||
      atIssue(next.held, 2) !== atIssue(prev.held, 2) ||
      (next.detail === prev.detail && next.dreads.length > prev.dreads.length)
    ) {
      const version = atIssue(next.ver, 1)
      const copy = ops.changesArrived(impl.copy, {
        feed: impl.copy.feed,
        issues: [makeCard("1", version)],
      })
      return {
        action: `Frame:1@${version}`,
        state: { ...impl, copy },
      }
    }

    if (next.detail !== prev.detail || !isDeepStrictEqual(prev.dreads, next.dreads)) {
      const dropped = prev.dreads.find((s) => !next.dreads.includes(s))
      const readVer = dropped ?? next.detail
      const copy = ops.detailRead(impl.copy, {
        feed: impl.copy.feed,
        card: makeCard("1", readVer),
        data: { version: readVer },
      })
      return {
        action: `PeekAnswer:${readVer}`,
        state: { ...impl, copy },
      }
    }

    throw new Error(`Unmapped IssuesMoves transition: ${JSON.stringify({ prev, next })}`)
  }
}

function brokenMoveSettledOverwritesNewer(copy, answer) {
  const waiting = Object.hasOwn(copy.pending, answer.issueId)
    ? copy.pending[answer.issueId]
    : undefined
  if (waiting?.requestId !== answer.requestId) return copy
  if (!answer.issue) return copy
  return {
    ...copy,
    held: { ...copy.held, [answer.issue.issueId]: answer.issue },
  }
}

export const issuesMovesReplay = {
  id: "desktop-workspace-issues-moves",
  name: "IssuesMoves",
  spec: SPEC,
  config: CONFIG,
  sources: ["src/desktop/issues/model/issue-copy.ts"],
  defaultSeed: 42,
  init: () => ({
    copy: initCopy(),
    nextReq: 0,
    reqIds: new Map(),
  }),
  step: stepWith({
    feedDown,
    changesArrived,
    moveSent,
    moveSettled,
    detailRead,
  }),
  observe: (impl) => ({
    phase: impl.copy.phase === "live" ? "Live" : "Down",
    held: {
      1: impl.copy.held["1"]?.changeSeq ?? 0,
      2: impl.copy.held["2"]?.changeSeq ?? 0,
    },
    overlay: Object.keys(impl.copy.pending)
      .map((id) => Number.parseInt(id, 10))
      .sort((a, b) => a - b),
    detail: impl.copy.details["1"]?.changeSeq ?? 0,
  }),
  expect: (tla) => ({
    phase: tla.phase,
    held: {
      1: Math.max(atIssue(tla.held, 1), tla.detail),
      2: atIssue(tla.held, 2),
    },
    overlay: [...tla.overlay].sort((a, b) => a - b),
    detail: tla.detail,
  }),
  negativeControls: [
    {
      name: "move-answer-overwrites-newer-held",
      description:
        "Replaces held card unconditionally on move settlement and leaves pending overlays uncleared (breaks NeverBackwards and OverlayHasRequest).",
      step: stepWith({
        feedDown,
        changesArrived,
        moveSent,
        moveSettled: brokenMoveSettledOverwritesNewer,
        detailRead,
      }),
    },
  ],
}
