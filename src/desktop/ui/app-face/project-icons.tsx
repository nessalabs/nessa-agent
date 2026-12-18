import { createContext, useContext, useEffect, useSyncExternalStore } from "react"

export type ProjectIconLoader = (project: string) => Promise<string | null>

export interface ProjectIcon {
  readonly src: string | null
  readonly hue: number | null
}

const LoaderContext = createContext<ProjectIconLoader | null>(null)

export const ProjectIconsProvider = LoaderContext.Provider

export class ProjectIcons {
  private readonly found = new Map<string, ProjectIcon>()
  private readonly asked = new Set<string>()
  private readonly listeners = new Set<() => void>()

  constructor(
    private readonly hueOf: (src: string) => Promise<number | null> = imageHue,
  ) {}

  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  peek(project: string): ProjectIcon | undefined {
    return this.found.get(project)
  }

  ask(project: string, load: ProjectIconLoader): void {
    if (this.asked.has(project)) return
    this.asked.add(project)
    load(project).then(
      async (src) => {
        const hue = src ? await this.hueOf(src).catch(() => null) : null
        this.found.set(project, { src, hue })
        for (const listener of this.listeners) listener()
      },
      () => this.asked.delete(project),
    )
  }
}

export const projectIcons = new ProjectIcons()

export function useProjectIcon(project: string | undefined): ProjectIcon | undefined {
  const load = useContext(LoaderContext)
  useEffect(() => {
    if (project && load) projectIcons.ask(project, load)
  }, [project, load])
  const read = () => (project ? projectIcons.peek(project) : undefined)
  return useSyncExternalStore(projectIcons.subscribe, read, read)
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
  context.drawImage(image, 0, 0, side, side)
  const { data } = context.getImageData(0, 0, side, side)
  return dominantHue(data)
}

export function dominantHue(rgba: ArrayLike<number>): number | null {
  let x = 0
  let y = 0
  let weight = 0
  for (let at = 0; at + 3 < rgba.length; at += 4) {
    const r = (rgba[at] ?? 0) / 255
    const g = (rgba[at + 1] ?? 0) / 255
    const b = (rgba[at + 2] ?? 0) / 255
    const alpha = (rgba[at + 3] ?? 0) / 255
    const max = Math.max(r, g, b)
    const min = Math.min(r, g, b)
    const chroma = max - min
    if (chroma < 0.08 || alpha < 0.5) continue
    const hue =
      max === r
        ? ((g - b) / chroma) % 6
        : max === g
          ? (b - r) / chroma + 2
          : (r - g) / chroma + 4
    const angle = (hue * 60 * Math.PI) / 180
    const w = chroma * alpha
    x += Math.cos(angle) * w
    y += Math.sin(angle) * w
    weight += w
  }
  if (weight < 4) return null
  const degrees = (Math.atan2(y, x) * 180) / Math.PI
  return Math.round((degrees + 360) % 360)
}
