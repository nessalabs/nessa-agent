import { useEffect, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Checkbox } from "@nessa-ui/react/checkbox"
import { maySend, type CloudRefusal } from "../../cloud"
import { linkToSend, type PageAccess, type PublishedPage } from "../model/page"
import type { PagePerson } from "../model/people"
import { accessFixed, nextStepToPrivate, openChange } from "../model/share"
import { parseQualifiedId } from "../../workspace/model/gateway-id"
import { AddressField } from "./address-field"
import { SharingNote, isBusy, isMoving } from "./change-note"
import { useAddress } from "./first-publish"
import { waitingForKey, useKeyFirst } from "../../account-key/ui/key-first"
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

export type Asked = PageAccess | "new_link"

interface ModeAskProps {
  readonly sharing: Sharing
  readonly page: PublishedPage
  readonly people: readonly PagePerson[] | null
  readonly onDone: () => void
}

export function AccessAsk({ asked, ...ask }: ModeAskProps & { asked: Asked }) {
  switch (asked) {
    case "public":
      return <GoPublic {...ask} />
    case "link":
      return <GoLinkOnly {...ask} />
    case "private":
      return <GoPrivate {...ask} />
    case "new_link":
      return <NewLink {...ask} />
  }
}

function NewLink({ sharing, page, onDone }: Omit<ModeAskProps, "people">) {
  const { pageId, name, change: over } = page
  const link = linkToSend(page)
  const [before] = useState({ link, over })
  const [isSent, setIsSent] = useState(false)
  const isAnswered = isSent && sharing.change.kind === "none" && over !== before.over
  const isReplaced = link === undefined ? isAnswered : link !== before.link
  useEffect(() => {
    if (isReplaced) onDone()
  }, [isReplaced, onDone])
  const aside = () => {
    sharing.dismiss()
    onDone()
  }
  return (
    <ShareFrame
      title={`Make a new link for ${name}?`}
      onClose={aside}
      footer={
        <>
          <FrameCancel sharing={sharing} onClick={aside} />
          <Button
            variant="inverse"
            size="30"
            disabled={isBusy(sharing)}
            onClick={() => {
              setIsSent(true)
              void sharing.send({ kind: "renew_link", pageId, over })
            }}
          >
            {isMoving(sharing) ? "Making a new link…" : "Make new link"}
          </Button>
        </>
      }
    >
      <p className="publish-lead">
        The link you have now stops working, so send the new one to everyone who should
        still have it. People you added keep access.
      </p>
      <SharingNote sharing={sharing} />
    </ShareFrame>
  )
}

function GoLinkOnly({ sharing, page, onDone }: Omit<ModeAskProps, "people">) {
  const { pageId, name, change: over, kind, access } = page
  const fixed = accessFixed(page)
  const isLinkOnly = access === "link"
  useEffect(() => {
    if (isLinkOnly) onDone()
  }, [isLinkOnly, onDone])
  const start = () => void sharing.send({ kind: "make_link_only", pageId, over })
  const keyFirst = useKeyFirst(parseQualifiedId(pageId).gatewayId, start)
  const aside = () => {
    sharing.dismiss()
    onDone()
  }
  return (
    <ShareFrame
      title={`Make ${name} link only?`}
      onClose={aside}
      footer={
        <>
          <FrameCancel sharing={sharing} onClick={aside} />
          <Button
            variant="inverse"
            size="30"
            disabled={keyFirst.isAsking || isBusy(sharing) || fixed !== undefined}
            onClick={keyFirst.start}
          >
            {keyFirst.isAsking
              ? waitingForKey
              : isMoving(sharing)
                ? "Making it link only…"
                : "Make link only"}
          </Button>
        </>
      }
    >
      <p className="publish-lead">
        {access === "public"
          ? "The public address stops working, and copies people already made stay with them. "
          : ""}
        {kind === "doc"
          ? "Anyone who has the new link can read it, without an account. Only people you add can edit."
          : "Anyone who has the new link can open it, without an account, and read its code."}{" "}
        The page keeps only the version people see now.
        {page.state === "down" ? ` ${backOnline}` : ""}
      </p>
      <Fixed why={fixed} />
      <SharingNote sharing={sharing} />
      {keyFirst.step}
    </ShareFrame>
  )
}

function GoPublic({ sharing, page, onDone }: Omit<ModeAskProps, "people">) {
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
        {page.access === "link" ? "The link you have now stops working. " : ""}
        {kind === "doc"
          ? "Anyone will be able to read it, without an account. Comments stay private, and only people you add can edit."
          : "Anyone will be able to open it, without an account, and read its code."}{" "}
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

function GoPrivate({ sharing, page, people: known, onDone }: ModeAskProps) {
  const people = known ?? nobodyKnown
  const [leftOut, setLeftOut] = useState<readonly string[]>([])
  const { change, dismiss, going, press } = sharing
  const next = nextStepToPrivate(page, people, leftOut)
  const isDone = next.kind === "done" && maySend(change)
  useEffect(() => {
    if (isDone) onDone()
  }, [isDone, onDone])
  const isElsewhere =
    page.access === "private" && openChange(change)?.kind !== "make_private"
  const others = people.filter((each) => each.role !== "owner")
  useEffect(() => press.question(), [press])
  const aside = () => {
    if (!isMoving(sharing)) dismiss()
    onDone()
  }
  const start = () => void press.goPrivate(leftOut)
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
            onClick={page.access === "private" ? start : keyFirst.start}
          >
            {isElsewhere
              ? isMoving(sharing)
                ? "Removing…"
                : "Remove them"
              : keyFirst.isAsking
                ? waitingForKey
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
          : "The link stops working, and the page keeps only the version people see now. Copies people already made stay with them."}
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
      <SharingNote sharing={sharing} />
      {keyFirst.step}
    </ShareFrame>
  )
}
