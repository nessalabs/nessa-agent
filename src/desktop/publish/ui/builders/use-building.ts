import { useEffect, useMemo, useRef } from "react"
import { CloudRefused, refusalOf, type CloudRefusal } from "../../../cloud/model/refusal"
import {
  useCloudSources,
  useHeld,
  type HeldControls,
} from "../../../cloud/ui/cloud-sources"
import { bringing, type Bringing } from "../../application/building"
import type { BringFrom, Brought } from "../../model/bring"
import {
  isAboutPeople,
  isBuilding,
  isSamePress,
  type Building,
} from "../../model/building"
import type { PageChange } from "../../model/page-change"
import { lostWords, refusalWords } from "../refusal-words"
import type { PublishedPage } from "../../model/page"
import type { PagePerson } from "../../model/people"
import type { ShareRead } from "../../model/share"
import { useShowsPress, type Sharing } from "../use-sharing"
import { maySend, type HeldChange, type HeldView } from "../../../cloud/model/held"
import type { Shown } from "../../../teams/model/team-reads"
import { isBusy } from "./press-note"

const absent = () => Promise.reject(new CloudRefused({ kind: "not_available" }))

export interface PressedNote {
  readonly about: "press" | "read" | "elsewhere"
  readonly words: string
  readonly isRefused: boolean
  readonly refusal: CloudRefusal
  readonly again?: () => void
  readonly aside?: () => void
}

export interface Pressed<T, C> {
  readonly read: HeldView<T, C>["read"]
  readonly change: HeldChange<C>
  readonly isWaiting: boolean
  readonly press: (change: C) => boolean
  readonly note?: PressedNote
}

const outOfDate = "This couldn’t be read again, so it may be out of date."

type Holding<T, C> = Pick<
  HeldControls<T, C>,
  "read" | "change" | "send" | "retry" | "dismiss"
>

function noteOf<C>(
  { read, change, retry, dismiss }: Holding<unknown, C>,
  heldBy: string | undefined,
): PressedNote | undefined {
  if (change.kind === "unsure") {
    const isInvited = change.refusal.kind === "already_invited"
    return {
      about: heldBy === undefined ? "press" : "elsewhere",
      words: heldBy ?? refusalWords(change.refusal),
      isRefused: isInvited && heldBy === undefined,
      refusal: change.refusal,
      ...(isInvited ? {} : { again: retry }),
      aside: dismiss,
    }
  }
  const refused =
    change.kind === "refused" && heldBy === undefined ? change.refusal : undefined
  const stale = read.kind === "read" ? read.stale : undefined
  if (stale && change.kind !== "sending")
    return {
      about: refused ? "press" : "read",
      words: refused ? `${refusalWords(refused)} ${outOfDate}` : outOfDate,
      isRefused: refused !== undefined,
      refusal: refused ?? refusalOf(stale.error),
      again: () => {
        if (refused?.kind === "locked") dismiss()
        stale.retry()
      },
    }
  return refused === undefined
    ? undefined
    : {
        about: "press",
        words: refusalWords(refused),
        isRefused: true,
        refusal: refused,
        ...(refused.kind === "locked" ? { again: dismiss } : {}),
      }
}

function usePressed<T, C>(
  held: Holding<T, C>,
  heldBy: (change: C) => string | undefined,
): Pressed<T, C> {
  const { read, change, send, retry, dismiss } = held
  const other = change.kind === "none" ? undefined : heldBy(change.change)
  const note = noteOf(held, other)
  return {
    read,
    change: other === undefined ? change : { kind: "none" },
    isWaiting: other === undefined ? isBusy(change) : !maySend(change),
    ...(note ? { note } : {}),
    press: (next) => {
      if (change.kind === "unsure") {
        if (other !== undefined) return false
        if (isSamePress(change.change, next)) return retry()
        dismiss()
      }
      return send(next)
    },
  }
}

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
  useShowsPress(sharing, isBuilding)
  const read = pageRead(sharing, ({ clash }, page) => ({ page, clash }))
  return usePressed({ ...sharing, read }, (change) =>
    isBuilding(change) ? undefined : lostWords(change),
  )
}

export function useEveryone(
  sharing: Sharing,
): Pressed<readonly PagePerson[], PageChange> {
  useShowsPress(sharing, isAboutPeople)
  const everyone = pageRead(sharing, ({ people }) => people)
  const read: Shown<readonly PagePerson[]> =
    everyone.kind !== "read" || everyone.value !== null
      ? (everyone as Shown<readonly PagePerson[]>)
      : {
          kind: "failed",
          error: new CloudRefused({ kind: "not_available" }),
          retry: sharing.reread,
        }
  return usePressed({ ...sharing, read }, (change) =>
    isAboutPeople(change) ? undefined : lostWords(change),
  )
}

function useBringing(): HeldControls<Brought | null, BringFrom> {
  const { publish } = useCloudSources()
  const ports = useMemo<Bringing>(
    () => (publish ? bringing(publish) : { read: async () => null, change: absent }),
    [publish],
  )
  return useHeld<Brought | null, BringFrom>("bringing", ports)
}

const never = () => undefined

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
  return usePressed(held, never)
}
