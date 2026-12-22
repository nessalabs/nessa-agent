import { useEffect, useMemo, useRef } from "react"
import { CloudRefused } from "../../../cloud/model/refusal"
import {
  useCloudSources,
  useHeld,
  type HeldControls,
} from "../../../cloud/ui/cloud-sources"
import {
  bringing,
  readBuilding,
  readEveryone,
  type Bringing,
} from "../../application/building"
import type { PublishSource } from "../../application/ports"
import type { BringFrom, Brought } from "../../model/bring"
import type { Building } from "../../model/building"
import type { PageChange } from "../../model/page-change"
import type { PagePerson } from "../../model/people"

const absent = () => Promise.reject(new CloudRefused({ kind: "not_available" }))

function changing(source: PublishSource | undefined) {
  return {
    change: source
      ? (requestId: string, change: PageChange) => source.change(requestId, change)
      : absent,
    ...(source ? { follow: (changed: () => void) => source.follow(changed) } : {}),
  }
}

export function useBuilding(pageId: string): HeldControls<Building, PageChange> {
  const { publish } = useCloudSources()
  return useHeld<Building, PageChange>(`building ${pageId}`, {
    read: () => (publish ? readBuilding(publish, pageId) : absent()),
    ...changing(publish),
  })
}

export function useEveryone(
  pageId: string,
): HeldControls<readonly PagePerson[], PageChange> {
  const { publish } = useCloudSources()
  return useHeld<readonly PagePerson[], PageChange>(`everyone ${pageId}`, {
    read: () => (publish ? readEveryone(publish, pageId) : absent()),
    ...changing(publish),
  })
}

function useBringing(): HeldControls<Brought | null, BringFrom> {
  const { publish } = useCloudSources()
  const ports = useMemo<Bringing>(
    () => (publish ? bringing(publish) : { read: async () => null, change: absent }),
    [publish],
  )
  return useHeld<Brought | null, BringFrom>("bringing", ports)
}

export function useBroughtOnce(onOpen: (brought: Brought) => void) {
  const held = useBringing()
  const opened = useRef<Brought | null>(null)
  const brought = held.read.kind === "read" ? held.read.value : null
  useEffect(() => {
    if (!brought || opened.current === brought) return
    opened.current = brought
    onOpen(brought)
  }, [brought, onOpen])
  return held
}
