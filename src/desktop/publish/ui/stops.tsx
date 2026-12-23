import { Button } from "@nessa-ui/react/button"
import { useNow } from "../../../clock"
import { useHeld } from "../../cloud"
import { limitHelp } from "../../cloud/model/limit-words"
import type { LimitReached } from "../../cloud/model/refusal"
import { openSettings } from "../../settings"
import { ago } from "../../model/when"
import { everyRow } from "../application/every-row"
import type { PublishSource } from "../application/ports"
import { updateStep } from "../model/building"
import type { PageClash } from "../model/clash"
import { openChange } from "../model/share"
import type { PageSummary, PublishedPage, PublishStop } from "../model/page"
import { SharingNote, isBusy } from "./change-note"
import { pausedFor, refusalWords } from "./refusal-words"
import { ReadShown } from "./read-shown"
import { FrameCancel, ShareFrame } from "./share-frame"
import type { Sharing } from "./use-sharing"

const support = "mailto:support@nessalabs.com"

export function Stop({
  source,
  gatewayId,
  stop,
  name,
  onClose,
  onDelete,
}: {
  source: PublishSource
  gatewayId: string
  stop: PublishStop
  name: string
  onClose: () => void
  onDelete: (pageId: string) => void
}) {
  switch (stop.kind) {
    case "paused":
      return <Paused reason={pausedFor(stop)} onClose={onClose} />
    case "limit_reached":
      return stop.limit === "pages" ? (
        <AtTheLimit {...{ source, gatewayId, name, onClose, onDelete }} stop={stop} />
      ) : (
        <ShareFrame
          title={`${name} can’t be published now`}
          onClose={onClose}
          footer={<FrameCancel label="Close" onClick={onClose} />}
        >
          <p className="publish-lead">{refusalWords(stop)}</p>
        </ShareFrame>
      )
    case "signed_out":
    case "username_needed":
      return (
        <AccountNeeded
          signedOut={stop.kind === "signed_out"}
          gatewayId={gatewayId}
          onClose={onClose}
        />
      )
  }
}

function AccountNeeded({
  signedOut,
  gatewayId,
  onClose,
}: {
  signedOut: boolean
  gatewayId: string
  onClose: () => void
}) {
  return (
    <ShareFrame
      title={signedOut ? "Sign in to publish" : "Choose a username to publish"}
      onClose={onClose}
      footer={
        <>
          <FrameCancel onClick={onClose} />
          <Button
            variant="inverse"
            size="30"
            onClick={() => {
              onClose()
              openSettings("accounts", gatewayId)
            }}
          >
            {signedOut ? "Sign in with Nessa" : "Open Accounts"}
          </Button>
        </>
      }
    >
      <p className="publish-lead">
        {signedOut
          ? "Publishing uses your free Nessa Cloud account. Your chats and files stay on this computer."
          : "Your username is part of every address you publish at."}
      </p>
    </ShareFrame>
  )
}

const pausedLead: Readonly<Record<ReturnType<typeof pausedFor>, string>> = {
  everyone: "Nessa has paused publishing for everyone right now. Try again later.",
  account: "Nessa has paused publishing for your account.",
  unsaid: "Nessa has paused publishing.",
}

function Paused({
  reason,
  onClose,
}: {
  reason: ReturnType<typeof pausedFor>
  onClose: () => void
}) {
  return (
    <ShareFrame
      title="Publishing is paused"
      onClose={onClose}
      footer={<FrameCancel label="Close" onClick={onClose} />}
    >
      <p className="publish-lead">
        {pausedLead[reason]} What you already published stays online.
      </p>
      {reason === "everyone" ? null : (
        <a className="publish-text" href={support}>
          Contact support
        </a>
      )}
    </ShareFrame>
  )
}

function AtTheLimit({
  source,
  gatewayId,
  name,
  stop,
  onClose,
  onDelete,
}: {
  source: PublishSource
  gatewayId: string
  name: string
  stop: LimitReached
  onClose: () => void
  onDelete: (pageId: string) => void
}) {
  const now = useNow(60_000)
  const { most } = stop
  const help = limitHelp(stop)
  const { read } = useHeld<readonly PageSummary[]>(`published-pages:${gatewayId}`, {
    read: () =>
      everyRow(async (after) => {
        const { pages, next } = await source.pages(gatewayId, after)
        return { rows: pages, next }
      }),
    follow: (changed) => source.follow(changed),
  })
  return (
    <ShareFrame
      title={
        most === undefined
          ? "You can’t publish more"
          : `You’ve published ${most} of ${most}`
      }
      onClose={onClose}
      footer={
        <>
          <FrameCancel onClick={onClose} />
          <Button variant="inverse" size="30" disabled>
            Continue
          </Button>
        </>
      }
    >
      <p className="publish-lead">
        Delete one to make room for {name}.{help ? ` ${help}` : ""}
      </p>
      <ReadShown read={read}>
        {(pages) => (
          <ul className="publish-rows">
            {pages
              .filter(({ yourRole }) => yourRole === "owner")
              .reverse()
              .map((page) => (
                <li key={page.pageId} className="publish-row">
                  <span className="publish-row-text">
                    <span className="publish-row-name">{page.name}</span>
                    <small>
                      {page.kind === "app" ? "App" : "Doc"}
                      {page.publishedAt === undefined
                        ? ""
                        : ` · Published ${ago(page.publishedAt, now)}`}
                    </small>
                  </span>
                  <Button
                    variant="tinted"
                    size="28"
                    aria-label={`Delete ${page.name}…`}
                    onClick={() => onDelete(page.pageId)}
                  >
                    Delete…
                  </Button>
                </li>
              ))}
          </ul>
        )}
      </ReadShown>
    </ShareFrame>
  )
}

export function NotPublished({
  sharing,
  page,
  clash,
  onClose,
}: {
  sharing: Sharing
  page: PublishedPage
  clash: PageClash | null
  onClose: () => void
}) {
  const { pageId, change: over, releaseId, liveVersion, name } = page
  const step = updateStep({ page, clash })
  const ready = step.kind === "ready" ? step : undefined
  const busy = isBusy(sharing)
  const sent = openChange(sharing.change)?.kind
  return (
    <ShareFrame
      title={`${name} isn’t published`}
      onClose={onClose}
      footer={
        <>
          <FrameCancel label="Close" onClick={onClose} />
          {releaseId === undefined ? null : (
            <Button
              variant={ready ? "tinted" : "inverse"}
              size="30"
              disabled={busy}
              onClick={() => sharing.send({ kind: "make_live", pageId, releaseId, over })}
            >
              {sent === "make_live"
                ? "Publishing…"
                : ready && liveVersion !== undefined
                  ? `Publish version ${liveVersion}`
                  : "Publish again"}
            </Button>
          )}
          {ready ? (
            <Button
              variant="inverse"
              size="30"
              disabled={busy}
              onClick={() => sharing.send(ready.publish)}
            >
              {sent === "update" ? "Publishing…" : `Publish version ${ready.version}`}
            </Button>
          ) : null}
        </>
      }
    >
      <p className="publish-lead">
        {page.state === "unpublished"
          ? "Its page has no version online yet."
          : "Its page was taken down. You can publish it again at the same address."}
        {page.artifact ? " Your own copy is still here." : ""}
      </p>
      <SharingNote sharing={sharing} />
    </ShareFrame>
  )
}

export function PageStopped({
  page,
  onClose,
}: {
  page: PublishedPage
  onClose: () => void
}) {
  return (
    <ShareFrame
      title={`${page.name} was stopped`}
      onClose={onClose}
      footer={<FrameCancel label="Close" onClick={onClose} />}
    >
      <p className="publish-lead">
        Nessa stopped this page, so nobody can open it.
        {page.artifact ? " Your own copy is still here." : ""}
      </p>
      <a className="publish-text" href={support}>
        Contact support
      </a>
    </ShareFrame>
  )
}
