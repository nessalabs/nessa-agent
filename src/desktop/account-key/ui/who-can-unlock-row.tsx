import { useCallback, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { ErrorCode, type KeyRequest } from "../../cloud"
import { Choice, ItemRow, RowAction } from "../../settings/ui/settings-controls"
import { whoCanUnlock, type Unlocker, type WhoCanUnlock } from "../model/who-can-unlock"
import { useAccountKey } from "./account-key"
import { ReviewedApproval } from "./waiting-approvals"
import { ComputersDialog } from "./computers-dialog"
import { NewCodeDialog, NewCodeRow, useSwitching } from "./new-code-row"
import { OpenHereDialog } from "./open-here-dialog"
import ReplacedDialog from "./replaced-dialog"

const name = "Who can unlock my things"
const options = [
  { id: "only_me", label: "Only me" },
  { id: "servers", label: "Me and Nessa" },
] as const

export function WhoCanUnlockRow({ account }: { account: string }) {
  const { heard, change, opening, send, retry, readAgain } = useAccountKey(account, {
    newsClearsRefusal: true,
  })
  const [asking, setAsking] = useState(false)
  const [joining, setJoining] = useState(false)
  const [reviewing, setReviewing] = useState<KeyRequest>()
  const endReview = useCallback(() => setReviewing(undefined), [])
  const endJoining = useCallback(() => setJoining(false), [])
  const [checking, setChecking] = useState(false)
  const endChecking = useCallback(() => setChecking(false), [])
  const [listing, setListing] = useState(false)
  const endListing = useCallback(() => setListing(false), [])
  const code = useSwitching()
  const view = whoCanUnlock(heard, change)
  const listed =
    heard.value !== undefined &&
    heard.refusal?.kind !== "locked" &&
    heard.refusal?.kind !== "signed_out"
  return (
    <>
      {view.kind === "unread" ? (
        <ItemRow
          data-setting="who-can-unlock"
          label={name}
          detail={
            <>
              <span role="status">{view.text}</span>
              <ErrorCode runId={view.runId} />
            </>
          }
          control={<RowAction onClick={readAgain}>Try again</RowAction>}
        />
      ) : view.kind === "replaced" ? (
        <ItemRow
          data-setting="who-can-unlock"
          label="Synced artifacts"
          detail={<span role="status">{view.text}</span>}
          control={<RowAction onClick={() => setChecking(true)}>Check…</RowAction>}
        />
      ) : view.kind === "closed" ? (
        <ItemRow
          data-setting="who-can-unlock"
          label="Synced artifacts"
          detail={<span role="status">{view.text}</span>}
          control={
            <RowAction onClick={() => setJoining(true)}>
              {view.asked ? "Continue…" : "Open them…"}
            </RowAction>
          }
        />
      ) : view.kind === "choice" ? (
        <ChoiceRow
          view={view}
          opening={opening}
          onChoose={(next) =>
            next === "servers" ? setAsking(true) : send({ kind: "stop_servers" })
          }
          onReview={setReviewing}
          onAgain={view.again === "change" ? retry : readAgain}
        />
      ) : null}
      {listed ? (
        <ItemRow
          data-setting="account-key-computers"
          label="Devices on your account"
          detail="What’s signed in, or can open your synced artifacts."
          control={<RowAction onClick={() => setListing(true)}>See all…</RowAction>}
        />
      ) : null}
      {listing ? <ComputersDialog account={account} onClose={endListing} /> : null}
      {view.kind === "choice" && view.codeWaits ? (
        <NewCodeRow>
          <RowAction onClick={code.open}>Switch…</RowAction>
        </NewCodeRow>
      ) : null}
      {code.switching ? <NewCodeDialog account={account} onClose={code.close} /> : null}
      {checking ? <ReplacedDialog account={account} onClose={endChecking} /> : null}
      {asking ? (
        <LetServersDialog
          onAllow={() => {
            setAsking(false)
            send({ kind: "let_servers_unlock", understood: true })
          }}
          onClose={() => setAsking(false)}
        />
      ) : null}
      {reviewing ? (
        <ReviewedApproval
          key={reviewing.requestId}
          account={account}
          request={reviewing}
          onDone={endReview}
        />
      ) : null}
      {joining ? <OpenHereDialog account={account} onClose={endJoining} /> : null}
    </>
  )
}

function ChoiceRow({
  view: { value, text, runId, again, resting, requests },
  opening,
  onChoose,
  onReview,
  onAgain,
}: {
  view: Extract<WhoCanUnlock, { kind: "choice" }>
  opening: boolean
  onChoose: (next: Unlocker) => void
  onReview: (request: KeyRequest) => void
  onAgain: () => void
}) {
  return (
    <>
      <ItemRow
        data-setting="who-can-unlock"
        data-can-unlock={value}
        label={name}
        detail={
          <>
            <span role="status">{text}</span>
            <ErrorCode runId={runId} />
          </>
        }
        control={
          again ? (
            <RowAction disabled={opening} onClick={onAgain}>
              Try again
            </RowAction>
          ) : (
            <Choice
              label={name}
              value={value}
              options={options}
              busy={resting || opening}
              onChange={onChoose}
            />
          )
        }
      />
      {requests.map((request) => (
        <ItemRow
          key={request.requestId}
          data-setting="account-key-request"
          label={`${request.name} wants to open your things`}
          detail="Compare the number before you approve it."
          control={<RowAction onClick={() => onReview(request)}>Review…</RowAction>}
        />
      ))}
    </>
  )
}

function LetServersDialog({
  onAllow,
  onClose,
}: {
  onAllow: () => void
  onClose: () => void
}) {
  return (
    <Dialog
      open
      size="sm"
      title="Let Nessa’s servers unlock your things?"
      description="Agents in Nessa Cloud can then work on them, even while your computers are off. Your things stay encrypted when stored, but they are no longer end-to-end encrypted. You can turn this off again."
      data-let-servers-unlock=""
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      footer={
        <>
          <Button variant="outline" onClick={onClose}>
            Cancel
          </Button>
          <Button onClick={onAllow}>Allow</Button>
        </>
      }
    />
  )
}
