import { isDeepStrictEqual } from "node:util"
import {
  advance,
  firstState,
  frameOn,
} from "../../../src/desktop/widgets/app/model/lifecycle.ts"

const SPEC = "docs/state/tla/services/desktop/workspace/mcp-app-view-lifecycle.tla"
const CONFIG = "docs/state/tla/services/desktop/workspace/mcp-app-view-lifecycle.cfg"

const INIT_PAYLOAD = {
  protocolVersion: "2026-01-26",
  appInfo: { name: "app", version: "1.0.0" },
  appCapabilities: {},
}

const PHASE_NAMES = {
  reading: "Reading",
  proxy: "Proxy",
  loading: "Loading",
  initializing: "Initializing",
  live: "Live",
  ending: "Ending",
  failed: "Failed",
  gone: "Gone",
}

function failureEventFor(kind) {
  if (kind === "reading") return { kind: "read", outcome: "unloadable" }
  if (kind === "proxy") return { kind: "deadline" }
  return { kind: "app-left" }
}

function applyStep(reducer, impl, event, action) {
  const { state, effects } = reducer(impl.state, event)
  const told =
    impl.told || effects.some((effect) => effect.kind === "tell-call")
  return { action, state: { ...impl, state, told } }
}

function stepWith(reducer) {
  return (prev, next, impl) => {
    if (isDeepStrictEqual(prev, next)) return { action: "noop", state: impl }

    if (prev.phase === "Reading" && next.phase === "Proxy") {
      return applyStep(reducer, impl, { kind: "read", outcome: "html" }, "Read")
    }

    if (prev.phase === "Proxy" && next.phase === "Loading") {
      return applyStep(reducer, impl, { kind: "proxy-ready" }, "ProxyReady")
    }

    if (prev.phase === "Loading" && next.phase === "Initializing") {
      return applyStep(
        reducer,
        impl,
        { kind: "initialize", initialize: INIT_PAYLOAD },
        "Initialize",
      )
    }

    if (prev.phase === "Initializing" && next.phase === "Live") {
      return applyStep(reducer, impl, { kind: "initialized" }, "Initialized")
    }

    if (prev.phase === "Live" && next.phase === "Ending") {
      return applyStep(
        reducer,
        impl,
        { kind: "request-teardown", place: next.place },
        "Teardown",
      )
    }

    if (prev.phase === "Ending" && next.phase === "Gone") {
      return applyStep(reducer, impl, { kind: "teardown-answered" }, "Close")
    }

    if (next.phase === "Failed") {
      return applyStep(
        reducer,
        impl,
        failureEventFor(impl.state.kind),
        `Failure:${prev.phase}`,
      )
    }

    if (prev.phase !== "Gone" && next.phase === "Gone") {
      return applyStep(reducer, impl, { kind: "removed" }, `Remove:${prev.phase}`)
    }

    throw new Error(
      `Unmapped AppMount transition: ${JSON.stringify({ prev, next })}`,
    )
  }
}

function brokenTellsEarlyOnInitialize(state, event) {
  if (event.kind === "initialize" && state.kind === "loading") {
    return {
      state: { kind: "initializing", initialize: event.initialize },
      effects: [
        { kind: "answer-initialize" },
        { kind: "tell-call" },
        { kind: "deadline", for: "initialize" },
      ],
    }
  }
  return advance(state, event)
}

export const mcpAppViewLifecycleReplay = {
  id: "desktop-workspace-mcp-app-view-lifecycle",
  name: "AppMount",
  spec: SPEC,
  config: CONFIG,
  sources: ["src/desktop/widgets/app/model/lifecycle.ts"],
  defaultSeed: 42,
  init: (tla) => ({
    state: firstState,
    place: tla.place,
    told: false,
  }),
  step: stepWith(advance),
  observe: (impl) => ({
    phase: PHASE_NAMES[impl.state.kind],
    place: impl.place,
    released:
      !frameOn(impl.state) &&
      (impl.state.kind === "failed" || impl.state.kind === "gone"),
    told: impl.told,
  }),
  expect: (tla) => ({
    phase: tla.phase,
    place: tla.place,
    released: tla.released,
    told: tla.told,
  }),
  negativeControls: [
    {
      name: "tells-call-on-initialize",
      description:
        "Emits tell-call when ui/initialize arrives instead of waiting for initialized (breaks NoEarlyTell).",
      step: stepWith(brokenTellsEarlyOnInitialize),
    },
  ],
}
