import {
  useCallback,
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
import {
  askingReplacedReducer,
  notAsking,
  type AskingReplaced,
  type AskingReplacedEvent,
} from "../model/replaced"
import { useAccountKey, type AccountKeyControls } from "./account-key"
import { ReplacedAsked } from "./replaced-asked"
import "./account-key.css"

export const approveDialogSurface = lazySurface(
  "Approve a computer",
  () => import("./approve-dialog"),
)

export const replacedDialogSurface = lazySurface(
  "Check a replaced key",
  () => import("./replaced-dialog"),
)

export function AccountKeyApprovals({
  sources,
  children,
}: {
  sources: CloudSources | undefined
  children: ReactNode
}) {
  const [layer, setLayer] = useState<HTMLElement | null>(null)
  const [isInFront, setIsInFront] = useState(false)
  const [replaced, tellReplaced] = useReducer(askingReplacedReducer, notAsking)
  const asks = useCallback(() => {
    tellReplaced({ type: "opened_elsewhere" })
    return (version: number | undefined) =>
      tellReplaced({ type: "closed_elsewhere", version })
  }, [])
  return (
    <ReplacedAsked.Provider value={asks}>
      {children}
      <div
        ref={setLayer}
        className="account-key-layer"
        aria-live={isInFront ? undefined : "off"}
      />
      {layer ? (
        <PortalContainerProvider container={layer}>
          <CloudSourcesOf sources={sources ?? noSources}>
            <ReplacedAsked.Provider value={unheard}>
              <WaitingApprovals
                replaced={replaced}
                tellReplaced={tellReplaced}
                onInFront={setIsInFront}
              />
            </ReplacedAsked.Provider>
          </CloudSourcesOf>
        </PortalContainerProvider>
      ) : null}
    </ReplacedAsked.Provider>
  )
}

const noSources: CloudSources = {}
const unheard = () => () => {}

interface InFrontProps {
  readonly onInFront: (isInFront: boolean) => void
}

function InFront({ onInFront }: InFrontProps) {
  useEffect(() => {
    onInFront(true)
    return () => onInFront(false)
  }, [onInFront])
  return null
}

function WaitingApprovals({
  replaced,
  tellReplaced,
  onInFront,
}: InFrontProps & {
  replaced: AskingReplaced
  tellReplaced: Dispatch<AskingReplacedEvent>
}) {
  const { value, refusal } = useAccountKey("window").heard
  const signedOut = refusal?.kind === "signed_out"
  useEffect(() => {
    if (signedOut) tellReplaced({ type: "signed_out" })
    else if (value?.kind === "replaced")
      tellReplaced({ type: "replaced", version: value.version })
    else if (value) tellReplaced({ type: "not_replaced" })
  }, [value, signedOut, tellReplaced])
  const closeReplaced = useCallback(() => tellReplaced({ type: "close" }), [tellReplaced])
  return replaced.showing ? (
    <SurfaceBoundary place="overlay" onClose={closeReplaced}>
      <Suspense fallback={null}>
        <replacedDialogSurface.Surface
          account="replaced"
          byItself
          onClose={closeReplaced}
        />
        <InFront onInFront={onInFront} />
      </Suspense>
    </SurfaceBoundary>
  ) : (
    <WaitingApproval onInFront={onInFront} />
  )
}

function WaitingApproval({ onInFront }: InFrontProps) {
  const [{ shown }, dispatch] = useReducer(approvingReducer, noneApproving)
  const controls = useAccountKey("approvals")
  return (
    <Approval
      controls={controls}
      shown={shown}
      dispatch={dispatch}
      onInFront={onInFront}
    />
  )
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
  const controls = useAccountKey(account)
  const done = shown === undefined
  useEffect(() => {
    if (done) onDone()
  }, [done, onDone])
  return (
    <Approval
      controls={controls}
      only={request.requestId}
      shown={shown}
      dispatch={dispatch}
    />
  )
}

function Approval({
  controls: { heard, change, opening, send, retry, readAgain, dismiss },
  only,
  shown,
  dispatch,
  onInFront,
}: Partial<InFrontProps> & {
  controls: AccountKeyControls
  only?: string
  shown: KeyRequest | undefined
  dispatch: Dispatch<ApprovingEvent>
}) {
  const { value, refusal } = heard
  const signedOut = refusal?.kind === "signed_out"
  const answering = value?.kind !== "replaced" && holdsRequest(change, refusal)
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
        {onInFront ? <InFront onInFront={onInFront} /> : null}
      </Suspense>
    </SurfaceBoundary>
  )
}
