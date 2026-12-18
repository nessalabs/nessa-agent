export type PinnedProjects = readonly string[] | null

const maxPins = 64
const firstRun = 4

export function parsePinnedProjects(stored: unknown): PinnedProjects {
  if (typeof stored !== "string") return null
  try {
    const parsed: unknown = JSON.parse(stored)
    if (!Array.isArray(parsed)) return null
    const ids = parsed.filter(
      (id): id is string => typeof id === "string" && id.length > 0 && id.length <= 256,
    )
    return [...new Set(ids)].slice(0, maxPins)
  } catch {
    return null
  }
}

export function serializePinnedProjects(pins: PinnedProjects): string {
  return JSON.stringify(pins ?? [])
}

export function pinnedIds(
  pins: PinnedProjects,
  projects: readonly string[],
): readonly string[] {
  return pins ?? projects.slice(0, firstRun)
}

export function isPinned(
  pins: PinnedProjects,
  projects: readonly string[],
  project: string,
): boolean {
  return pinnedIds(pins, projects).includes(project)
}

export function pinned(
  pins: PinnedProjects,
  projects: readonly string[],
  project: string,
): readonly string[] {
  const now = pinnedIds(pins, projects)
  return now.includes(project) ? now : [...now, project].slice(-maxPins)
}

export function unpinned(
  pins: PinnedProjects,
  projects: readonly string[],
  project: string,
): readonly string[] {
  return pinnedIds(pins, projects).filter((id) => id !== project)
}

export function sidebarProjects<T extends { readonly id: string }>(
  pins: PinnedProjects,
  projects: readonly T[],
  current: string | null,
): readonly T[] {
  const ids = pinnedIds(
    pins,
    projects.map((project) => project.id),
  )
  return projects.filter((project) => ids.includes(project.id) || project.id === current)
}
