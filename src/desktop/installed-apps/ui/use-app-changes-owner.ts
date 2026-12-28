import { useCallback, useLayoutEffect, useMemo, useRef, useState } from "react"
import {
  AppNotPlacedError,
  GatewayReplacedError,
  goneFrom,
  refusalWords,
  whileLive,
  type AppChangeGateway,
  type InstalledAppsGateway,
} from "../adapters/installed-apps-gateway"
import { useRaiseFailure } from "../../toasts"
import {
  appChangesAfter,
  noAppChanges,
  unseenRefusal,
  type AppChangeAsked,
  type AppChanges,
  type AppChangesEvent,
} from "../model/app-changes"

export interface AppChangesOwner {
  readonly state: AppChanges
  readonly run: (
    asked: AppChangeAsked,
    work: (from: AppChangeGateway) => Promise<unknown>,
    words?: (cause: unknown) => string,
  ) => Promise<void>
  readonly live: () => AppChangeGateway | undefined
  readonly dismiss: () => void
  readonly watch: () => () => void
}

export const unownedAppChanges: AppChangesOwner = {
  state: noAppChanges,
  run: async () => {},
  live: () => undefined,
  dismiss: () => {},
  watch: () => () => {},
}

export function useAppChangesOwner(
  gateway: InstalledAppsGateway | undefined,
  markChanged: () => void,
): AppChangesOwner {
  const [state, setState] = useState(noAppChanges)
  const held = useRef(state)
  const raise = useRaiseFailure()
  const watchers = useRef(0)
  const watch = useCallback(() => {
    watchers.current += 1
    return () => {
      watchers.current -= 1
    }
  }, [])
  const send = useCallback((event: AppChangesEvent) => {
    held.current = appChangesAfter(held.current, event)
    setState(held.current)
  }, [])
  const current = useRef<InstalledAppsGateway>(undefined)
  useLayoutEffect(() => {
    current.current = gateway
    return () => {
      current.current = undefined
      send({ type: "replaced" })
    }
  }, [gateway, send])
  const live = useCallback(
    () => gateway && whileLive(gateway, () => current.current === gateway),
    [gateway],
  )
  const run = useCallback<AppChangesOwner["run"]>(
    async (asked, work, words = refusalWords) => {
      if (!gateway || held.current.running !== undefined) return
      send({ type: "ask", ...asked })
      const seq = held.current.asked
      const isCurrent = () => held.current.running?.seq === seq
      markChanged()
      try {
        await work(whileLive(gateway, isCurrent))
        send({ type: "ended", seq })
      } catch (cause) {
        if (cause instanceof GatewayReplacedError) return
        const said = words(cause)
        if (isCurrent() && watchers.current === 0) raise(unseenRefusal(asked, said))
        send({
          type: "ended",
          seq,
          refused: {
            words: said,
            installed: cause instanceof AppNotPlacedError,
            ...(goneFrom(cause) ? { gone: true } : {}),
          },
        })
      }
    },
    [gateway, markChanged, raise, send],
  )
  const dismiss = useCallback(() => send({ type: "dismiss" }), [send])
  return useMemo(
    () => ({ state, run, live, dismiss, watch }),
    [state, run, live, dismiss, watch],
  )
}
