import { useEffect, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Checkbox } from "@nessa-ui/react/checkbox"
import type { PublishedPage } from "../model/page"
import type { PagePerson } from "../model/people"
import {
  afterGoingPrivate,
  nextStepToPrivate,
  type GoingPrivate as Going,
} from "../model/share"
import { AddressField } from "./address-field"
import { ChangeNote, isBusy, isMoving } from "./change-note"
import { useAddress } from "./first-publish"
import { PersonAvatar } from "./person-row"
import { FrameCancel, ShareFrame } from "./share-frame"
import type { Sharing } from "./use-sharing"

interface ModeAskProps {
  readonly sharing: Sharing
  readonly page: PublishedPage
  readonly people: readonly PagePerson[]
  readonly onDone: () => void
}

export function GoPublic({ sharing, page, onDone }: Omit<ModeAskProps, "people">) {
  const { field, good } = useAddress(sharing, page.address)
  const busy = isBusy(sharing)
  const { pageId, name, change: over, kind } = page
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
          <FrameCancel onClick={aside} />
          <Button
            variant="inverse"
            size="30"
            disabled={busy || !good}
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
          ? "Anyone with the link will be able to read it, without an account. Earlier versions and comments stay private, and only people you add can edit."
          : "Anyone with the link will be able to open it, without an account, and read its code. Earlier versions stay private."}
      </p>
      <AddressField {...field} disabled={busy} />
      {field.taken ? null : (
        <ChangeNote
          change={sharing.change}
          onRetry={sharing.retry}
          onAside={sharing.dismiss}
        />
      )}
    </ShareFrame>
  )
}

export function GoPrivate({ sharing, page, people, onDone }: ModeAskProps) {
  const [leftOut, setLeftOut] = useState<readonly string[]>([])
  const [going, setGoing] = useState<Going | null>(null)
  const { change, send, dismiss } = sharing
  const isPrivate = page.access === "private"
  useEffect(() => {
    if (!going) return
    const next = afterGoingPrivate(going, page, people, change.kind)
    if (next.kind === "send") send(next.change)
    if (next.kind === "stop") setGoing(null)
  }, [going, page, people, change.kind, send])
  useEffect(() => {
    if (isPrivate && !going) onDone()
  }, [isPrivate, going, onDone])
  const busy = going !== null || isBusy(sharing)
  const others = people.filter((each) => each.role !== "owner")
  const aside = () => {
    setGoing(null)
    dismiss()
    onDone()
  }
  const start = () => {
    const first = nextStepToPrivate(page, people, leftOut)
    if (first && send(first)) setGoing({ leftOut })
  }
  return (
    <ShareFrame
      title={`Make ${page.name} private?`}
      onClose={aside}
      footer={
        <>
          <FrameCancel onClick={aside} />
          <Button variant="inverse" size="30" disabled={busy} onClick={start}>
            {going !== null && isMoving(sharing) ? "Making it private…" : "Make private"}
          </Button>
        </>
      }
    >
      <p className="publish-lead">
        The public link stops working. Copies people already made stay with them.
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
      <ChangeNote
        change={change}
        onRetry={sharing.retry}
        onAside={() => {
          setGoing(null)
          dismiss()
        }}
      />
    </ShareFrame>
  )
}
