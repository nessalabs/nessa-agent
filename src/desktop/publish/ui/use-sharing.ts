import { useHeld, type HeldControls } from "../../cloud"
import { artifactRefKey } from "../../cloud/model/artifact-ref"
import type { PublishSource } from "../application/ports"
import { readSharing, type SharingSubject } from "../application/sharing"
import type { PageChange } from "../model/page-change"
import type { ShareRead } from "../model/share"

export type Sharing = HeldControls<ShareRead, PageChange>

export function useSharing(source: PublishSource, subject: SharingSubject): Sharing {
  const key =
    "pageId" in subject
      ? `page:${subject.pageId}`
      : `artifact:${artifactRefKey(subject.artifact)}`
  return useHeld<ShareRead, PageChange>(key, {
    read: () => readSharing(source, subject),
    change: (requestId, change) => source.change(requestId, change),
    follow: (changed) => source.follow(changed),
  })
}

export function dropRefusal({ change, dismiss }: Sharing): void {
  if (change.kind === "refused") dismiss()
}
