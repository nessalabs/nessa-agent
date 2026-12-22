import {
  useCallback,
  useEffect,
  useReducer,
  useState,
  type Dispatch,
  type ReactNode,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { PortalContainerProvider } from "@nessa-ui/react/lib/portal-container"
import { CloudSourcesOf, type CloudSources, type KeyRequest } from "../../cloud"
import { DialogAlert } from "../../ui/dialog-alert"
import {
  answerView,
  approvingReducer,
  holdsRequest,
  noneApproving,
  type AnswerView,
  type Approving,
  type ApprovingEvent,
} from "../model/approving"
import {
  askingReplacedReducer,
  notAsking,
  type AskingReplaced,
  type AskingReplacedEvent,
} from "../model/replaced"
import { useAccountKey, type AccountKeyControls } from "./account-key"
import { CheckReplaced, ReplacedAsked } from "./replaced-dialog"
import { RestedButton } from "./rested-button"
import { SharedNumber } from "./shared-number"
import "./account-key.css"

export function AccountKeyApprovals({
  sources,
  children,
}: {
  sources: CloudSources | undefined
  children: ReactNode
}) {
  const [layer, setLayer] = useState<HTMLElement | null>(null)
  const [replaced, tellReplaced] = useReducer(askingReplacedReducer, notAsking)
  const asks = useCallback(() => {
    tellReplaced({ type: "opened_elsewhere" })
    return (version: number | undefined) =>
      tellReplaced({ type: "closed_elsewhere", version })
  }, [])
  return (
    <ReplacedAsked.Provider value={asks}>
      {children}
      <div ref={setLayer} className="account-key-layer" />
      {layer ? (
        <PortalContainerProvider container={layer}>
          <CloudSourcesOf sources={sources ?? noSources}>
            <ReplacedAsked.Provider value={unheard}>
              <WaitingApprovals replaced={replaced} tellReplaced={tellReplaced} />
            </ReplacedAsked.Provider>
          </CloudSourcesOf>
        </PortalContainerProvider>
      ) : null}
    </ReplacedAsked.Provider>
  )
}

const noSources: CloudSources = {}
const unheard = () => () => {}

function WaitingApprovals({
  replaced,
  tellReplaced,
}: {
  replaced: AskingReplaced
  tellReplaced: Dispatch<AskingReplacedEvent>
}) {
  const [approving, dispatch] = useReducer(approvingReducer, noneApproving)
  const controls = useAccountKey("replaced")
  const { value, refusal } = controls.heard
  const signedOut = refusal?.kind === "signed_out"
  useEffect(() => {
    if (signedOut) tellReplaced({ type: "signed_out" })
    else if (value?.kind === "replaced")
      tellReplaced({ type: "replaced", version: value.version })
    else if (value) tellReplaced({ type: "not_replaced" })
  }, [value, signedOut, tellReplaced])
  const closeReplaced = useCallback(() => tellReplaced({ type: "close" }), [tellReplaced])
  return replaced.showing ? (
    <CheckReplaced controls={controls} onClose={closeReplaced} />
  ) : (
    <WaitingApproval approving={approving} dispatch={dispatch} />
  )
}

function WaitingApproval({
  approving,
  dispatch,
}: {
  approving: Approving
  dispatch: Dispatch<ApprovingEvent>
}) {
  const controls = useAccountKey("approvals")
  return <Approval controls={controls} shown={approving.shown} dispatch={dispatch} />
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
}: {
  controls: AccountKeyControls
  only?: string
  shown: KeyRequest | undefined
  dispatch: Dispatch<ApprovingEvent>
}) {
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
  return (
    <ApproveDialog
      key={requestId}
      request={shown}
      view={answerView(shown, change, refusal)}
      opening={opening}
      onApprove={() => send({ kind: "approve", requestId, number })}
      onTurnAway={() => send({ kind: "turn_away", requestId })}
      onRetry={retry}
      onReadAgain={readAgain}
      onClose={() => {
        dismiss()
        dispatch({ type: "close" })
      }}
    />
  )
}

function ApproveDialog({
  request: { requestId, name, number },
  view: { alert, offers, busy: answering, doing },
  opening,
  onApprove,
  onTurnAway,
  onRetry,
  onReadAgain,
  onClose,
}: {
  request: KeyRequest
  view: AnswerView
  opening: boolean
  onApprove: () => void
  onTurnAway: () => void
  onRetry: () => void
  onReadAgain: () => void
  onClose: () => void
}) {
  const busy = opening || answering
  return (
    <Dialog
      open
      size="sm"
      title={`Approve ${name}?`}
      description="It will be able to open your vault and synced artifacts. Check that it shows the same number."
      data-account-key-approve={requestId}
      onOpenChange={(open) => {
        if (!open && !busy) onClose()
      }}
      footer={
        offers === "close" ? (
          <Button onClick={onClose}>Close</Button>
        ) : offers !== "answers" ? (
          <Button
            disabled={busy}
            onClick={offers === "read_again" ? onReadAgain : onRetry}
          >
            Try again
          </Button>
        ) : (
          <>
            <RestedButton variant="outline" disabled={busy} onClick={onTurnAway}>
              {doing === "turn_away" ? "Turning away…" : "Not me"}
            </RestedButton>
            <RestedButton disabled={busy} onClick={onApprove}>
              {doing === "approve" ? "Approving…" : "Approve"}
            </RestedButton>
          </>
        )
      }
    >
      <div className="account-key-dialog">
        <SharedNumber number={number} />
        {alert ? <DialogAlert>{alert}</DialogAlert> : null}
      </div>
    </Dialog>
  )
}
