import { useEffect, useMemo } from "react"
import { useSharedHeld, type HeldControls } from "../../cloud"
import { artifactRefKey } from "../../cloud/model/artifact-ref"
import type { PublishSource } from "../application/ports"
import { readSharing, type SharingSubject } from "../application/sharing"
import type { PageChange } from "../model/page-change"
import { pageAwaits, type ShareRead } from "../model/share"

export type Sharing = HeldControls<ShareRead, PageChange>

export function useSharing(source: PublishSource, subject: SharingSubject): Sharing {
  const key =
    "pageId" in subject
      ? `page:${subject.pageId}`
      : `artifact:${artifactRefKey(subject.artifact)}`
  const held = useSharedHeld<ShareRead, PageChange>(key, {
    read: () => readSharing(source, subject),
    change: (requestId, change) => source.change(requestId, change),
    follow: (changed) => source.follow(changed),
  })
  const { read, change, dismiss } = held
  const isAnswered =
    change.kind === "unsure" &&
    read.kind === "read" &&
    !pageAwaits(read.value, change.change)
  useEffect(() => {
    if (isAnswered) dismiss()
  }, [isAnswered, dismiss])
  return useMemo(
    () => (isAnswered ? { ...held, change: { kind: "none" } } : held),
    [held, isAnswered],
  )
}

export function dropRefusal({ change, dismiss }: Sharing): void {
  if (change.kind === "refused") dismiss()
}
