import { isDeepStrictEqual } from "node:util"
import {
  closedSheet,
  githubSheetOwesAsk,
  stepGithubSheet,
} from "../../../src/desktop/issues/model/github-sheet.ts"

const SPEC = "docs/state/tla/services/desktop/workspace/GithubSheet.tla"
const CONFIG = "docs/state/tla/services/desktop/workspace/GithubSheet.cfg"
const TARGET = { project: "p1", issueId: "i1" }

function makeRead(readAt) {
  return {
    issueId: TARGET.issueId,
    readAt,
    fresh: true,
    pullRequests: [],
    issues: [],
    truncated: false,
  }
}

function tlaPhase(phase) {
  if (phase === "fresh" || phase === "stale") return "shown"
  if (phase === "rateLimited") return "failed"
  return phase
}

function stepWith(reducer) {
  return (prev, next, impl) => {
    if (isDeepStrictEqual(prev, next)) return { action: "noop", state: impl }

    if (next.srvAt > prev.srvAt) {
      return { action: `GatewayReads:${next.srvAt}`, state: impl }
    }

    if (prev.srvHas && !next.srvHas) {
      return { action: "GatewayDrops", state: impl }
    }

    if (
      next.asks.length < prev.asks.length &&
      next.replies.length > prev.replies.length
    ) {
      return { action: "Answer", state: impl }
    }

    if (!prev.win.open && next.win.open) {
      const opened = reducer(impl.sheet, { kind: "opened", target: TARGET })
      const sheet = reducer(opened, { kind: "asked", seq: next.win.seq })
      return { action: `Open:${next.win.seq}`, state: { sheet } }
    }

    if (prev.win.open && !next.win.open) {
      const sheet = reducer(impl.sheet, { kind: "closed" })
      return { action: "Close", state: { sheet } }
    }

    if (prev.notice && !next.notice && next.win.open) {
      const changed = reducer(impl.sheet, { kind: "changed", target: TARGET })
      const sheet = githubSheetOwesAsk(changed)
        ? reducer(changed, { kind: "asked", seq: next.win.seq })
        : changed
      return { action: "Notice", state: { sheet } }
    }

    if (
      prev.win.open &&
      next.win.open &&
      prev.win.again &&
      !next.win.again &&
      !prev.win.inflight &&
      next.win.inflight
    ) {
      const sheet = reducer(impl.sheet, { kind: "asked", seq: next.win.seq })
      return { action: `Again:${next.win.seq}`, state: { sheet } }
    }

    if (prev.win.open && next.win.open && next.win.seq > prev.win.seq) {
      const sheet = reducer(impl.sheet, { kind: "asked", seq: next.win.seq })
      return { action: `Refresh:${next.win.seq}`, state: { sheet } }
    }

    if (next.replies.length < prev.replies.length) {
      const reply = prev.replies.find(
        (entry) => !next.replies.some((left) => isDeepStrictEqual(left, entry)),
      )
      const sheet =
        reply.kind === "read"
          ? reducer(impl.sheet, {
              kind: "answered",
              seq: reply.seq,
              read: makeRead(reply.at),
            })
          : reducer(impl.sheet, {
              kind: "refused",
              seq: reply.seq,
              code:
                reply.kind === "refused"
                  ? "issue_source_unauthorized"
                  : "issue_source_unreachable",
            })
      return {
        action: `Receive:${reply.kind}@${reply.seq}`,
        state: { sheet },
      }
    }

    throw new Error(
      `Unmapped GithubSheet transition: ${JSON.stringify({ prev, next })}`,
    )
  }
}

function brokenRefusedKeepsData(sheet, event) {
  if (
    event.kind === "refused" &&
    sheet.target !== null &&
    event.seq === sheet.seq &&
    sheet.inflight &&
    event.code === "issue_source_unauthorized"
  ) {
    return {
      ...sheet,
      inflight: false,
      refusal: event.code,
      phase: "refused",
    }
  }
  return stepGithubSheet(sheet, event)
}

export const githubSheetReplay = {
  id: "desktop-workspace-github-sheet",
  name: "GithubSheet",
  spec: SPEC,
  config: CONFIG,
  sources: ["src/desktop/issues/model/github-sheet.ts"],
  defaultSeed: 42,
  init: () => ({ sheet: closedSheet }),
  step: stepWith(stepGithubSheet),
  observe: (impl) => ({
    open: impl.sheet.target !== null,
    phase: tlaPhase(impl.sheet.phase),
    has: impl.sheet.read !== null,
    at: impl.sheet.read?.readAt ?? 0,
    seq: impl.sheet.seq,
    inflight: impl.sheet.inflight,
    again: impl.sheet.again,
  }),
  expect: (tla) => ({
    open: tla.win.open,
    phase: tla.win.phase,
    has: tla.win.has,
    at: tla.win.at,
    seq: tla.win.seq,
    inflight: tla.win.inflight,
    again: tla.win.again,
  }),
  negativeControls: [
    {
      name: "refused-keeps-stale-data",
      description:
        "Leaves sheet.read intact when an authorization refusal arrives (breaks RefusalHasNoData).",
      step: stepWith(brokenRefusedKeepsData),
    },
  ],
}
