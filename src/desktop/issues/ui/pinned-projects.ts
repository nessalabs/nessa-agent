import { useCallback } from "react"
import { storedPreference } from "../../adapters/stored-preference"
import {
  isPinned,
  parsePinnedProjects,
  pinned,
  serializePinnedProjects,
  unpinned,
  type PinnedProjects,
} from "../model/pinned-projects"

const pinnedProjectsPreference = storedPreference<PinnedProjects>({
  key: "nessa.desktop.pinned-projects",
  event: "nessa:pinned-projects",
  parse: parsePinnedProjects,
  serialize: serializePinnedProjects,
})

export function usePinnedProjects(projects: readonly string[]): {
  readonly pins: PinnedProjects
  readonly pinnedNow: (project: string) => boolean
  readonly toggle: (project: string) => void
} {
  const [pins, choose] = pinnedProjectsPreference.usePreference()
  const pinnedNow = useCallback(
    (project: string) => isPinned(pins, projects, project),
    [pins, projects],
  )
  const toggle = useCallback(
    (project: string) =>
      choose(
        isPinned(pins, projects, project)
          ? unpinned(pins, projects, project)
          : pinned(pins, projects, project),
      ),
    [choose, pins, projects],
  )
  return { pins, pinnedNow, toggle }
}

export function pinProject(project: string, projects: readonly string[]): void {
  const now = pinnedProjectsPreference.current()
  pinnedProjectsPreference.choose(pinned(now, projects, project))
}
