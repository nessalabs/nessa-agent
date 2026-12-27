import * as React from "react"

import {
  availableUpdate,
  installUpdate,
  onUpdateAvailable,
  onUpdateFailed,
  onUpdateProgress,
  onUpdateWithdrawn,
} from "../../host"
import {
  afterUpdate,
  noUpdate,
  updateNotice,
  updateTab,
  type UpdateNotice,
  type UpdateTab,
} from "../application/update-surface"
import { attachThenAsk } from "../application/attach-then-ask"

export interface PanelUpdate {
  notice: UpdateNotice | null
  tab: UpdateTab | null
  viewing: boolean
  install: () => void
  dismiss: () => void
  close: () => void
  setViewing: (viewing: boolean) => void
}

export function useUpdate(): PanelUpdate {
  const [state, report] = React.useReducer(afterUpdate, noUpdate)
  const [selected, setSelected] = React.useState(false)

  const [listening, setListening] = React.useState<"attaching" | "ready" | "failed">(
    "attaching",
  )

  const start = React.useCallback((version: string) => {
    void installUpdate(version).catch((reason) => {
      console.error("[nessa] the update could not be started", reason)
      report({ kind: "failed" })
    })
  }, [])

  const waiting = React.useRef<string | null>(null)
  const attached = React.useRef(false)
  const offers = React.useRef(0)

  React.useEffect(
    () =>
      attachThenAsk({
        listeners: [
          (live) =>
            onUpdateAvailable((release) => {
              offers.current += 1
              if (live()) report({ kind: "announced", release })
            }),
          (live) =>
            onUpdateWithdrawn(() => {
              offers.current += 1
              if (live()) report({ kind: "withdrawn" })
            }),
          (live) =>
            onUpdateProgress(({ downloaded, total }) => {
              if (live()) report({ kind: "progress", downloaded, total })
            }),
          (live) =>
            onUpdateFailed((reason) => {
              if (!live()) return
              console.warn("[nessa] the update was not installed", reason)
              report({ kind: "failed" })
            }),
        ],
        ask: async (live) => {
          const seen = offers.current
          const release = await availableUpdate()
          if (live() && release && offers.current === seen)
            report({ kind: "announced", release })
        },
        ready: () => {
          attached.current = true
          setListening("ready")
          const version = waiting.current
          if (version === null) return
          waiting.current = null
          start(version)
        },
        failed: (reason) => {
          console.error("[nessa] the panel cannot hear the host about updates", reason)
          if (attached.current) return
          setListening("failed")
          if (waiting.current === null) return
          waiting.current = null
          report({ kind: "failed" })
        },
      }),
    [start],
  )

  const tab = updateTab(state)
  return {
    notice: updateNotice(state),
    tab,
    viewing: selected && tab !== null,
    install: () => {
      const version = state.release?.version
      if (version === undefined) return
      report({ kind: "install" })
      setSelected(true)
      if (listening === "attaching") {
        waiting.current = version
        return
      }
      if (listening === "failed") {
        report({ kind: "failed" })
        return
      }
      start(version)
    },
    dismiss: () => report({ kind: "dismiss" }),
    close: () => {
      report({ kind: "closed" })
      setSelected(false)
    },
    setViewing: setSelected,
  }
}
