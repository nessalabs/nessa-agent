import { isDeepStrictEqual } from "node:util"
import {
  closedSlot,
  stepSlot,
} from "../../../src/desktop/issues/model/provider-slot.ts"

const SPEC = "docs/state/tla/services/desktop/workspace/ProviderSlotView.tla"
const CONFIG = "docs/state/tla/services/desktop/workspace/ProviderSlotView.cfg"

const STATE_NAMES = {
  closed: "Closed",
  loading: "Loading",
  shown: "Shown",
  plain: "Plain",
  failed: "Failed",
}

function stepWith(reducer) {
  return (prev, next, impl) => {
    if (isDeepStrictEqual(prev, next)) return { action: "noop", state: impl }

    if (next.version > prev.version) {
      return { action: `ProviderChange:${next.version}`, state: impl }
    }

    if (next.fence > prev.fence) {
      return { action: `Fence:${next.fence}`, state: impl }
    }

    if (next.answers.length > prev.answers.length) {
      return { action: "Answer", state: impl }
    }

    if (!isDeepStrictEqual(prev.told, next.told)) {
      const machine = reducer(impl.machine, {
        kind: "told",
        told: { version: next.told.ver, fence: next.told.fence },
      })
      return {
        action: `Tell:v${next.told.ver}@f${next.told.fence}`,
        state: { machine },
      }
    }

    if (prev.slot.state === "Closed" && next.slot.state === "Loading") {
      const machine = reducer(impl.machine, {
        kind: "open",
        told: { version: next.told.ver, fence: next.told.fence },
      })
      return { action: "Open", state: { machine } }
    }

    if (prev.slot.state !== "Closed" && next.slot.state === "Closed") {
      const machine = reducer(impl.machine, { kind: "close" })
      return { action: "Close", state: { machine } }
    }

    if (next.answers.length < prev.answers.length) {
      const delivered = prev.answers.find(
        (entry) => !next.answers.some((left) => isDeepStrictEqual(left, entry)),
      )
      const machine = reducer(impl.machine, {
        kind: "answer",
        request: delivered.req,
        answer: {
          issueVersion: delivered.ver,
          sourceVersion: delivered.fence,
          ...(delivered.page === "none" ? {} : { page: "page" }),
        },
      })
      return {
        action: `Deliver:r${delivered.req}:v${delivered.ver}@f${delivered.fence}`,
        state: { machine },
      }
    }

    throw new Error(
      `Unmapped ProviderSlotView transition: ${JSON.stringify({ prev, next })}`,
    )
  }
}

function brokenStepIgnoresRequestAndFence(machine, event) {
  if (event.kind === "answer" && machine.view.state === "loading") {
    const version = event.answer.issueVersion
    const page = event.answer.page
    return {
      ...machine,
      view:
        page === undefined
          ? {
              state: "plain",
              request: event.request,
              fence: event.answer.sourceVersion,
              version,
            }
          : {
              state: "shown",
              request: event.request,
              fence: event.answer.sourceVersion,
              version,
              page,
            },
    }
  }
  return stepSlot(machine, event)
}

export const providerSlotViewReplay = {
  id: "desktop-workspace-provider-slot-view",
  name: "ProviderSlotView",
  spec: SPEC,
  config: CONFIG,
  sources: ["src/desktop/issues/model/provider-slot.ts"],
  defaultSeed: 42,
  init: () => ({ machine: closedSlot }),
  step: stepWith(stepSlot),
  observe: (impl) => {
    const { view, requests } = impl.machine
    return {
      state: STATE_NAMES[view.state],
      req: view.state === "closed" ? 0 : view.request,
      ver: view.state === "closed" ? 0 : view.version,
      fence: view.state === "closed" ? 0 : view.fence,
      seq: requests,
    }
  },
  expect: (tla) => ({
    state: tla.slot.state,
    req: tla.slot.req,
    ver: tla.slot.ver,
    fence: tla.slot.fence,
    seq: tla.seq,
  }),
  negativeControls: [
    {
      name: "answer-ignores-request-and-fence",
      description:
        "Applies any delivered answer while loading regardless of request number or fence (breaks PaintedIsTold and PaintedMatchesOffer).",
      step: stepWith(brokenStepIgnoresRequestAndFence),
    },
  ],
}
