import { Button } from "@nessa-ui/react/button"
import { useNow } from "../../../clock"
import { useHeld, type CloudLimit } from "../../cloud"
import { openSettings } from "../../settings"
import { ago } from "../../workspace/model/decisions"
import type { PublishSource } from "../application/ports"
import type { PageSummary, PublishedPage, PublishStop } from "../model/page"
import { ChangeNote, isBusy, isMoving } from "./change-note"
import { ReadShown } from "./read-shown"
import { FrameCancel, ShareFrame } from "./share-frame"
import { everyRow, type Sharing } from "./use-sharing"

const support = "mailto:support@nessalabs.com"

export function Stop({
  source,
  stop,
  name,
  onClose,
  onDelete,
}: {
  source: PublishSource
  stop: PublishStop
  name: string
  onClose: () => void
  onDelete: (pageId: string) => void
}) {
  switch (stop.kind) {
    case "paused":
      return <Paused onClose={onClose} />
    case "limit_reached":
      return stop.limit === "published_pages" ? (
        <AtTheLimit {...{ source, name, onClose, onDelete }} most={stop.most} />
      ) : (
        <ShareFrame
          title={`${name} can’t be published now`}
          onClose={onClose}
          footer={<FrameCancel label="Close" onClick={onClose} />}
        >
          <p className="publish-lead">{limitWords(stop.limit, stop.most)}</p>
        </ShareFrame>
      )
    case "signed_out":
    case "username_needed":
      return <AccountNeeded signedOut={stop.kind === "signed_out"} onClose={onClose} />
  }
}

function limitWords(limit: CloudLimit, most: number | undefined): string {
  return limit === "publishes_today"
    ? `You’ve published ${most ?? "many"} times today. You can publish again tomorrow.`
    : "This is over what your Nessa Cloud plan allows."
}

function AccountNeeded({
  signedOut,
  onClose,
}: {
  signedOut: boolean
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
              openSettings("accounts")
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

function Paused({ onClose }: { onClose: () => void }) {
  return (
    <ShareFrame
      title="Publishing is paused"
      onClose={onClose}
      footer={<FrameCancel label="Close" onClick={onClose} />}
    >
      <p className="publish-lead">
        Nessa has paused publishing for your account. What you already published stays
        online.
      </p>
      <a className="publish-text" href={support}>
        Contact support
      </a>
    </ShareFrame>
  )
}

function AtTheLimit({
  source,
  name,
  most,
  onClose,
  onDelete,
}: {
  source: PublishSource
  name: string
  most: number | undefined
  onClose: () => void
  onDelete: (pageId: string) => void
}) {
  const now = useNow(60_000)
  const { read } = useHeld<readonly PageSummary[]>("published-pages", {
    read: () =>
      everyRow(async (after) => {
        const { pages, next } = await source.pages(after)
        return { rows: pages, ...(next === undefined ? {} : { next }) }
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
        Delete one to make room for {name}. Your own copy stays in your Library.
      </p>
      <ReadShown read={read}>
        {(pages) => (
          <ul className="publish-rows">
            {[...pages].reverse().map((page) => (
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
  onClose,
}: {
  sharing: Sharing
  page: PublishedPage
  onClose: () => void
}) {
  const { pageId, change: over, ready, releaseId, name } = page
  const again = () => {
    if (ready) sharing.send({ kind: "update", pageId, version: ready.version, over })
    else if (releaseId !== undefined)
      sharing.send({ kind: "make_live", pageId, releaseId, over })
  }
  const mayPublish = ready !== undefined || releaseId !== undefined
  return (
    <ShareFrame
      title={`${name} isn’t published`}
      onClose={onClose}
      footer={
        <>
          <FrameCancel label="Close" onClick={onClose} />
          {mayPublish ? (
            <Button
              variant="inverse"
              size="30"
              disabled={isBusy(sharing)}
              onClick={again}
            >
              {isMoving(sharing) ? "Publishing…" : "Publish again"}
            </Button>
          ) : null}
        </>
      }
    >
      <p className="publish-lead">
        Its page was taken down. Your own copy is still here, and you can publish it again
        at the same address.
      </p>
      <ChangeNote
        change={sharing.change}
        onRetry={sharing.retry}
        onAside={sharing.dismiss}
      />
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
        Nessa stopped this page, so nobody can open it. Your own copy is still here.
      </p>
      <a className="publish-text" href={support}>
        Contact support
      </a>
    </ShareFrame>
  )
}
