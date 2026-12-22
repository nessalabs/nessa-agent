import { useCallback, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Choice, ItemRow, RowAction } from "../../settings/ui/settings-controls"
import { whoCanUnlock, type Unlocker, type WhoCanUnlock } from "../model/who-can-unlock"
import { useAccountKey } from "./account-key"
import { useReviewRequest } from "./approvals"
import { OpenHereDialog } from "./open-here-dialog"

const name = "Who can unlock my things"
const options = [
  { id: "only_me", label: "Only me" },
  { id: "servers", label: "Me and Nessa" },
] as const

export function WhoCanUnlockRow({ accountId }: { accountId: string }) {
  const { heard, change, opening, send, retry, readAgain } = useAccountKey(accountId, {
    newsClearsRefusal: true,
  })
  const [asking, setAsking] = useState(false)
  const [joining, setJoining] = useState(false)
  const endJoining = useCallback(() => setJoining(false), [])
  const view = whoCanUnlock(heard, change)
  return (
    <>
      {view.kind === "unread" ? (
        <ItemRow
          data-setting="who-can-unlock"
          label={name}
          detail={<span role="status">{view.text}</span>}
          control={<RowAction onClick={readAgain}>Try again</RowAction>}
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
          onAgain={view.again === "change" ? retry : readAgain}
        />
      ) : null}
      {asking ? (
        <LetServersDialog
          onAllow={() => {
            setAsking(false)
            send({ kind: "let_servers_unlock", understood: true })
          }}
          onClose={() => setAsking(false)}
        />
      ) : null}
      {joining ? <OpenHereDialog accountId={accountId} onClose={endJoining} /> : null}
    </>
  )
}

function ChoiceRow({
  view: { value, text, again, resting, requests },
  opening,
  onChoose,
  onAgain,
}: {
  view: Extract<WhoCanUnlock, { kind: "choice" }>
  opening: boolean
  onChoose: (next: Unlocker) => void
  onAgain: () => void
}) {
  const review = useReviewRequest()
  return (
    <>
      <ItemRow
        data-setting="who-can-unlock"
        data-can-unlock={value}
        label={name}
        detail={<span role="status">{text}</span>}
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
          control={<RowAction onClick={() => review(request)}>Review…</RowAction>}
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
