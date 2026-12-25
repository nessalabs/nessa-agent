import { useEffect, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { ReadFailure } from "../../../teams/ui/read-failure"
import type { HeldChange } from "../../../cloud/model/held"
import { refusalOf } from "../../../cloud/model/refusal"
import type { Brought } from "../../model/bring"
import {
  buildersOf,
  clashStep,
  draftStep,
  hasInvited,
  isBuilding,
  isMissingHere,
  mayBuild,
  mayInvite,
  nextDraft,
  type Building,
} from "../../model/building"
import type { PageChange } from "../../model/page-change"
import type { PublishedPage } from "../../model/page"
import type { PagePerson } from "../../model/people"
import { PersonRow } from "../person-row"
import { draftName } from "./draft-bar"
import { isBusy, PressNote } from "./press-note"
import type { Sharing } from "../use-sharing"
import { useBroughtOnce, useBuilding, useEveryone } from "./use-building"
import "../publish.css"
import "./builders.css"

interface PageBuildersProps {
  sharing: Sharing
  page: PublishedPage
  onMerge: () => void
  onOpenLink: (url: string) => void
  onOpenArtifact: (brought: Brought) => void
}

export function PageBuilders(props: PageBuildersProps) {
  return <Builders key={props.page.pageId} {...props} />
}

function Builders({
  sharing,
  page,
  onMerge,
  onOpenLink,
  onOpenArtifact,
}: PageBuildersProps) {
  const { pageId } = page
  const { read, change, isWaiting, press, note } = useEveryone(sharing)
  const isOwner = mayInvite(page)
  const held = sharing.change
  const isDraftsNote = held.kind !== "none" && isBuilding(held.change)
  return (
    <div className="building-page">
      {read.kind === "failed" && refusalOf(read.error).kind === "not_available" ? (
        <p className="publish-lead">Inviting builders isn’t available yet.</p>
      ) : read.kind === "failed" ? (
        <div className="building-unread">
          <ReadFailure text="Builders couldn’t be read." retry={read.retry} />
        </div>
      ) : (
        <>
          {isOwner ? (
            <Invite
              change={change}
              isWaiting={isWaiting}
              people={read.kind === "read" ? read.value : []}
              onInvite={(email) =>
                press({ kind: "invite", pageId, email, role: "build" })
              }
            />
          ) : null}
          <PressNote note={isDraftsNote ? undefined : note} />
          <ul
            className="publish-rows"
            aria-label="Builders"
            aria-busy={read.kind === "reading"}
          >
            {read.kind === "read"
              ? buildersOf(read.value).map((builder) => (
                  <PersonRow
                    key={builder.personId}
                    person={builder}
                    {...(isOwner && builder.role !== "owner"
                      ? {
                          disabled: isWaiting,
                          onRemove: () =>
                            press({
                              kind: "remove_person",
                              pageId,
                              personId: builder.personId,
                              overPerson: builder.revision,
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
        sharing={sharing}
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
  isWaiting,
  people,
  onInvite,
}: {
  change: HeldChange<PageChange>
  isWaiting: boolean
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
  const isEmail = /^\S+@\S+$/.test(email.trim())
  return (
    <form
      className="publish-field"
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

function Drafts({
  sharing,
  pageId,
  onMerge,
  onOpenLink,
  onOpenArtifact,
}: {
  sharing: Sharing
  pageId: string
  onMerge: () => void
  onOpenLink: (url: string) => void
  onOpenArtifact: (brought: Brought) => void
}) {
  const { read, isWaiting, press, note: said } = useBuilding(sharing)
  const note = said?.about === "press" ? said : undefined
  const getting = useBroughtOnce(onOpenArtifact)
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
              className="publish-text"
              disabled={isWaiting}
              onClick={() =>
                press({ kind: "close_draft", pageId, releaseId: step.draft.releaseId })
              }
            >
              Close draft
            </button>
          )}
          {mustMerge ? (
            <Button variant="tinted" size="28" disabled={isWaiting} onClick={onMerge}>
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
  page: { pageId, artifact, access },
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
          onClick={() => press({ kind: "live", pageId, access })}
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
