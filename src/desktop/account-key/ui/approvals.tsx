import {
  Suspense,
  useEffect,
  useReducer,
  useState,
  type Dispatch,
  type ReactNode,
} from "react"
import { PortalContainerProvider } from "@nessa-ui/react/lib/portal-container"
import { CloudSourcesOf, type CloudSources, type KeyRequest } from "../../cloud"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import {
  answerView,
  approvingReducer,
  holdsRequest,
  noneApproving,
  type ApprovingEvent,
} from "../model/approving"
import { useAccountKey } from "./account-key"
import "./account-key.css"

export const approveDialogSurface = lazySurface(
  "Approve a computer",
  () => import("./approve-dialog"),
)

export function AccountKeyApprovals({
  sources,
  children,
}: {
  sources: CloudSources | undefined
  children: ReactNode
}) {
  const [layer, setLayer] = useState<HTMLElement | null>(null)
  return (
    <>
      {children}
      <div ref={setLayer} className="account-key-layer" />
      {layer ? (
        <PortalContainerProvider container={layer}>
          <CloudSourcesOf sources={sources ?? noSources}>
            <WaitingApprovals />
          </CloudSourcesOf>
        </PortalContainerProvider>
      ) : null}
    </>
  )
}

const noSources: CloudSources = {}

function WaitingApprovals() {
  const [approving, dispatch] = useReducer(approvingReducer, noneApproving)
  return <Approval account="window" shown={approving.shown} dispatch={dispatch} />
}

export function ReviewedApproval({
  account,
  request,
  onDone,
}: {
  account: string
  request: KeyRequest
  onDone: () => void
}) {
  const [{ shown }, dispatch] = useReducer(approvingReducer, {
    ...noneApproving,
    shown: request,
  })
  const done = shown === undefined
  useEffect(() => {
    if (done) onDone()
  }, [done, onDone])
  return (
    <Approval
      account={account}
      only={request.requestId}
      shown={shown}
      dispatch={dispatch}
    />
  )
}

function Approval({
  account,
  only,
  shown,
  dispatch,
}: {
  account: string
  only?: string
  shown: KeyRequest | undefined
  dispatch: Dispatch<ApprovingEvent>
}) {
  const { heard, change, opening, send, retry, readAgain, dismiss } =
    useAccountKey(account)
  const { value, refusal } = heard
  const signedOut = refusal?.kind === "signed_out"
  const answering = holdsRequest(change, refusal)
  useEffect(() => {
    if (value === undefined && !signedOut) return
    const asking = value?.kind === "open" && !signedOut ? value.requests : []
    const requests = asking.filter(
      (each) => only === undefined || each.requestId === only,
    )
    dispatch({ type: "requests", requests, answering })
  }, [value, signedOut, answering, only, dispatch])
  const abandoned = !shown && (change.kind === "unsure" || change.kind === "refused")
  useEffect(() => {
    if (abandoned) dismiss()
  }, [abandoned, dismiss])
  if (!shown) return null
  const { requestId, number } = shown
  const close = () => {
    dismiss()
    dispatch({ type: "close" })
  }
  return (
    <SurfaceBoundary key={requestId} place="overlay" onClose={close}>
      <Suspense fallback={null}>
        <approveDialogSurface.Surface
          request={shown}
          view={answerView(shown, change, refusal)}
          opening={opening}
          onApprove={() => send({ kind: "approve", requestId, number })}
          onTurnAway={() => send({ kind: "turn_away", requestId })}
          onRetry={retry}
          onReadAgain={readAgain}
          onClose={close}
        />
      </Suspense>
    </SurfaceBoundary>
  )
}
