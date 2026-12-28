import { useEffect, useLayoutEffect, useRef, useSyncExternalStore } from "react"
import type { WidgetHost } from "../../widgets/ui/plugin"
import { useNow } from "../../../clock"
import { useSubagentSelection, useSubagentSource } from "../adapters/react/source-context"
import { byActivity, subagentGroups, type Subagent } from "../model/subagent"
import { useStickToBottom } from "./use-stick-to-bottom"

export function useSubagentsPanel(sessionId: string, host: WidgetHost) {
  const source = useSubagentSource()
  const selection = useSubagentSelection()
  const now = useNow(1000)
  const read = useSyncExternalStore(
    (listener) => source.subscribe(listener),
    () => source.forSession(sessionId),
  )
  const chosenId = useSyncExternalStore(selection.subscribe, () =>
    selection.selected(sessionId),
  )
  const present =
    read.kind === "ready"
      ? (read.subagents.find((subagent) => subagent.id === chosenId) ?? null)
      : null
  const openId = present?.id ?? null

  useEffect(() => {
    if (!chosenId || read.kind !== "ready") return
    if (!read.subagents.some((subagent) => subagent.id === chosenId))
      selection.choose(sessionId, null)
  }, [chosenId, read, selection, sessionId])

  useEffect(() => {
    if (!openId) return
    return host.onEscape(() => selection.choose(sessionId, null))
  }, [openId, host, selection, sessionId])

  const openName = present?.name ?? null
  useEffect(() => {
    if (!openName) return
    host.crumb?.({ label: openName, back: () => selection.choose(sessionId, null) })
    return () => host.crumb?.(null)
  }, [openName, host, selection, sessionId])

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
    choose: (id: string | null) => selection.choose(sessionId, id),
  }
}

const empty: readonly Subagent[] = []

export type SubagentsPanelModel = ReturnType<typeof useSubagentsPanel>
