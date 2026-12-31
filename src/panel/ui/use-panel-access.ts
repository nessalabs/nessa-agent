import * as React from "react"

import { useVisibilityPoll } from "../../clock"
import type { GuideView, Permission } from "../../host"
import type { PanelAccessPort } from "../adapters/panel-access"
import {
  accessAfter,
  accessRows,
  isAccessMissing,
  NO_ACCESS_READ,
  type AccessNeed,
  type AccessRow,
} from "../model/access"

const LOOK_AGAIN_MS = 1000

export interface PanelAccess {
  readonly rows: readonly AccessRow[]
  readonly shown: boolean
  readonly canAsk: boolean
  readonly opening: Permission | null
  readonly allow: (permission: Permission) => void
  readonly reopen: () => void
  readonly pass: () => void
  readonly ask: () => void
}

export function usePanelAccess(
  needs: readonly AccessNeed[],
  port: PanelAccessPort | undefined,
  isChatBusy: boolean,
): PanelAccess {
  const [state, dispatch] = React.useReducer(accessAfter, NO_ACCESS_READ)
  const [opening, setOpening] = React.useState<Permission | null>(null)
  const round = React.useRef(0)
  const shown = state.isUp && !isChatBusy

  const busy = React.useRef(isChatBusy)
  busy.current = isChatBusy

  React.useEffect(() => {
    if (isChatBusy) dispatch({ type: "chat-busy" })
  }, [isChatBusy])

  const read = React.useCallback(async () => {
    if (!port) return
    const current = ++round.current
    const wasBusy = busy.current
    const statuses = await Promise.all(
      needs.map(
        async ({ permission }) =>
          [
            permission,
            await port.status(permission).catch(() => "unreadable" as const),
          ] as const,
      ),
    )
    if (current !== round.current) return
    if (statuses.some(([, status]) => status === "after-reopening"))
      port.returnAfterReopening()
    dispatch({
      type: "read",
      statuses: Object.fromEntries(statuses),
      isChatBusy: wasBusy || busy.current,
    })
  }, [needs, port])

  useVisibilityPoll({
    enabled: port !== undefined,
    intervalMs: shown ? LOOK_AGAIN_MS : 0,
    onPoll: read,
    refreshOnFocus: true,
    immediate: true,
  })

  const guided = React.useEffectEvent((view: GuideView | null) => {
    if (view === null || view.stage === "granted" || view.stage === "dropped") void read()
  })

  React.useEffect(() => {
    if (!port) return
    if (port.takeReturn())
      void port
        .reveal()
        .catch((error: unknown) =>
          console.warn("The panel did not open after reopening", error),
        )
    let live = true
    let stop: (() => void) | undefined
    void port.onView(guided).then(
      (unlisten) => (live ? (stop = unlisten) : unlisten()),
      (error: unknown) => console.warn("The permission guide is not heard", error),
    )
    return () => {
      live = false
      stop?.()
    }
  }, [port])

  return {
    rows: accessRows(needs, state),
    shown,
    canAsk: isAccessMissing(state) && !isChatBusy,
    opening,
    allow: (permission) => {
      if (!port) return
      setOpening(permission)
      void port
        .open(permission)
        .catch((error: unknown) =>
          console.warn("The permission could not be asked for", error),
        )
        .then(() => {
          setOpening((now) => (now === permission ? null : now))
          return read()
        })
    },
    reopen: () => {
      port?.returnAfterReopening()
      void port
        ?.reopen()
        .catch((error: unknown) => console.warn("The panel did not reopen", error))
    },
    pass: () => dispatch({ type: "passed" }),
    ask: () => dispatch({ type: "asked" }),
  }
}
