import { useEffect, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { ReadFailure } from "../../../teams/ui/read-failure"
import type { HeldChange } from "../../../cloud/model/held"
import type { Brought } from "../../model/bring"
import {
  buildersOf,
  clashStep,
  draftStep,
  hasInvited,
  isMissingHere,
  mayBuild,
  mayInvite,
  nextDraft,
  type Building,
} from "../../model/building"
import type { PageChange } from "../../model/page-change"
import type { PublishedPage } from "../../model/page"
import type { PagePerson } from "../../model/people"
import { draftName } from "./draft-bar"
import { isBusy, PressNote } from "./press-note"
import { useBroughtOnce, useBuilding, useEveryone } from "./use-building"
import "./builders.css"

interface PageBuildersProps {
  page: PublishedPage
  onMerge: () => void
  onOpenLink: (url: string) => void
  onOpenArtifact: (brought: Brought) => void
}

export function PageBuilders(props: PageBuildersProps) {
  return <Builders key={props.page.pageId} {...props} />
}

function Builders({ page, onMerge, onOpenLink, onOpenArtifact }: PageBuildersProps) {
  const { pageId } = page
  const { read, change, press, note } = useEveryone(pageId)
  const isOwner = mayInvite(page)
  return (
    <div className="building-page">
      {read.kind === "failed" ? (
        <div className="building-unread">
          <ReadFailure text="Builders couldn’t be read." retry={read.retry} />
        </div>
      ) : (
        <>
          {isOwner ? (
            <Invite
              change={change}
              people={read.kind === "read" ? read.value : []}
              onInvite={(email) =>
                press({ kind: "invite", pageId, email, role: "build" })
              }
            />
          ) : null}
          <PressNote note={note} />
          <ul
            className="building-rows"
            aria-label="Builders"
            aria-busy={read.kind === "reading"}
          >
            {read.kind === "read"
              ? buildersOf(read.value).map((builder) => (
                  <Builder
                    key={builder.personId}
                    builder={builder}
                    {...(isOwner && builder.role !== "owner"
                      ? {
                          isBusy: isBusy(change),
                          onRemove: () =>
                            press({
                              kind: "remove_person",
                              pageId,
                              personId: builder.personId,
                              overPerson: builder.change,
                            }),
                        }
                      : {})}
                  />
                ))
              : null}
          </ul>
        </>
      )}
      <Drafts
        pageId={pageId}
        onMerge={onMerge}
        onOpenLink={onOpenLink}
        onOpenArtifact={onOpenArtifact}
      />
    </div>
  )
}

type InviteChange = Extract<PageChange, { kind: "invite" }>

function Invite({
  change,
  people,
  onInvite,
}: {
  change: HeldChange<PageChange>
  people: readonly PagePerson[]
  onInvite: (email: string) => boolean
}) {
  const [email, setEmail] = useState("")
  const asked = useRef<{
    readonly invite: InviteChange
    readonly isDone: boolean
  } | null>(null)
  useEffect(() => {
    if (change.kind !== "none") {
      asked.current =
        change.kind !== "refused" && change.change.kind === "invite"
          ? { invite: change.change, isDone: change.kind === "confirming" }
          : null
      return
    }
    if (!asked.current) return
    const { invite, isDone } = asked.current
    asked.current = null
    if (isDone || hasInvited(people, invite))
      setEmail((typed) => (typed.trim() === invite.email ? "" : typed))
  }, [change, people])
  const isWaiting = isBusy(change)
  const isEmail = /^\S+@\S+$/.test(email.trim())
  return (
    <form
      className="building-field"
      onSubmit={(event) => {
        event.preventDefault()
        if (isEmail && !isWaiting) onInvite(email.trim())
      }}
    >
      <input
        type="email"
        aria-label="Invite a builder by email"
        placeholder="Invite by email"
        value={email}
        readOnly={isWaiting}
        onChange={(event) => setEmail(event.target.value)}
      />
      <Button type="submit" variant="inverse" size="28" disabled={!isEmail || isWaiting}>
        Invite
      </Button>
    </form>
  )
}

const standing: Readonly<Record<PagePerson["state"], string>> = {
  joined: "Can build",
  invited: "Invited",
  waiting_for_key: "Waiting for you to approve them",
}

function Builder({
  builder: { personId, name, role, state, here },
  isBusy = false,
  onRemove,
}: {
  builder: PagePerson
  isBusy?: boolean
  onRemove?: () => void
}) {
  return (
    <li className="building-row">
      <RandomAvatar className="building-avatar" seed={personId} name={name} />
      <span className="building-row-text">
        <span className="building-row-name">{name}</span>
        <small>
          {role === "owner"
            ? "Owner"
            : state === "joined" && here
              ? "Here now"
              : standing[state]}
        </small>
      </span>
      {onRemove ? (
        <button
          type="button"
          className="building-text"
          aria-label={`Remove ${name}`}
          disabled={isBusy}
          onClick={onRemove}
        >
          Remove
        </button>
      ) : null}
    </li>
  )
}

function Drafts({
  pageId,
  onMerge,
  onOpenLink,
  onOpenArtifact,
}: {
  pageId: string
  onMerge: () => void
  onOpenLink: (url: string) => void
  onOpenArtifact: (brought: Brought) => void
}) {
  const { read, change, press, note } = useBuilding(pageId)
  const getting = useBroughtOnce(onOpenArtifact)
  if (read.kind === "failed")
    return (
      <div className="building-unread">
        <ReadFailure text="Drafts couldn’t be read." retry={read.retry} />
      </div>
    )
  if (read.kind !== "read" || !mayBuild(read.value.page)) return null
  const building = read.value
  const { page } = building
  const isMissing = isMissingHere(building)
  const getApp =
    isMissing || (getting.change.kind !== "none" && getting.change.kind !== "refused") ? (
      <GetApp page={page} isMissing={isMissing} getting={getting} />
    ) : null
  if (isMissing)
    return (
      <>
        {getApp}
        <PressNote note={note} />
      </>
    )
  const step = draftStep(page)
  const mustMerge = needsMerge(building)
  const next = mustMerge ? undefined : nextDraft(page)
  const isWaiting = isBusy(change)
  if (step.kind === "none" && !next && !mustMerge)
    return (
      <>
        {getApp}
        <PressNote note={note} />
      </>
    )
  return (
    <>
      {getApp}
      <div className="building-foot">
        <span>
          {step.kind === "none"
            ? next
              ? `Version ${next.version} isn’t published yet.`
              : "Someone published while you were working."
            : step.kind === "old"
              ? `${draftName(step.draft)} is older than what people see.`
              : `${draftName(step.draft)} is open for testing.`}
        </span>
        <div className="building-actions">
          {step.kind === "none" ? null : (
            <button
              type="button"
              className="building-text"
              disabled={isWaiting}
              onClick={() =>
                press({ kind: "close_draft", pageId, releaseId: step.draft.releaseId })
              }
            >
              Close draft
            </button>
          )}
          {mustMerge ? (
            <Button variant="tinted" size="28" onClick={onMerge}>
              Merge…
            </Button>
          ) : next ? (
            <Button
              variant="tinted"
              size="28"
              disabled={isWaiting}
              onClick={() => press(next)}
            >
              {step.kind === "none"
                ? "Test it first"
                : step.draft.version === undefined
                  ? "Replace draft"
                  : "Update draft"}
            </Button>
          ) : null}
          {step.kind === "open" ? (
            <Button variant="tinted" size="28" onClick={() => onOpenLink(step.draft.url)}>
              Open draft
            </Button>
          ) : null}
        </div>
      </div>
      <PressNote note={note} />
    </>
  )
}

function needsMerge(building: Building): boolean {
  const { kind } = clashStep(building)
  return kind !== "settled" && kind !== "merged"
}

function GetApp({
  page: { pageId, artifact },
  isMissing,
  getting: { change, press, note },
}: {
  page: PublishedPage
  isMissing: boolean
  getting: ReturnType<typeof useBroughtOnce>
}) {
  return (
    <>
      <div className="building-foot">
        <span>
          {!isMissing
            ? "Getting this app didn’t finish."
            : artifact
              ? "The version people see isn’t on this computer."
              : "This app isn’t on this computer yet."}
        </span>
        <Button
          variant="inverse"
          size="28"
          disabled={isBusy(change)}
          onClick={() => press({ kind: "live", pageId })}
        >
          {change.kind === "unsure"
            ? "Try again"
            : isBusy(change)
              ? "Getting it…"
              : "Get the app"}
        </Button>
      </div>
      <PressNote note={note} isRetriedBelow />
    </>
  )
}
