import { useCallback, useEffect, useMemo } from "react"
import { useFeature } from "../../../app-mode"
import type { ComposerBase } from "../../../ui/composer-base-picker"
import { chooseBase, readBranches } from "../../adapters/store/base-commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectBaseFrom,
  selectBaseIsOpen,
  selectBaseProject,
  selectBranchesRead,
} from "../../adapters/store/selectors"

export function useComposerBase(sessionId: string): ComposerBase | undefined {
  const dispatch = useWorkspaceDispatch()
  const offered = useFeature("own-worktree")
  const from = useWorkspaceSelector((state) => selectBaseFrom(state, sessionId))
  const isOpen = useWorkspaceSelector((state) => selectBaseIsOpen(state, sessionId))
  const asked = useWorkspaceSelector((state) => selectBaseProject(state, sessionId))
  const listing = useWorkspaceSelector((state) => state.workspace.channels)
  const project = offered || from !== undefined ? asked : undefined
  const read = useWorkspaceSelector((state) =>
    project === undefined ? undefined : selectBranchesRead(state, project),
  )
  const branches = read?.branches ?? undefined
  const start = read?.start

  const ask = useCallback(() => {
    if (project !== undefined) void dispatch(readBranches(project))
  }, [dispatch, project])
  useEffect(ask, [ask, listing])

  return useMemo(() => {
    if (project === undefined) return undefined
    if (from === undefined && !branches?.items.length) return undefined
    return {
      from,
      start,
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
  }, [ask, branches, dispatch, from, isOpen, project, sessionId, start])
}
