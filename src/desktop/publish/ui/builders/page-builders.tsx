import { useEffect, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { ReadFailure } from "../../../teams/ui/read-failure"
import type { Brought } from "../../model/bring"
import {
  buildersOf,
  clashStep,
  draftStep,
  isMissingHere,
  mayBuild,
  mayInvite,
  nextDraft,
  type Building,
} from "../../model/building"
import type { PublishedPage } from "../../model/page"
import type { PagePerson } from "../../model/people"
import { draftName } from "./draft-bar"
import { isBusy, PressNote } from "./press-note"
import { useBroughtOnce, useBuilding, useEveryone } from "./use-building"
import "./builders.css"

export function PageBuilders({
  page,
  onMerge,
  onOpenLink,
  onOpenArtifact,
}: {
  page: PublishedPage
  onMerge: () => void
  onOpenLink: (url: string) => void
  onOpenArtifact: (brought: Brought) => void
}) {
  const { pageId } = page
  const { read, change, send, retry } = useEveryone(pageId)
  const isOwner = mayInvite(page)
  if (read.kind === "failed")
    return (
      <div className="building-unread">
        <ReadFailure text="Builders couldn’t be read." retry={read.retry} />
      </div>
    )
  return (
    <div className="building-page">
      {isOwner ? (
        <Invite
          isBusy={isBusy(change)}
          isDone={change.kind === "none"}
          onInvite={(email) => send({ kind: "invite", pageId, email, role: "build" })}
        />
      ) : null}
      <PressNote change={change} retry={retry} />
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
                      isBusy: isBusy(change) || change.kind === "unsure",
                      onRemove: () =>
                        send({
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
      <Drafts
        pageId={pageId}
        onMerge={onMerge}
        onOpenLink={onOpenLink}
        onOpenArtifact={onOpenArtifact}
      />
    </div>
  )
}

function Invite({
  isBusy,
  isDone,
  onInvite,
}: {
  isBusy: boolean
  isDone: boolean
  onInvite: (email: string) => boolean
}) {
  const [email, setEmail] = useState("")
  const sent = useRef(false)
  useEffect(() => {
    if (!sent.current || !isDone) return
    sent.current = false
    setEmail("")
  }, [isDone])
  const isEmail = /^\S+@\S+$/.test(email.trim())
  return (
    <form
      className="building-field"
      onSubmit={(event) => {
        event.preventDefault()
        if (isEmail && !isBusy) sent.current = onInvite(email.trim())
      }}
    >
      <input
        type="email"
        aria-label="Invite a builder by email"
        placeholder="Invite by email"
        value={email}
        readOnly={isBusy}
        onChange={(event) => setEmail(event.target.value)}
      />
      <Button type="submit" variant="inverse" size="28" disabled={!isEmail || isBusy}>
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
  builder: { name, role, state, here },
  isBusy = false,
  onRemove,
}: {
  builder: PagePerson
  isBusy?: boolean
  onRemove?: () => void
}) {
  return (
    <li className="building-row">
      <RandomAvatar className="building-avatar" seed={name} name={name} />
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
  const { read, change, send, retry } = useBuilding(pageId)
  const getting = useBroughtOnce(onOpenArtifact)
  if (read.kind !== "read" || !mayBuild(read.value.page)) return null
  const building = read.value
  const { page } = building
  if (isMissingHere(building)) return <GetApp page={page} getting={getting} />
  const step = draftStep(page)
  const mustMerge = needsMerge(building)
  const next = mustMerge ? undefined : nextDraft(page)
  const isWaiting = isBusy(change) || change.kind === "unsure"
  if (step.kind === "none" && !next && !mustMerge && change.kind === "none") return null
  return (
    <>
      <div className="building-foot">
        <span>
          {step.kind === "none"
            ? mustMerge
              ? "Someone published while you were working."
              : next
                ? `Version ${next.version} isn’t published yet.`
                : null
            : step.kind === "old"
              ? `${draftName(step.draft)} is older than what people see.`
              : `${draftName(step.draft)} is open for testing.`}
        </span>
        {step.kind === "none" ? null : (
          <button
            type="button"
            className="building-text"
            disabled={isWaiting}
            onClick={() =>
              send({ kind: "close_draft", pageId, releaseId: step.draft.releaseId })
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
            onClick={() => send(next)}
          >
            {step.kind === "none" ? "Test it first" : "Update draft"}
          </Button>
        ) : null}
        {step.kind === "open" ? (
          <Button variant="tinted" size="28" onClick={() => onOpenLink(step.draft.url)}>
            Open draft
          </Button>
        ) : null}
      </div>
      <PressNote change={change} retry={retry} />
    </>
  )
}

function needsMerge(building: Building): boolean {
  const { kind } = clashStep(building)
  return kind !== "settled" && kind !== "merged"
}

function GetApp({
  page: { pageId, artifact },
  getting: { change, send, retry },
}: {
  page: PublishedPage
  getting: ReturnType<typeof useBroughtOnce>
}) {
  return (
    <>
      <div className="building-foot">
        <span>
          {artifact
            ? "The version people see isn’t on this computer."
            : "This app isn’t on this computer yet."}
        </span>
        <Button
          variant="inverse"
          size="28"
          disabled={isBusy(change)}
          onClick={() =>
            change.kind === "unsure" ? retry() : send({ kind: "live", pageId })
          }
        >
          {change.kind === "unsure"
            ? "Try again"
            : isBusy(change)
              ? "Getting it…"
              : "Get the app"}
        </Button>
      </div>
      <PressNote change={change} />
    </>
  )
}
