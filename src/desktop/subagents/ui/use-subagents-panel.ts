import { useEffect, useLayoutEffect, useRef, useSyncExternalStore } from "react"
import type { WidgetHost } from "../../widgets/ui/plugin"
import { useNow } from "../../../clock"
import { useSubagentSource } from "../adapters/react/source-context"
import {
  chooseSubagent,
  selectedSubagent,
  subscribeSubagentChoice,
} from "../application/selection"
import { byActivity, subagentGroups, type Subagent } from "../model/subagent"
import { useStickToBottom } from "./use-stick-to-bottom"

export function useSubagentsPanel(sessionId: string, host: WidgetHost) {
  const source = useSubagentSource()
  const now = useNow(1000)
  const read = useSyncExternalStore(
    (listener) => source.subscribe(listener),
    () => source.forSession(sessionId),
  )
  const chosenId = useSyncExternalStore(subscribeSubagentChoice, () =>
    selectedSubagent(sessionId),
  )
  const present =
    read.kind === "ready"
      ? (read.subagents.find((subagent) => subagent.id === chosenId) ?? null)
      : null
  const openId = present?.id ?? null

  useEffect(() => {
    if (!chosenId || read.kind !== "ready") return
    if (!read.subagents.some((subagent) => subagent.id === chosenId))
      chooseSubagent(sessionId, null)
  }, [chosenId, read, sessionId])

  useEffect(() => {
    if (!openId) return
    return host.onEscape(() => chooseSubagent(sessionId, null))
  }, [openId, host, sessionId])

  const openName = present?.name ?? null
  useEffect(() => {
    if (!openName) return
    host.crumb?.({ label: openName, back: () => chooseSubagent(sessionId, null) })
    return () => host.crumb?.(null)
  }, [openName, host, sessionId])

  const rootRef = useRef<HTMLElement | null>(null)
  useLayoutEffect(() => {
    if (!openId) return
    rootRef.current?.querySelector<HTMLElement>("[data-subagent-scroll]")?.focus()
  }, [openId])

  const ordered = read.kind === "ready" ? byActivity(read.subagents) : empty
  const stick = useStickToBottom(
    openId ?? "",
    present
      ? `${present.conversation.messages.length}\0${present.conversation.activity?.label ?? ""}\0${present.conversation.activity?.since ?? ""}`
      : "",
  )

  return {
    rootRef,
    read,
    ordered,
    present,
    groups: subagentGroups(ordered),
    now,
    stick,
    choose: (id: string | null) => chooseSubagent(sessionId, id),
  }
}

const empty: readonly Subagent[] = []

export type SubagentsPanelModel = ReturnType<typeof useSubagentsPanel>
