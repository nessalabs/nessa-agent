import { useEffect, useRef, useState } from "react"
import { LoadingText } from "@nessa-ui/react/loading-text"
import { useWorkspaceSelector } from "../workspace/adapters/store/hooks"
import { selectFailure } from "../workspace/adapters/store/selectors"
import { startupFailureCode } from "../workspace/ui/startup-failure"
import "./connecting-splash.css"

const LEAVE_MS = 180

export function useConnecting(): boolean {
  const status = useWorkspaceSelector((state) => state.workspace.status)
  const failure = useWorkspaceSelector(selectFailure)
  const failedOnce = useRef(false)
  if (startupFailureCode(failure) !== null) failedOnce.current = true
  const waiting =
    status === "loading" || (status === "failed" && failure === "still-starting")
  return waiting && !failedOnce.current
}

export function ConnectingSplash({ connecting }: { connecting: boolean }) {
  const [leaving, setLeaving] = useState(false)
  const [shown, setShown] = useState(connecting)
  useEffect(() => {
    if (connecting) {
      setShown(true)
      setLeaving(false)
      return
    }
    if (!shown) return
    setLeaving(true)
    const timer = window.setTimeout(() => {
      setShown(false)
      setLeaving(false)
    }, LEAVE_MS)
    return () => window.clearTimeout(timer)
  }, [connecting, shown])
  if (!shown) return null
  return (
    <main
      className="connecting-splash"
      data-cover="connecting"
      data-nessa-connecting=""
      data-leaving={leaving || undefined}
      aria-busy="true"
    >
      <LoadingText className="connecting-splash-text">Connecting</LoadingText>
    </main>
  )
}
