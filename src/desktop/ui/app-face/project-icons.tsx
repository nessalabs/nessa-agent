import { createContext, useContext, useEffect, useSyncExternalStore } from "react"
import { extractPalette } from "../../model/image-palette"

export type ProjectIconLoader = (project: string) => Promise<string | null>

export interface ProjectIcon {
  readonly src: string | null
  readonly hue: number | null
}

const LoaderContext = createContext<ProjectIconLoader | null>(null)

export const ProjectIconsProvider = LoaderContext.Provider

export class ProjectIcons {
  private readonly found = new Map<string, ProjectIcon>()
  private readonly asked = new Map<string, number>()
  private asks = 0
  private readonly listeners = new Set<() => void>()

  constructor(
    private readonly hueOf: (src: string) => Promise<number | null> = imageHue,
  ) {}

  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  forget(keep: (project: string) => boolean): void {
    for (const project of [...this.asked.keys()])
      if (!keep(project)) this.asked.delete(project)
    let changed = false
    for (const project of [...this.found.keys()]) {
      if (keep(project)) continue
      this.found.delete(project)
      changed = true
    }
    if (changed) for (const listener of this.listeners) listener()
  }

  peek(project: string): ProjectIcon | undefined {
    return this.found.get(project)
  }

  ask(project: string, load: ProjectIconLoader): void {
    if (this.asked.has(project)) return
    const ask = ++this.asks
    this.asked.set(project, ask)
    const current = () => this.asked.get(project) === ask
    load(project).then(
      async (src) => {
        const hue = src ? await this.hueOf(src).catch(() => null) : null
        if (!current()) return
        this.found.set(project, { src, hue })
        for (const listener of this.listeners) listener()
      },
      () => {
        if (current()) this.asked.delete(project)
      },
    )
  }
}

export const projectIcons = new ProjectIcons()

export function useProjectIcon(project: string | undefined): ProjectIcon | undefined {
  const load = useContext(LoaderContext)
  const read = () => (project ? projectIcons.peek(project) : undefined)
  const icon = useSyncExternalStore(projectIcons.subscribe, read, read)
  const missing = icon === undefined
  useEffect(() => {
    if (project && load && missing) projectIcons.ask(project, load)
  }, [project, load, missing])
  return icon
}

function imageHue(src: string): Promise<number | null> {
  return new Promise((resolve) => {
    const image = new Image()
    image.onload = () => resolve(hueOfPixels(image))
    image.onerror = () => resolve(null)
    image.src = src
  })
}

function hueOfPixels(image: HTMLImageElement): number | null {
  const side = 16
  const canvas = document.createElement("canvas")
  canvas.width = side
  canvas.height = side
  const context = canvas.getContext("2d", { willReadFrequently: true })
  if (!context) return null
  try {
    context.drawImage(image, 0, 0, side, side)
    return dominantHue(context.getImageData(0, 0, side, side).data)
  } catch {
    return null
  }
}

export function dominantHue(rgba: ArrayLike<number>): number | null {
  const vivid = extractPalette(rgba, 3).filter((each) => each.color.c >= 0.04)
  const main = vivid.sort((a, b) => b.weight - a.weight)[0]
  return main ? Math.round(main.color.h) % 360 : null
}
