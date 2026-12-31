import { useEffect, useRef } from "react"
import { useClock, useNow } from "../../../clock"
import { agentChoice } from "../../../onboarding/model/onboarding"
import {
  choiceTime,
  dueNow,
  EditPresets,
  phaseOf,
  PickTime,
  presetLabel,
  presetTime,
  useReminderPresets,
  useReminders,
  whenWords,
} from "../../reminders"
import { useRaiseFailure, useResolveFailure } from "../../toasts"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuLabel,
  MenuSeparator,
  MenuShortcut,
  MenuSub,
  MenuSubContent,
  MenuSubTrigger,
} from "../../ui/menu"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import {
  selectFocusedSessionId,
  selectSession,
} from "../../workspace/adapters/store/selectors"
import { knownReset } from "../../workspace/model/known-reset"
import { agentOf } from "../../workspace/model/workspace-index"
import { drawnConversation, leadOf } from "../adapters/store/project-tabs-root"
import { openReminded, putChatAway } from "../adapters/store/set-aside-commands"

const noticeKey = (sessionId: string) => `reminder:${sessionId}`
const dueKey = (sessionId: string) => `reminder-due:${sessionId}`
const chatName = (title: string | undefined) => title?.trim() || "New chat"

function useSetAside(sessionId: string): (until: number | null) => Promise<void> {
  const dispatch = useWorkspaceDispatch()
  const { store, reminders } = useReminders()
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const clock = useClock()
  const title = useWorkspaceSelector((root) => selectSession(root, sessionId)?.title)
  return async (until) => {
    const before = reminders.get(sessionId)
    resolve(noticeKey(sessionId))
    if (!(await store.set(sessionId, until))) return
    const reopen = dispatch(putChatAway(sessionId))
    raise({
      key: noticeKey(sessionId),
      mark: "timer",
      title:
        until === null ? "Set aside" : `Set aside until ${whenWords(until, clock())}`,
      body: chatName(title),
      action: {
        label: "Undo",
        run: () => {
          resolve(noticeKey(sessionId))
          if (before === undefined) store.clear(sessionId)
          else void store.set(sessionId, before)
          reopen()
        },
      },
    })
  }
}

function useCanRemind(sessionId: string): boolean {
  const { store } = useReminders()
  const isLead = useWorkspaceSelector((root) => {
    const session = selectSession(root, sessionId)
    return !session || leadOf(root.workspace, session.channelId) === sessionId
  })
  return !isLead && store.offers(sessionId)
}

function RemindChoices({ sessionId }: { sessionId: string }) {
  const now = useNow(1_000)
  const { store, reminders, openDialog } = useReminders()
  const [presets] = useReminderPresets()
  const setAside = useSetAside(sessionId)
  const phase = phaseOf(reminders, sessionId, now)
  const reset = useWorkspaceSelector((root) => knownReset(root.workspace, sessionId, now))
  const agent = useWorkspaceSelector((root) => {
    const session = selectSession(root, sessionId)
    return session ? agentOf(session.model) : null
  })
  return (
    <>
      {presets.map((each, at) => {
        const time = presetTime(each, now)
        return (
          <MenuItem key={at} disabled={time <= now} onSelect={() => void setAside(time)}>
            {presetLabel(each)}
            <MenuShortcut className="set-aside-when">
              {choiceTime(time, now)}
            </MenuShortcut>
          </MenuItem>
        )
      })}
      {reset !== null && agent !== null ? (
        <MenuItem data-remind-reset="" onSelect={() => void setAside(reset)}>
          When {agentChoice(agent)?.name ?? agent}’s limit resets
          <MenuShortcut className="set-aside-when">{choiceTime(reset, now)}</MenuShortcut>
        </MenuItem>
      ) : null}
      <MenuItem onSelect={() => openDialog({ kind: "pick", sessionId })}>
        Pick a time…
      </MenuItem>
      <MenuSeparator />
      <MenuItem onSelect={() => void setAside(null)}>Set aside, no reminder</MenuItem>
      {phase === "none" ? null : (
        <MenuItem onSelect={() => store.clear(sessionId)}>
          {phase === "due" ? "Clear reminder" : "Bring back now"}
        </MenuItem>
      )}
      <MenuSeparator />
      <MenuItem onSelect={() => openDialog({ kind: "presets" })}>Edit presets…</MenuItem>
    </>
  )
}

export function RemindItem({ sessionId }: { sessionId: string }) {
  const { reminders } = useReminders()
  if (!useCanRemind(sessionId)) return null
  return (
    <MenuSub>
      <MenuSubTrigger>
        <DesktopIcon name="timer" />
        {typeof reminders.get(sessionId) === "number" ? "Change reminder" : "Remind me"}
      </MenuSubTrigger>
      <MenuSubContent className="set-aside-menu">
        <RemindChoices sessionId={sessionId} />
      </MenuSubContent>
    </MenuSub>
  )
}

export function RemindButton({
  sessionId,
  size,
  className,
}: {
  sessionId: string
  size: "tab" | "md"
  className?: string
}) {
  if (!useCanRemind(sessionId)) return null
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <IconButton icon="timer" label="Remind me" size={size} className={className} />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" sideOffset={4} className="set-aside-menu">
        <MenuLabel>Remind me</MenuLabel>
        <RemindChoices sessionId={sessionId} />
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

export function useReminderWords(sessionId: string): string | null {
  const now = useNow(5_000)
  const until = useReminders().reminders.get(sessionId)
  if (until === undefined) return null
  if (until === null) return "Set aside"
  return until <= now ? "Reminder" : `Set aside until ${whenWords(until, now)}`
}

function PickTimeFor({ sessionId }: { sessionId: string }) {
  const setAside = useSetAside(sessionId)
  const { reminders, openDialog } = useReminders()
  return (
    <PickTime
      until={reminders.get(sessionId) ?? null}
      onSet={(at) => void setAside(at)}
      onClose={() => openDialog(null)}
    />
  )
}

function DueNotices() {
  const dispatch = useWorkspaceDispatch()
  const { store, reminders } = useReminders()
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const sessions = useWorkspaceSelector((root) => root.workspace.sessions)
  const channels = useWorkspaceSelector((root) => root.workspace.channels)
  const inFront = useWorkspaceSelector((root) =>
    drawnConversation(root.issues.places) === null ? null : selectFocusedSessionId(root),
  )
  const now = useNow(5_000)
  const told = useRef(new Map<string, number | null>())
  useEffect(() => {
    if (inFront !== null && told.current.has(inFront)) resolve(dueKey(inFront))
  }, [inFront, resolve])
  useEffect(() => {
    const due = new Set(dueNow(reminders, now))
    for (const sessionId of told.current.keys()) {
      if (due.has(sessionId) || store.isAsking(sessionId)) continue
      told.current.delete(sessionId)
      resolve(dueKey(sessionId))
    }
    for (const sessionId of due) {
      const until = reminders.get(sessionId) ?? null
      const session = Object.hasOwn(sessions, sessionId) ? sessions[sessionId] : undefined
      if (!session || told.current.get(sessionId) === until) continue
      if (leadOf({ channels }, session.channelId) === sessionId) continue
      told.current.set(sessionId, until)
      resolve(noticeKey(sessionId))
      resolve(dueKey(sessionId))
      raise({
        key: dueKey(sessionId),
        mark: "timer",
        title: "Reminder",
        body: chatName(session.title),
        seen: () => {},
        action: {
          label: "Open",
          run: () => {
            resolve(dueKey(sessionId))
            dispatch(openReminded(sessionId))
          },
        },
      })
    }
  }, [store, reminders, sessions, channels, now, raise, resolve, dispatch])
  return null
}

export function SetAsideHost() {
  const { dialog, openDialog } = useReminders()
  return (
    <>
      <DueNotices />
      {dialog?.kind === "pick" ? (
        <PickTimeFor key={dialog.sessionId} sessionId={dialog.sessionId} />
      ) : null}
      {dialog?.kind === "presets" ? (
        <EditPresets onClose={() => openDialog(null)} />
      ) : null}
    </>
  )
}
