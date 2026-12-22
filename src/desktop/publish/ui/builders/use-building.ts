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
import {
  buildingAwaits,
  isSamePress,
  peopleAwait,
  type Building,
} from "../../model/building"
import type { PageChange } from "../../model/page-change"
import type { PagePerson } from "../../model/people"
import type { HeldChange, HeldView } from "../../../cloud/model/held"

const absent = () => Promise.reject(new CloudRefused({ kind: "not_available" }))

function changing(source: PublishSource | undefined) {
  return {
    change: source
      ? (requestId: string, change: PageChange) => source.change(requestId, change)
      : absent,
    ...(source ? { follow: (changed: () => void) => source.follow(changed) } : {}),
  }
}

export interface Pressed<T, C> {
  readonly read: HeldView<T, C>["read"]
  readonly change: HeldChange<C>
  readonly press: (change: C) => boolean
}

function usePressed<T, C>(
  { read, change, send, retry, dismiss }: HeldControls<T, C>,
  awaits: (value: T, change: C) => boolean,
): Pressed<T, C> {
  const isAnswered =
    change.kind === "unsure" && read.kind === "read" && !awaits(read.value, change.change)
  useEffect(() => {
    if (isAnswered) dismiss()
  }, [isAnswered, dismiss])
  return {
    read,
    change: isAnswered ? { kind: "none" } : change,
    press: (next) => {
      if (change.kind === "unsure") {
        if (!isAnswered && isSamePress(change.change, next)) return retry()
        dismiss()
      }
      return send(next)
    },
  }
}

export function useBuilding(pageId: string): Pressed<Building, PageChange> {
  const { publish } = useCloudSources()
  const held = useHeld<Building, PageChange>(`building ${pageId}`, {
    read: () => (publish ? readBuilding(publish, pageId) : absent()),
    ...changing(publish),
  })
  return usePressed(held, buildingAwaits)
}

export function useEveryone(pageId: string): Pressed<readonly PagePerson[], PageChange> {
  const { publish } = useCloudSources()
  const held = useHeld<readonly PagePerson[], PageChange>(`everyone ${pageId}`, {
    read: () => (publish ? readEveryone(publish, pageId) : absent()),
    ...changing(publish),
  })
  return usePressed(held, peopleAwait)
}

function useBringing(): HeldControls<Brought | null, BringFrom> {
  const { publish } = useCloudSources()
  const ports = useMemo<Bringing>(
    () => (publish ? bringing(publish) : { read: async () => null, change: absent }),
    [publish],
  )
  return useHeld<Brought | null, BringFrom>("bringing", ports)
}

const alwaysAwaits = () => true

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
  return usePressed(held, alwaysAwaits)
}
