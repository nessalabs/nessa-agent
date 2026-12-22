import { useEffect, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Checkbox } from "@nessa-ui/react/checkbox"
import { maySend, type CloudRefusal } from "../../cloud"
import type { PublishedPage } from "../model/page"
import type { PagePerson } from "../model/people"
import {
  accessFixed,
  afterGoingPrivate,
  nextStepToPrivate,
  openChange,
  type GoingPrivate as Going,
} from "../model/share"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import { AddressField } from "./address-field"
import { SharingNote, isBusy, isMoving } from "./change-note"
import { useAddress } from "./first-publish"
import { useKeyFirst } from "./key-first"
import { PersonAvatar } from "./person-row"
import { FrameCancel, ShareFrame } from "./share-frame"
import { refusalWords } from "./refusal-words"
import type { Sharing } from "./use-sharing"

const backOnline = "It goes back online."

function Fixed({ why }: { why: CloudRefusal | undefined }) {
  return why ? (
    <p className="publish-problem" role="alert">
      {refusalWords(why)}
    </p>
  ) : null
}

interface ModeAskProps {
  readonly sharing: Sharing
  readonly page: PublishedPage
  readonly people: readonly PagePerson[] | null
  readonly onDone: () => void
}

export function GoPublic({ sharing, page, onDone }: Omit<ModeAskProps, "people">) {
  const { field, good, aboutAddress } = useAddress(sharing, page.address)
  const busy = isBusy(sharing)
  const { pageId, name, change: over, kind } = page
  const fixed = accessFixed(page)
  const isPublic = page.access === "public"
  useEffect(() => {
    if (isPublic) onDone()
  }, [isPublic, onDone])
  const aside = () => {
    sharing.dismiss()
    onDone()
  }
  return (
    <ShareFrame
      title={`Make ${name} public?`}
      onClose={aside}
      footer={
        <>
          <FrameCancel sharing={sharing} onClick={aside} />
          <Button
            variant="inverse"
            size="30"
            disabled={busy || !good || fixed !== undefined}
            onClick={() =>
              sharing.send({ kind: "make_public", pageId, name: field.name, over })
            }
          >
            {isMoving(sharing) ? "Making it public…" : "Make public"}
          </Button>
        </>
      }
    >
      <p className="publish-lead">
        {kind === "doc"
          ? "Anyone with the link will be able to read it, without an account. Comments stay private, and only people you add can edit."
          : "Anyone with the link will be able to open it, without an account, and read its code."}{" "}
        The page keeps only the version people see now.
        {page.state === "down" ? ` ${backOnline}` : ""}
      </p>
      <Fixed why={fixed} />
      <AddressField {...field} disabled={busy} />
      {aboutAddress ? null : <SharingNote sharing={sharing} />}
    </ShareFrame>
  )
}

const nobodyKnown: readonly PagePerson[] = []

export function GoPrivate({ sharing, page, people: known, onDone }: ModeAskProps) {
  const people = known ?? nobodyKnown
  const [leftOut, setLeftOut] = useState<readonly string[]>([])
  const [going, setGoing] = useState<Going | null>(null)
  const { change, send, dismiss } = sharing
  const next = nextStepToPrivate(page, people, leftOut)
  const isDone = next.kind === "done" && maySend(change)
  useEffect(() => {
    if (!going) return
    const after = afterGoingPrivate(going, page, people, change.kind)
    if (after.kind === "wait") return
    if (after.kind === "send") send(after.change)
    else setGoing(null)
  }, [going, page, people, change.kind, send])
  useEffect(() => {
    if (isDone) onDone()
  }, [isDone, onDone])
  const isElsewhere =
    page.access === "private" && openChange(change)?.kind !== "make_private"
  const others = people.filter((each) => each.role !== "owner")
  const aside = () => {
    setGoing(null)
    dismiss()
    onDone()
  }
  const start = () => {
    if (next.kind === "send" && send(next.change)) setGoing({ leftOut })
  }
  const keyFirst = useKeyFirst(parseQualifiedId(page.pageId).gatewayId, start)
  const busy = keyFirst.isAsking || going !== null || isBusy(sharing)
  return (
    <ShareFrame
      title={`Make ${page.name} private?`}
      onClose={aside}
      footer={
        <>
          <FrameCancel sharing={sharing} onClick={aside} />
          <Button
            variant="inverse"
            size="30"
            disabled={busy || next.kind !== "send"}
            onClick={page.access === "public" ? keyFirst.start : start}
          >
            {isElsewhere
              ? isMoving(sharing)
                ? "Removing…"
                : "Remove them"
              : going !== null && isMoving(sharing)
                ? "Making it private…"
                : "Make private"}
          </Button>
        </>
      }
    >
      <p className="publish-lead">
        {isElsewhere
          ? "This page was just made private somewhere else."
          : "The public link stops working, and the page keeps only the version people see now. Copies people already made stay with them."}
        {page.state === "down" ? ` ${backOnline}` : ""}
        {known === null ? " People already on the page keep access." : ""}
        {others.length > 0 ? " Who keeps access?" : ""}
      </p>
      <div className="publish-rows publish-keep">
        {others.map(({ personId, name }) => (
          <label key={personId} className="publish-row">
            <PersonAvatar person={{ personId, name }} />
            <span className="publish-row-name">{name}</span>
            <Checkbox
              aria-label={name}
              checked={!leftOut.includes(personId)}
              disabled={busy}
              onChange={(event) => {
                const keep = event.currentTarget.checked
                setLeftOut((now) =>
                  keep ? now.filter((id) => id !== personId) : [...now, personId],
                )
              }}
            />
          </label>
        ))}
      </div>
      <Fixed why={next.kind === "cannot" ? next.why : undefined} />
      <SharingNote
        sharing={sharing}
        onAside={() => {
          setGoing(null)
          dismiss()
        }}
      />
      {keyFirst.step}
    </ShareFrame>
  )
}
