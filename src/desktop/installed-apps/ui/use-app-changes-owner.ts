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
import {
  appChangesAfter,
  noAppChanges,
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
}

export const unownedAppChanges: AppChangesOwner = {
  state: noAppChanges,
  run: async () => {},
  live: () => undefined,
  dismiss: () => {},
}

export function useAppChangesOwner(
  gateway: InstalledAppsGateway | undefined,
  markChanged: () => void,
): AppChangesOwner {
  const [state, setState] = useState(noAppChanges)
  const held = useRef(state)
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
      markChanged()
      try {
        await work(whileLive(gateway, () => held.current.running?.seq === seq))
        send({ type: "ended", seq })
      } catch (cause) {
        if (cause instanceof GatewayReplacedError) return
        send({
          type: "ended",
          seq,
          refused: {
            words: words(cause),
            installed: cause instanceof AppNotPlacedError,
            ...(goneFrom(cause) ? { gone: true } : {}),
          },
        })
      }
    },
    [gateway, markChanged, send],
  )
  const dismiss = useCallback(() => send({ type: "dismiss" }), [send])
  return useMemo(() => ({ state, run, live, dismiss }), [state, run, live, dismiss])
}
