import {
  createContext,
  useContext,
  useEffect,
  useReducer,
  useRef,
  useState,
  type Dispatch,
  type ReactNode,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { PortalContainerProvider } from "@nessa-ui/react/lib/portal-container"
import type { KeyRequest } from "../../cloud"
import { DialogAlert } from "../../ui/dialog-alert"
import {
  answerView,
  approvingReducer,
  holdsRequest,
  noneApproving,
  type AnswerView,
  type ApprovingEvent,
} from "../model/approving"
import { useAccountKey } from "./account-key"
import { RestedButton } from "./rested-button"
import { SharedNumber } from "./shared-number"
import "./account-key.css"

const Review = createContext<(request: KeyRequest) => void>(() => {})

export function useReviewRequest(): (request: KeyRequest) => void {
  return useContext(Review)
}

export function AccountKeyApprovals({ children }: { children: ReactNode }) {
  const [{ shown }, dispatch] = useReducer(approvingReducer, noneApproving)
  const [layer, setLayer] = useState<HTMLElement | null>(null)
  const review = useRef((request: KeyRequest) => dispatch({ type: "review", request }))
  return (
    <Review.Provider value={review.current}>
      {children}
      <div ref={setLayer} className="account-key-layer" />
      {layer ? (
        <PortalContainerProvider container={layer}>
          <WaitingApproval shown={shown} dispatch={dispatch} />
        </PortalContainerProvider>
      ) : null}
    </Review.Provider>
  )
}

function WaitingApproval({
  shown,
  dispatch,
}: {
  shown: KeyRequest | undefined
  dispatch: Dispatch<ApprovingEvent>
}) {
  const { heard, change, opening, send, retry, readAgain, dismiss } =
    useAccountKey("approvals")
  const { value, refusal } = heard
  const signedOut = refusal?.kind === "signed_out"
  const answering = holdsRequest(change, refusal)
  useEffect(() => {
    if (value === undefined && !signedOut) return
    const requests = value?.kind === "open" && !signedOut ? value.requests : []
    dispatch({ type: "requests", requests, answering })
  }, [value, signedOut, answering, dispatch])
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
