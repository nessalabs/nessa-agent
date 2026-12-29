import { useCallback, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { ErrorCode, type KeyRequest } from "../../cloud"
import { Choice, ItemRow, RowAction } from "../../settings/ui/settings-controls"
import { ServiceDialog } from "../../settings/ui/connect-dialog"
import { GlyphMark } from "../../settings/ui/service-mark"
import { whoCanUnlock, type Unlocker, type WhoCanUnlock } from "../model/who-can-unlock"
import { useAccountKey } from "./account-key"
import { ReviewedApproval } from "./waiting-approvals"
import { ComputersDialog } from "./computers-dialog"
import { NewCodeDialog, NewCodeRow, useSwitching } from "./new-code-row"
import { OpenHereDialog } from "./open-here-dialog"
import ReplacedDialog from "./replaced-dialog"

const names = {
  help: "Who can open my things",
  servers: "Who can unlock my things",
} as const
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
          leading={<GlyphMark icon="access" />}
          label={names.servers}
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
          leading={<GlyphMark icon="access" />}
          label="Synced artifacts"
          detail={<span role="status">{view.text}</span>}
          control={<RowAction onClick={() => setChecking(true)}>Check…</RowAction>}
        />
      ) : view.kind === "closed" ? (
        <ItemRow
          data-setting="who-can-unlock"
          leading={<GlyphMark icon="access" />}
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
          onChoose={(next) => (next === "servers" ? setAsking(true) : send(view.stops))}
          onReview={setReviewing}
          onAgain={view.again === "change" ? retry : readAgain}
        />
      ) : null}
      {listed ? (
        <ItemRow
          data-setting="account-key-computers"
          leading={<GlyphMark icon="device" />}
          label="Devices on your account"
          control={<RowAction onClick={() => setListing(true)}>See all…</RowAction>}
        />
      ) : null}
      {listing ? (
        <ComputersDialog
          account={account}
          nessaHelps={heard.value?.kind === "open" && heard.value.nessaHelps === true}
          onClose={endListing}
        />
      ) : null}
      {view.kind === "choice" && view.codeWaits ? (
        <NewCodeRow leading={<GlyphMark icon="needsYou" />}>
          <RowAction onClick={code.open}>Switch…</RowAction>
        </NewCodeRow>
      ) : null}
      {code.switching ? <NewCodeDialog account={account} onClose={code.close} /> : null}
      {checking ? <ReplacedDialog account={account} onClose={endChecking} /> : null}
      {asking && view.kind === "choice" ? (
        <AllowDialog
          allows={view.allows}
          onAllow={() => {
            setAsking(false)
            send(
              view.allows === "help"
                ? { kind: "let_nessa_help", understood: true }
                : { kind: "let_servers_unlock", understood: true },
            )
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
  view: { value, text, runId, again, resting, requests, allows },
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
        leading={<GlyphMark icon="access" />}
        label={names[allows]}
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
              label={names[allows]}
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
          leading={<GlyphMark icon="needsYou" />}
          label={`${request.name} wants to open your things`}
          detail="Compare the number before you approve it."
          control={<RowAction onClick={() => onReview(request)}>Review…</RowAction>}
        />
      ))}
    </>
  )
}

const allowing = {
  help: {
    title: "Let Nessa open your things?",
    facts: [
      {
        icon: "device",
        says: "Sign in on a new computer, and your things are back.",
      },
      {
        icon: "privacy",
        says: "Nessa can open them, and so can anyone signed in as you.",
      },
    ],
  },
  servers: {
    title: "Let Nessa’s servers unlock your things?",
    facts: [
      {
        icon: "cloudDevice",
        says: "Agents in Nessa Cloud can work while your computers are off.",
      },
      {
        icon: "privacy",
        says: "Your things stay encrypted when stored, but are no longer end-to-end encrypted.",
      },
    ],
  },
} as const

function AllowDialog({
  allows,
  onAllow,
  onClose,
}: {
  allows: "help" | "servers"
  onAllow: () => void
  onClose: () => void
}) {
  return (
    <ServiceDialog
      service="nessa-cloud"
      title={allowing[allows].title}
      description="You can turn this off again."
      facts={allowing[allows].facts}
      data-let-servers-unlock=""
      onClose={onClose}
    >
      <div className="service-dialog-actions">
        <Button size="lg" onClick={onAllow}>
          Allow
        </Button>
        <Button size="lg" variant="tinted" onClick={onClose}>
          Cancel
        </Button>
      </div>
    </ServiceDialog>
  )
}
