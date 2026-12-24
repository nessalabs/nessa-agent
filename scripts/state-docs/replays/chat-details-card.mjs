import { isDeepStrictEqual } from "node:util"
import {
  noChatDetails,
  stepChatDetails,
  workspaceKeysSuspended,
} from "../../../src/desktop/workspace/model/chat-details.ts"

const PANE_NUMBERS = new Map([
  ["p1", 1],
  ["p2", 2],
])

const PANE_NAMES = new Map([
  [1, "p1"],
  [2, "p2"],
])

const LATE_CHAT = "LateChat"

function paneNumber(name) {
  const num = PANE_NUMBERS.get(name)
  if (num === undefined) throw new Error(`Unknown pane ${name}`)
  return num
}

function paneName(num) {
  const name = PANE_NAMES.get(num)
  if (name === undefined) throw new Error(`Unknown pane number ${num}`)
  return name
}

function shownCardOf(cardMap) {
  for (const [pane, status] of Object.entries(cardMap)) {
    if (status === "opening" || status === "open") return pane
  }
  return null
}

function isSettleTransition(prevCard, nextCard) {
  for (const [pane, prevStatus] of Object.entries(prevCard)) {
    const nextStatus = Object.hasOwn(nextCard, pane) ? nextCard[pane] : undefined
    if (prevStatus === nextStatus) continue
    const valid =
      (prevStatus === "opening" && nextStatus === "open") ||
      (prevStatus === "closing" && nextStatus === "closed")
    if (!valid) return false
  }
  return true
}

function isExpectedNoop(prev, next) {
  return (
    isDeepStrictEqual(prev.alive, next.alive) &&
    isDeepStrictEqual(prev.views, next.views) &&
    prev.sideChat === next.sideChat &&
    prev.mode === next.mode &&
    prev.hidden === next.hidden &&
    prev.chosen === next.chosen &&
    prev.ranInView === next.ranInView &&
    prev.lost === next.lost &&
    prev.stale === next.stale &&
    isSettleTransition(prev.card, next.card)
  )
}

const HELD_IMAGE = {
  kind: "held",
  name: "PNG image, 1 KB",
  fileName: "image.png",
  image: { digest: `sha256:${"ab".repeat(32)}`, mimeType: "image/png", size: 1024 },
}

function viewRequest(view) {
  if (view.kind === "artifact")
    return { kind: "artifact", sessionId: view.session, artifactId: "a1" }
  if (view.kind === "image")
    return { kind: "image", sessionId: view.session, image: HELD_IMAGE }
  return { kind: view.kind, sessionId: view.session }
}

function stepWith(reducer) {
  return (prev, next, impl) => {
    const panes = next.alive.map(paneNumber)
    if (next.alive.length < prev.alive.length) {
      const left = prev.alive.filter((session) => !next.alive.includes(session))
      return { action: "keep", state: reducer(impl, { kind: "keep", panes, left }) }
    }
    if (prev.late !== next.late) {
      const left = next.late === "gone" ? [LATE_CHAT] : []
      return {
        action: `lateChat:${next.late}`,
        state: reducer(impl, { kind: "keep", panes, left }),
      }
    }
    if (prev.views.length === 0 && next.views.length > 0) {
      const view = next.views[0]
      return {
        action: `openView:${view.kind}:${view.session}`,
        state: reducer(impl, { kind: "openView", view: viewRequest(view) }),
      }
    }
    if (prev.views.length > 0 && next.views.length === 0) {
      return {
        action: "closeView",
        state: reducer(impl, { kind: "closeView" }),
      }
    }
    if (prev.views.length > 0 && next.views.length > 0) {
      const prevView = prev.views[0]
      const nextView = next.views[0]
      const openFromSideChat =
        prev.sideChat &&
        !next.sideChat &&
        nextView.kind === "decisions" &&
        (prevView.kind !== "decisions" ||
          prev.mode !== "overview" ||
          prev.hidden ||
          prev.chosen !== "unset")
      if (
        openFromSideChat ||
        prevView.kind !== nextView.kind ||
        prevView.session !== nextView.session
      ) {
        return {
          action: `openFromSideChat:${nextView.session}`,
          state: reducer(impl, { kind: "openView", view: viewRequest(nextView) }),
        }
      }
      if (prev.sideChat !== next.sideChat) {
        return {
          action: `setSideChat:${next.sideChat}`,
          state: reducer(impl, { kind: "setSideChat", shown: next.sideChat }),
        }
      }
      if (prev.mode !== next.mode) {
        return {
          action: `setChangesMode:${next.mode}`,
          state: reducer(impl, { kind: "setChangesMode", mode: next.mode }),
        }
      }
      if (prev.hidden !== next.hidden) {
        return {
          action: `setSidebarHidden:${next.hidden}`,
          state: reducer(impl, { kind: "setSidebarHidden", hidden: next.hidden }),
        }
      }
      if (isExpectedNoop(prev, next)) {
        return { action: "noop", state: impl }
      }
      throw new Error(
        `Unmapped ChatDetailsCard transition with view open: ${JSON.stringify({ prev, next })}`,
      )
    }
    const prevShown = shownCardOf(prev.card)
    const nextShown = shownCardOf(next.card)
    if (prevShown !== nextShown) {
      if (nextShown !== null) {
        const cardStatus = Object.hasOwn(next.card, nextShown)
          ? next.card[nextShown]
          : "closed"
        return {
          action: `toggleCard:${nextShown}`,
          state: reducer(impl, {
            kind: "toggleCard",
            pane: paneNumber(nextShown),
            instant: cardStatus === "open",
          }),
        }
      }
      return {
        action: `toggleCardClose:${prevShown}`,
        state: reducer(impl, {
          kind: "toggleCard",
          pane: paneNumber(prevShown),
          instant: false,
        }),
      }
    }
    if (isExpectedNoop(prev, next)) {
      return { action: "noop", state: impl }
    }
    throw new Error(
      `Unmapped ChatDetailsCard transition: ${JSON.stringify({ prev, next })}`,
    )
  }
}

function brokenKeepCard(state, event) {
  if (event.kind === "keep") {
    return state
  }
  return stepChatDetails(state, event)
}

export const chatDetailsCardReplay = {
  id: "desktop-chat-details-card",
  name: "ChatDetailsCard",
  spec: "docs/state/tla/services/desktop/workspace/ChatDetailsCard.tla",
  config: "docs/state/tla/services/desktop/workspace/ChatDetailsCard.cfg",
  sources: ["src/desktop/workspace/model/chat-details.ts"],
  defaultSeed: 204301,
  init: () => noChatDetails,
  step: stepWith(stepChatDetails),
  observe: (impl) => ({
    shownCard: impl.card ? paneName(impl.card.pane) : null,
    view: impl.view ? { kind: impl.view.kind, session: impl.view.sessionId } : null,
    keysSuspended: workspaceKeysSuspended(impl),
    sideChat: impl.view ? impl.view.sideChat : false,
    mode: impl.view?.kind === "changes" ? impl.view.mode : "overview",
    hidden: impl.view ? impl.view.sidebarHidden : false,
    chosen: impl.view?.kind === "changes" ? impl.view.chosen : "unset",
  }),
  expect: (tla) => ({
    shownCard: shownCardOf(tla.card),
    view:
      tla.views.length > 0
        ? { kind: tla.views[0].kind, session: tla.views[0].session }
        : null,
    keysSuspended: tla.views.length > 0,
    sideChat: tla.sideChat,
    mode: tla.mode,
    hidden: tla.hidden,
    chosen: tla.chosen,
  }),
  negativeControls: [
    {
      name: "keep-ignores-closed-pane",
      description:
        "Ignores keep events when a pane or session leaves, leaving stale cards or views behind (breaks ViewHasSession).",
      step: stepWith(brokenKeepCard),
    },
  ],
}
