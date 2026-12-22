import { useEffect, useMemo, useRef } from "react"
import { CloudRefused } from "../../../cloud/model/refusal"
import {
  useCloudSources,
  useHeld,
  type HeldControls,
} from "../../../cloud/ui/cloud-sources"
import { bringing, type Bringing } from "../../application/building"
import type { BringFrom, Brought } from "../../model/bring"
import {
  buildingAwaits,
  isAboutPeople,
  isBuilding,
  isSamePress,
  peopleAwait,
  type Building,
} from "../../model/building"
import type { PageChange } from "../../model/page-change"
import { refusalWords } from "../refusal-words"
import type { PublishedPage } from "../../model/page"
import type { PagePerson } from "../../model/people"
import type { ShareRead } from "../../model/share"
import type { Sharing } from "../use-sharing"
import { maySend, type HeldChange, type HeldView } from "../../../cloud/model/held"
import type { Shown } from "../../../teams/model/team-reads"
import { isBusy } from "./press-note"

const absent = () => Promise.reject(new CloudRefused({ kind: "not_available" }))

export interface PressedNote {
  readonly about: "press" | "read" | "elsewhere"
  readonly words: string
  readonly again?: () => void
}

export interface Pressed<T, C> {
  readonly read: HeldView<T, C>["read"]
  readonly change: HeldChange<C>
  readonly isWaiting: boolean
  readonly press: (change: C) => boolean
  readonly note?: PressedNote
}

const outOfDate = "This couldn’t be read again, so it may be out of date."

function noteOf(
  change: HeldChange<unknown>,
  read: HeldView<unknown, unknown>["read"],
  retry: () => void,
): PressedNote | undefined {
  const stale = read.kind === "read" ? read.stale : undefined
  if (change.kind === "unsure") {
    const { refusal } = change
    return {
      about: "press",
      words: refusalWords(refusal),
      ...(refusal.kind === "already_invited" ? {} : { again: retry }),
    }
  }
  const refused = change.kind === "refused" ? refusalWords(change.refusal) : undefined
  if (stale && change.kind !== "sending")
    return {
      about: "read",
      words: refused ? `${refused} ${outOfDate}` : outOfDate,
      again: stale.retry,
    }
  return refused === undefined ? undefined : { about: "press", words: refused }
}

type Holding<T, C> = Pick<
  HeldControls<T, C>,
  "read" | "change" | "send" | "retry" | "dismiss"
>

function usePressed<T, C>(
  { read, change, send, retry, dismiss }: Holding<T, C>,
  awaits: (value: T, change: C) => boolean,
  isOwn: (change: C) => boolean,
): Pressed<T, C> {
  const isElsewhere = change.kind !== "none" && !isOwn(change.change)
  const isAnswered =
    !isElsewhere &&
    change.kind === "unsure" &&
    read.kind === "read" &&
    !awaits(read.value, change.change)
  useEffect(() => {
    if (isAnswered) dismiss()
  }, [isAnswered, dismiss])
  const open: HeldChange<C> = isElsewhere || isAnswered ? { kind: "none" } : change
  const note = noteOf(isAnswered ? open : change, read, retry)
  return {
    read,
    change: open,
    isWaiting: isElsewhere ? !maySend(change) : isBusy(open),
    ...(note
      ? { note: isElsewhere && note.about === "press" ? elsewhere(note) : note }
      : {}),
    press: (next) => {
      if (change.kind === "unsure") {
        if (isElsewhere) return false
        if (!isAnswered && isSamePress(change.change, next)) return retry()
        dismiss()
      }
      return send(next)
    },
  }
}

const elsewhere = (note: PressedNote): PressedNote => ({ ...note, about: "elsewhere" })

const reading = { kind: "reading" } as const

function pageRead<T>(
  { read }: Sharing,
  part: (value: ShareRead, page: PublishedPage) => T,
): Shown<T> {
  if (read.kind !== "read") return read
  const { standing } = read.value
  return standing.kind === "page"
    ? { ...read, value: part(read.value, standing.page) }
    : reading
}

export function useBuilding(sharing: Sharing): Pressed<Building, PageChange> {
  const read = pageRead(sharing, ({ clash }, page) => ({ page, clash }))
  return usePressed({ ...sharing, read }, buildingAwaits, isBuilding)
}

export function useEveryone(
  sharing: Sharing,
): Pressed<readonly PagePerson[], PageChange> {
  const read = pageRead(sharing, ({ people }) => people)
  return usePressed({ ...sharing, read }, peopleAwait, isAboutPeople)
}

function useBringing(): HeldControls<Brought | null, BringFrom> {
  const { publish } = useCloudSources()
  const ports = useMemo<Bringing>(
    () => (publish ? bringing(publish) : { read: async () => null, change: absent }),
    [publish],
  )
  return useHeld<Brought | null, BringFrom>("bringing", ports)
}

const always = () => true

export function useBroughtOnce(
  onOpen: (brought: Brought) => void,
): Pressed<Brought | null, BringFrom> {
  const held = useBringing()
  const opened = useRef<Brought | null>(null)
  const brought = held.read.kind === "read" ? held.read.value : null
  useEffect(() => {
    if (!brought || opened.current === brought) return
    opened.current = brought
    onOpen(brought)
  }, [brought, onOpen])
  return usePressed(held, always, always)
}
