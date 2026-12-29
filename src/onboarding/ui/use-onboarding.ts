import * as React from "react"
import type { ShortcutsDocument } from "@nessa/client/internal"
import defaults from "../../../protocol/defaults/shortcuts.v1.json"
import { host, loadShortcuts, matchesAccelerator, onSummoned } from "../../host"
import { hostLinger, type LingerSource } from "../adapters/linger"
import type { LingerView } from "../model/linger"
import { nativeGatewayStartup } from "../../startup/adapters/gateway-startup"
import {
  createGatewayStartupMonitor,
  type GatewayStartupStatus,
} from "../../startup/application/gateway-startup"
import { playCue } from "./sound"
import { listenForDismiss } from "./dismiss-shortcut"
import { createReadinessCheck } from "../application/readiness-check"
import type { ShortcutPlatform } from "../model/shortcut-display"
import type { AgentReadinessSource } from "../application/ports"
import { summonAccelerator } from "../model/summon-accelerator"
import {
  beginOnboarding,
  canGoBack,
  clearReadiness,
  chooseAgent,
  completeOnboarding,
  confirmAgent,
  dismissOnboarding,
  goBack,
  isOnboarding,
  pressSummon,
  recordLinger,
  recordReadiness,
  recordReadinessFailure,
  showLinger,
  startAgentChoice,
  type AgentId,
  type OnboardingState,
} from "../model/onboarding"

const bundledDefaults = defaults as ShortcutsDocument

function shortcutPlatform(): ShortcutPlatform {
  if (host.kind === "macos") return "apple"
  if (host.kind === "linux") return "linux"
  const agent =
    typeof navigator === "undefined"
      ? ""
      : `${navigator.userAgent} ${navigator.platform ?? ""}`
  if (/mac|iphone|ipad|ipod/i.test(agent)) return "apple"
  if (/linux|x11|cros/i.test(agent)) return "linux"
  return "windows"
}

export interface Onboarding {
  state: OnboardingState
  active: boolean
  accelerator?: string
  platform: ShortcutPlatform
  gatewayStartup: GatewayStartupStatus
  begin: () => void
  choose: (id: AgentId) => void
  confirm: () => void
  finish: () => void
  dismiss: () => void
  canGoBack: boolean
  back: () => void
  recheck: () => void
  retryGatewayStartup: () => void
  checking: boolean
  lingerPending: boolean
  acceptLinger: () => void
}

export function useOnboarding(
  agents: AgentReadinessSource,
  initial?: OnboardingState,
  linger: LingerSource = hostLinger,
): Onboarding {
  const [state, setState] = React.useState<OnboardingState>(
    () => initial ?? beginOnboarding(),
  )
  const [shortcuts, setShortcuts] = React.useState<ShortcutsDocument>(bundledDefaults)

  React.useEffect(() => {
    let cancelled = false
    void loadShortcuts().then((loaded) => {
      if (!cancelled && loaded) setShortcuts(loaded)
    })
    return () => {
      cancelled = true
    }
  }, [])

  const [checking, setChecking] = React.useState(false)
  const readiness = React.useMemo(
    () =>
      createReadinessCheck(
        agents,
        (answer) =>
          setState((current) =>
            answer.ok
              ? recordReadiness(current, answer.agents)
              : recordReadinessFailure(current, answer.reason),
          ),
        setChecking,
      ),
    [agents],
  )
  const ask = React.useCallback(() => {
    void readiness.check()
  }, [readiness])
  const [gatewayStartupState, setGatewayStartupState] =
    React.useState<GatewayStartupStatus>({
      revision: -1,
      state: "starting",
      step: "preparing",
    })
  const startup = React.useMemo(
    () =>
      createGatewayStartupMonitor(nativeGatewayStartup, (next) => {
        setGatewayStartupState(next)
        if (next.state === "ready") {
          readiness.abandon()
          setState(clearReadiness)
          void readiness.check()
          return
        }
        if (next.state === "unmanaged") {
          void readiness.check()
          return
        }
        readiness.abandon()
        setState(clearReadiness)
      }),
    [readiness],
  )

  React.useEffect(() => {
    startup.start()
    return () => {
      startup.stop()
      readiness.abandon()
    }
  }, [readiness, startup])

  const lingerBusy = React.useRef(false)
  const leavingSummon = React.useRef(false)
  const summonVisit = React.useRef(0)
  const [lingerPending, setLingerPending] = React.useState(false)
  const recheck = React.useCallback(() => {
    if (
      gatewayStartupState.state === "ready" ||
      gatewayStartupState.state === "unmanaged"
    ) {
      ask()
    }
  }, [ask, gatewayStartupState.state])
  const retryStartup = React.useCallback(() => {
    void startup.retry().catch(() => undefined)
  }, [startup])

  const picking = state.step === "agent"
  React.useEffect(() => {
    if (!picking || gatewayStartupState.state !== "unmanaged") return
    ask()
  }, [picking, ask, gatewayStartupState.state])

  const keys = summonAccelerator(shortcuts)
  const platform = shortcutPlatform()

  const active = isOnboarding(state)
  React.useEffect(
    () => listenForDismiss(window, active, () => setState(dismissOnboarding)),
    [active],
  )

  const practising = state.step === "summon"
  const showing = state.step === "summon" && state.summon === "shown"
  React.useEffect(() => {
    if (!practising || !keys || host.kind !== "browser") return
    function onKeyDown(event: KeyboardEvent) {
      if (event.repeat || !matchesAccelerator(event, keys)) return
      event.preventDefault()
      const reported = !showing
      playCue(reported ? "summon" : "dismiss")
      setState((current) => pressSummon(current, reported))
    }
    window.addEventListener("keydown", onKeyDown)
    return () => window.removeEventListener("keydown", onKeyDown)
  }, [practising, keys, showing])

  React.useEffect(() => {
    if (!practising) return
    let stop: (() => void) | undefined
    let cancelled = false
    void onSummoned((reported) => {
      playCue(reported ? "summon" : "dismiss")
      setState((current) => pressSummon(current, reported))
    }).then((unlisten) => {
      if (cancelled) unlisten()
      else stop = unlisten
    })
    return () => {
      cancelled = true
      stop?.()
    }
  }, [practising])

  const applyLinger = React.useCallback(
    (view: LingerView | undefined) => {
      const settle = (next: LingerView) => {
        lingerBusy.current = false
        setLingerPending(false)
        setState((current) => recordLinger(current, next))
      }
      if (view) {
        settle(view)
        return
      }
      void linger.status().then(
        (fresh) => {
          settle(fresh ?? { shown: "failed" })
        },
        () => {
          settle({ shown: "failed" })
        },
      )
    },
    [linger],
  )

  return {
    state,
    active,
    accelerator: keys,
    platform,
    gatewayStartup: gatewayStartupState,
    begin: React.useCallback(() => {
      playCue("advance")
      setState(startAgentChoice)
    }, []),
    choose: React.useCallback((id: AgentId) => {
      playCue("choose")
      setState((current) => chooseAgent(current, id))
    }, []),
    confirm: React.useCallback(() => {
      playCue("advance")
      summonVisit.current += 1
      leavingSummon.current = false
      setState(confirmAgent)
    }, []),
    finish: React.useCallback(() => {
      if (state.step === "linger") {
        playCue("celebrate")
        setState(completeOnboarding)
        return
      }
      if (state.step !== "summon" || leavingSummon.current) return
      leavingSummon.current = true
      const visit = summonVisit.current
      void linger.status().then(
        (view) => {
          if (visit !== summonVisit.current) return
          leavingSummon.current = false
          if (!view || view.shown === "not-applicable") {
            playCue("celebrate")
            setState((current) =>
              current.step === "summon" ? completeOnboarding(current) : current,
            )
            return
          }
          playCue("advance")
          setState((current) =>
            current.step === "summon" ? showLinger(current, view) : current,
          )
        },
        () => {
          if (visit !== summonVisit.current) return
          leavingSummon.current = false
          playCue("celebrate")
          setState((current) =>
            current.step === "summon" ? completeOnboarding(current) : current,
          )
        },
      )
    }, [linger, state.step]),
    acceptLinger: React.useCallback(() => {
      if (state.step !== "linger" || lingerBusy.current) return
      lingerBusy.current = true
      setLingerPending(true)
      void linger.accept().then(applyLinger, () => {
        applyLinger(undefined)
      })
    }, [applyLinger, linger, state.step]),
    dismiss: React.useCallback(() => {
      if (practising) playCue("celebrate")
      setState(dismissOnboarding)
    }, [practising]),
    canGoBack: canGoBack(state),
    back: React.useCallback(() => {
      summonVisit.current += 1
      leavingSummon.current = false
      setState(goBack)
      if (state.step === "summon") recheck()
    }, [recheck, state.step]),
    recheck,
    retryGatewayStartup: retryStartup,
    checking,
    lingerPending,
  }
}
