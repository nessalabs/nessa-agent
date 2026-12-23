import { useEffect, useMemo, useSyncExternalStore } from "react"
import { errorCode } from "@nessa/client"
import { runOf, useSharedHeld, type HeldControls } from "../../cloud"
import type { HeldSource } from "../../cloud/application/held-source"
import { artifactRefKey } from "../../cloud/model/artifact-ref"
import { useRaiseFailure } from "../../toasts"
import type { PublishSource } from "../application/ports"
import { readSharing, type SharingSubject } from "../application/sharing"
import { sharingPress, type SharingPress } from "../application/sharing-press"
import type { PageChange } from "../model/page-change"
import { pageAwaits, type GoingPrivate, type ShareRead } from "../model/share"
import { unseenWords } from "./refusal-words"

type HeldSharing = HeldControls<ShareRead, PageChange>

export interface Sharing extends Omit<HeldSharing, "held"> {
  readonly going: GoingPrivate | null
  readonly press: SharingPress
}

const presses = new WeakMap<HeldSource<ShareRead, PageChange>, SharingPress>()

function pressOf(held: HeldSource<ShareRead, PageChange>): SharingPress {
  const known = presses.get(held) ?? sharingPress(held)
  presses.set(held, known)
  return known
}

export function useSharing(source: PublishSource, subject: SharingSubject): Sharing {
  const key =
    "pageId" in subject
      ? `page:${subject.pageId}`
      : `artifact:${artifactRefKey(subject.artifact)}`
  const { held, ...controls } = useSharedHeld<ShareRead, PageChange>(key, {
    read: () => readSharing(source, subject),
    change: (requestId, change) => source.change(requestId, change),
    follow: (changed) => source.follow(changed),
  })
  const { read, change, isOutdated, send, retry, dismiss, reread, readAfresh } = controls
  const press = pressOf(held)
  const going = useSyncExternalStore(press.subscribe, press.going)
  const raise = useRaiseFailure()
  useEffect(
    () =>
      press.tellUnseen((end) => {
        const runId = runOf(end.refusal)
        const details = runId === undefined ? undefined : errorCode(runId)
        const { title, body } = unseenWords(end)
        raise(
          details === undefined
            ? { key: `sharing:${key}`, title, body }
            : {
                key: `sharing:${key}`,
                title,
                body: `${body} Error code ${details}.`,
                details,
              },
        )
      }),
    [press, raise, key],
  )
  const isAnswered =
    change.kind === "unsure" &&
    read.kind === "read" &&
    !pageAwaits(read.value, change.change)
  useEffect(() => {
    if (isAnswered) dismiss()
  }, [isAnswered, dismiss])
  return useMemo(
    () => ({
      read,
      change: isAnswered ? { kind: "none" } : change,
      isOutdated,
      send,
      retry,
      dismiss,
      reread,
      readAfresh,
      going,
      press,
    }),
    [
      read,
      change,
      isOutdated,
      isAnswered,
      send,
      retry,
      dismiss,
      reread,
      readAfresh,
      going,
      press,
    ],
  )
}

export function useShowsPress(
  { press }: Pick<Sharing, "press">,
  shows: (change: PageChange) => boolean,
): void {
  useEffect(() => press.watch(shows), [press, shows])
}

export const showsEvery = () => true

export function dropRefusal({ change, dismiss }: Sharing): void {
  if (change.kind === "refused") dismiss()
}
