import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { useFeature } from "../../../app-mode"
import type { ComposerBase } from "../../../ui/composer-base-picker"
import { chooseBase, readBranches } from "../../adapters/store/base-commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectBaseFrom,
  selectBaseIsOpen,
  selectBaseProject,
} from "../../adapters/store/selectors"
import type { ProjectBranches } from "../../model/chat-base"

interface Read {
  readonly project: string
  readonly branches: ProjectBranches | null
}

const noLongerWhole = (read: Read | null): Read | null =>
  read?.branches
    ? { ...read, branches: { items: read.branches.items, whole: false } }
    : read

export function useComposerBase(sessionId: string): ComposerBase | undefined {
  const dispatch = useWorkspaceDispatch()
  const offered = useFeature("own-worktree")
  const from = useWorkspaceSelector((state) => selectBaseFrom(state, sessionId))
  const isOpen = useWorkspaceSelector((state) => selectBaseIsOpen(state, sessionId))
  const asked = useWorkspaceSelector((state) => selectBaseProject(state, sessionId))
  const listing = useWorkspaceSelector((state) => state.workspace.channels)
  const project = offered || from !== undefined ? asked : undefined
  const [read, setRead] = useState<Read | null>(null)
  const latest = useRef(0)

  const ask = useCallback(() => {
    if (project === undefined) return
    latest.current += 1
    const ticket = latest.current
    dispatch(readBranches(project))
      .then((branches) => {
        if (ticket === latest.current) setRead({ project, branches })
      })
      .catch((error: unknown) => {
        console.warn("Could not read a project's branches", error)
        if (ticket === latest.current) setRead(noLongerWhole)
      })
  }, [dispatch, project])
  useEffect(() => {
    ask()
    return () => {
      latest.current += 1
    }
  }, [ask, listing])

  const branches = read?.project === project ? read?.branches : undefined
  return useMemo(() => {
    if (project === undefined) return undefined
    if (from === undefined && !branches?.items.length) return undefined
    return {
      from,
      current: branches?.current,
      branches: branches?.items,
      whole: branches?.whole ?? false,
      open: isOpen,
      onChange: (next) =>
        dispatch(
          chooseBase({ sessionId, ...(next === undefined ? {} : { from: next }) }),
        ),
      onAsk: ask,
    }
  }, [ask, branches, dispatch, from, isOpen, project, sessionId])
}
