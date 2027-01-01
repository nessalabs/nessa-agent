import { Button } from "@nessa-ui/react/button"
import { useEffect, useMemo, useRef, useState } from "react"
import { useCopy } from "../../ui/use-copy"
import { setting } from "../model/settings-catalogue"
import {
  grouped,
  keptWords,
  removalWords,
  removedWords,
  restoralWords,
  usedWords,
  type Worktree,
  type WorktreeContents,
  type Worktrees,
} from "../model/worktree-list"
import { setupNames } from "../model/worktree-setups"
import type { EnvironmentGateways } from "./environments-provider"
import { ItemRow, RowAction, SettingGroup } from "./settings-controls"
import type { WorktreeSettingsGateway } from "../adapters/worktree-settings-gateway"
import { useEnvironmentLists, type ListHere } from "./use-environment-lists"

const readWorktrees = (gateways: EnvironmentGateways) =>
  gateways.worktreeSettings.worktrees()

type Contents = ReadonlyMap<string, WorktreeContents | "unread">

export function WorktreeListRows({ asOf }: { asOf?: number }) {
  const { lists, areSeveral } = useEnvironmentLists(readWorktrees, asOf)
  if (lists.length === 0) return null
  const areNone = lists.every(
    ({ state }) => state.kind === "ready" && state.list.all.length === 0,
  )
  return (
    <SettingGroup id="worktree-list" note={setting("worktree-list").detail}>
      {areNone ? (
        <ItemRow label="None yet" className="settings-row-quiet" />
      ) : (
        lists.map((here) => (
          <WorktreesHere key={here.environment.id} here={here} isNamed={areSeveral} />
        ))
      )}
    </SettingGroup>
  )
}

export interface WorktreesSource {
  readonly gateway: WorktreeSettingsGateway
  readAgain(): Promise<void>
}

export function useContents(from: WorktreeSettingsGateway, list: Worktrees): Contents {
  const [contents, setContents] = useState<Contents>(new Map())
  const gateway = useRef(from)
  useEffect(() => {
    gateway.current = from
  })
  useEffect(() => {
    let isOver = false
    const readAll = async () => {
      for (const { sessionId, stands } of list.all) {
        if (stands === "removed") continue
        const next = await gateway.current
          .contents(sessionId)
          .catch(() => "unread" as const)
        if (isOver) return
        setContents((held) => new Map(held).set(sessionId, next))
      }
    }
    void readAll()
    return () => {
      isOver = true
    }
  }, [list])
  return contents
}

function WorktreesHere({
  here,
  isNamed,
}: {
  here: ListHere<Worktrees>
  isNamed: boolean
}) {
  const { environment, state } = here
  switch (state.kind) {
    case "reading":
      return <ItemRow label={isNamed ? environment.name : "Loading…"} unavailable />
    case "offline":
      return <ItemRow label={environment.name} detail="Offline." unavailable />
    case "unread":
      return (
        <ItemRow
          label={environment.name}
          detail="Couldn’t read this."
          control={<RowAction onClick={() => void here.readAgain()}>Reload</RowAction>}
        />
      )
    case "ready":
      return (
        <ReadyRows
          here={here}
          list={state.list}
          place={isNamed ? environment.name : undefined}
        />
      )
  }
}

function ReadyRows({
  here,
  list,
  place,
}: {
  here: ListHere<Worktrees>
  list: Worktrees
  place: string | undefined
}) {
  const source = {
    gateway: here.gateways.worktreeSettings,
    readAgain: here.readAgain,
  }
  const contents = useContents(source.gateway, list)
  const [areAllShown, setAllShown] = useState(false)
  const [movedChat, setMovedChat] = useState<string>()
  const { used, kept, removed, areMoreRemoved } = useMemo(
    () => grouped(list, areAllShown),
    [list, areAllShown],
  )
  const names = setupNames(
    [...new Set(list.all.map(({ project }) => project))].map((folder) => ({ folder })),
  )
  const projects = [...new Set(list.all.map(({ project }) => project))]
  const nameOf = ({ project }: Worktree) => names[projects.indexOf(project)] ?? project
  return (
    <>
      {used.length > 0 ? (
        <ItemRow
          label="In use by chats"
          detail={[place, usedWords(used, contents)].filter(Boolean).join(" · ")}
          data-worktrees-used=""
        />
      ) : null}
      {kept.map((one) => (
        <KeptRow
          key={one.sessionId}
          source={source}
          list={list}
          isMoved={movedChat === one.sessionId}
          onMove={() => setMovedChat(one.sessionId)}
          worktree={one}
          name={nameOf(one)}
          place={place}
          contents={contents.get(one.sessionId)}
        />
      ))}
      {removed.map((one) => (
        <RemovedRow
          key={one.sessionId}
          source={source}
          list={list}
          isMoved={movedChat === one.sessionId}
          onMove={() => setMovedChat(one.sessionId)}
          worktree={one}
          name={nameOf(one)}
          place={place}
        />
      ))}
      {areMoreRemoved ? (
        <ItemRow
          label="Older removed ones"
          control={<RowAction onClick={() => setAllShown(true)}>Show all</RowAction>}
        />
      ) : list.areMore ? (
        <ItemRow label="There are more than fit here" className="settings-row-quiet" />
      ) : null}
    </>
  )
}

function useAct(source: WorktreesSource, list: Worktrees) {
  const [busy, setBusy] = useState(false)
  const [said, setSaid] = useState<{ words: string; isNew: boolean }>()
  const [seen, setSeen] = useState(list)
  if (seen !== list) {
    setSeen(list)
    setSaid(said?.isNew ? { ...said, isNew: false } : undefined)
  }
  const act = async (does: () => Promise<string | undefined>) => {
    setBusy(true)
    setSaid(undefined)
    const words = await does().catch(() => "Couldn’t confirm that. Look again soon.")
    setSaid(words === undefined ? undefined : { words, isNew: true })
    await source.readAgain()
    setBusy(false)
  }
  return { busy, said: said?.words, act }
}

function useFocusOnceMoved(isMoved: boolean) {
  const controls = useRef<HTMLSpanElement>(null)
  const comes = useRef(isMoved)
  useEffect(() => {
    const isFree = document.activeElement?.contains(controls.current)
    const button = controls.current?.querySelector<HTMLElement>("button:last-of-type")
    if (comes.current && isFree) button?.focus()
  }, [])
  return controls
}

export function KeptRow({
  source,
  list,
  isMoved,
  onMove,
  worktree,
  name,
  place,
  contents,
}: {
  source: WorktreesSource
  list: Worktrees
  isMoved: boolean
  onMove: () => void
  worktree: Worktree
  name: string
  place?: string
  contents: WorktreeContents | "unread" | undefined
}) {
  const { busy, said, act } = useAct(source, list)
  const copy = useCopy(worktree.folder)
  const isHeld = contents !== undefined && contents !== "unread" && contents.heldBy
  const controls = useFocusOnceMoved(isMoved)
  const remove = () => {
    onMove()
    return act(async () => {
      const outcome = await source.gateway.remove(worktree.sessionId)
      return removalWords(outcome)
    })
  }
  return (
    <ItemRow
      label={name}
      detail={
        said ??
        [place, keptWords(contents, worktree.goesAtMs)].filter(Boolean).join(" · ")
      }
      data-worktree-kept={worktree.sessionId}
      control={
        <span
          ref={controls}
          className="settings-worktree-setup-controls"
          data-paired-actions=""
        >
          {copy ? (
            <Button
              className="settings-reply-style-view"
              variant="ghost"
              size="sm"
              type="button"
              aria-label={`Copy the path of ${name}`}
              onClick={copy.copy}
            >
              {copy.said === "copied"
                ? "Copied"
                : copy.said === "refused"
                  ? "Not copied"
                  : "Copy path"}
            </Button>
          ) : null}
          {isHeld ? null : (
            <RowAction
              aria-label={`Remove ${name}`}
              disabled={busy}
              onClick={() => void remove()}
            >
              {busy ? "Removing…" : "Remove"}
            </RowAction>
          )}
        </span>
      }
    />
  )
}

export function RemovedRow({
  source,
  list,
  isMoved,
  onMove,
  worktree,
  name,
  place,
}: {
  source: WorktreesSource
  list: Worktrees
  isMoved: boolean
  onMove: () => void
  worktree: Worktree
  name: string
  place?: string
}) {
  const { busy, said, act } = useAct(source, list)
  const controls = useFocusOnceMoved(isMoved)
  const restore = () => {
    onMove()
    return act(async () => {
      const outcome = await source.gateway.restore(worktree.sessionId)
      return restoralWords(outcome)
    })
  }
  return (
    <ItemRow
      label={name}
      detail={
        said ?? [place, removedWords(worktree.removedAtMs)].filter(Boolean).join(" · ")
      }
      data-worktree-removed={worktree.sessionId}
      control={
        <span ref={controls} className="settings-worktree-setup-controls">
          <RowAction
            aria-label={`Bring back ${name}`}
            disabled={busy}
            onClick={() => void restore()}
          >
            {busy ? "Bringing back…" : "Bring back"}
          </RowAction>
        </span>
      }
    />
  )
}
