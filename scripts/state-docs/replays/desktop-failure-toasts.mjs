import { readFileSync } from "node:fs"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { isDeepStrictEqual } from "node:util"
import {
  initialToasts,
  SHOWN_MS,
  toastsReducer,
} from "../../../src/desktop/toasts/model/toasts.ts"

const SPEC = "docs/state/tla/services/desktop/DesktopFailureToasts.tla"
const CONFIG = "docs/state/tla/services/desktop/DesktopFailureToasts.cfg"

function readNumericConstant(name) {
  const root = resolve(dirname(fileURLToPath(import.meta.url)), "../../..")
  const text = readFileSync(join(root, CONFIG), "utf8")
  const match = text.match(new RegExp(`\\b${name}\\s*=\\s*(\\d+)\\b`))
  if (!match) {
    throw new Error(`Could not find ${name} constant in ${CONFIG}`)
  }
  return Number.parseInt(match[1], 10)
}

const KEPT_CFG = readNumericConstant("Kept")
const SHOWN_CFG = readNumericConstant("Shown")
const TICK_MS = SHOWN_MS / SHOWN_CFG

function timerKey(timer) {
  return `${timer.key}:${timer.version}:${timer.in}`
}

function isTickTransition(prev, next) {
  if (prev.toasts.length !== next.toasts.length) return false
  if (prev.raised !== next.raised || prev.holds.length !== next.holds.length) return false
  const toastProgressed = prev.toasts.some(
    (toast, index) =>
      next.toasts[index].key === toast.key &&
      (next.toasts[index].left !== toast.left || next.toasts[index].ran !== toast.ran),
  )
  const hadPendingTimer = prev.timers.some((timer) => timer.in > 0)
  const expectedTimers = new Set(
    prev.timers.map((timer) =>
      timerKey({ ...timer, in: Math.max(0, timer.in - 1) }),
    ),
  )
  const nextTimerKeys = new Set(next.timers.map(timerKey))
  const timersDecremented =
    hadPendingTimer &&
    expectedTimers.size === nextTimerKeys.size &&
    [...expectedTimers].every((entry) => nextTimerKeys.has(entry))
  return toastProgressed || timersDecremented
}

function firedTimer(prev, next) {
  return prev.timers.find(
    (timer) =>
      timer.in === 0 && !next.timers.some((left) => isDeepStrictEqual(left, timer)),
  )
}

function stepWith(reducer) {
  return (prev, next, impl) => {
    if (isDeepStrictEqual(prev, next)) return { action: "noop", state: impl }

    if (next.raised > prev.raised) {
      const front = next.toasts[next.toasts.length - 1]
      let state = reducer(impl.state, {
        type: "raised",
        failure: { key: front.key, title: front.key },
        at: impl.now,
      })
      // Align DesktopFailureToasts.cfg Kept=2 capacity with the reducer's KEPT=5 constant.
      while (state.toasts.length > KEPT_CFG) {
        state = reducer(state, { type: "closed", id: state.toasts[0].id })
      }
      const raisedToast = state.toasts.find((toast) => toast.key === front.key)
      const versions = new Map(impl.versions)
      if (raisedToast) {
        versions.set(`${front.key}:${next.raised}`, {
          id: raisedToast.id,
          version: raisedToast.version,
        })
      }
      return { action: `Raise:${front.key}`, state: { ...impl, state, versions } }
    }

    if (next.holds.length > prev.holds.length) {
      const reason = next.holds.find((entry) => !prev.holds.includes(entry))
      const state = reducer(impl.state, { type: "held", reason, at: impl.now })
      return { action: `Hold:${reason}`, state: { ...impl, state } }
    }

    if (next.holds.length < prev.holds.length) {
      const reason = prev.holds.find((entry) => !next.holds.includes(entry))
      const state = reducer(impl.state, { type: "released", reason, at: impl.now })
      return { action: `Release:${reason}`, state: { ...impl, state } }
    }

    if (isTickTransition(prev, next)) {
      return { action: "Tick", state: { ...impl, now: impl.now + TICK_MS } }
    }

    const fired = firedTimer(prev, next)
    if (fired) {
      const ref = impl.versions.get(`${fired.key}:${fired.version}`)
      const state = ref
        ? reducer(impl.state, {
            type: "expired",
            id: ref.id,
            version: ref.version,
            at: impl.now,
          })
        : impl.state
      return { action: `Fire:${fired.key}@${fired.version}`, state: { ...impl, state } }
    }

    if (next.toasts.length < prev.toasts.length) {
      const removed = prev.toasts.find(
        (toast) => !next.toasts.some((left) => left.key === toast.key),
      )
      const target = impl.state.toasts.find((toast) => toast.key === removed.key)
      const state = target
        ? reducer(impl.state, { type: "closed", id: target.id })
        : impl.state
      return { action: `Close:${removed.key}`, state: { ...impl, state } }
    }

    throw new Error(
      `Unmapped DesktopFailureToasts transition: ${JSON.stringify({ prev, next })}`,
    )
  }
}

function brokenExpireIgnoresVersion(state, event) {
  if (event.type === "expired") {
    const toast = state.toasts.find((each) => each.id === event.id)
    if (!toast) return state
    return { ...state, toasts: state.toasts.filter((each) => each !== toast) }
  }
  return toastsReducer(state, event)
}

export const desktopFailureToastsReplay = {
  id: "desktop-failure-toasts",
  name: "DesktopFailureToasts",
  spec: SPEC,
  config: CONFIG,
  sources: ["src/desktop/toasts/model/toasts.ts"],
  defaultSeed: 42,
  init: () => ({
    state: initialToasts,
    now: 0,
    versions: new Map(),
  }),
  step: stepWith(toastsReducer),
  observe: (impl) => ({
    toasts: impl.state.toasts.map((toast) => ({
      key: toast.key,
      running: toast.since !== null,
      left:
        toast.since === null
          ? Math.round(toast.leftMs / TICK_MS)
          : Math.max(0, Math.round((toast.leftMs - (impl.now - toast.since)) / TICK_MS)),
    })),
    holds: [...impl.state.holds].sort(),
  }),
  expect: (tla) => ({
    toasts: tla.toasts.map((toast) => ({
      key: toast.key,
      running: toast.running,
      left: toast.left,
    })),
    holds: [...tla.holds].sort(),
  }),
  negativeControls: [
    {
      name: "expire-ignores-version-and-hold",
      description:
        "Closes any toast matching id on expiry regardless of version or active hold (breaks NeverEarly and HeldStandsStill).",
      step: stepWith(brokenExpireIgnoresVersion),
    },
  ],
}
