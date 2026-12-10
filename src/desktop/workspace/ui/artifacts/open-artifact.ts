import { useSyncExternalStore } from "react"
import type { FilePart } from "../../model/transcript"

export type ArtifactMode = "viewing" | "editing"
export type ArtifactWidth = "standard" | "wide"

export interface OpenArtifact {
  readonly sessionId: string
  readonly file: FilePart
  readonly mode: ArtifactMode
  readonly chatHidden: boolean
  readonly width: ArtifactWidth
}

let current: OpenArtifact | undefined
const listeners = new Set<() => void>()

let lastWidth: ArtifactWidth = "standard"

function set(next: OpenArtifact | undefined) {
  current = next
  if (next) lastWidth = next.width
  for (const listener of listeners) listener()
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

export function useOpenArtifact(sessionId: string): OpenArtifact | undefined {
  const open = useSyncExternalStore(subscribe, () => current)
  return open?.sessionId === sessionId ? open : undefined
}

export const artifacts = {
  open(sessionId: string, file: FilePart) {
    if (current?.sessionId === sessionId && current.file.name === file.name) {
      set(undefined)
      return
    }
    set({
      sessionId,
      file,
      mode: "viewing",
      chatHidden: false,
      width: current?.width ?? lastWidth,
    })
  },
  close() {
    set(undefined)
  },
  mode(mode: ArtifactMode) {
    if (current) set({ ...current, mode })
  },
  width(width: ArtifactWidth) {
    if (current) set({ ...current, width })
  },
  toggleChat() {
    if (current) set({ ...current, chatHidden: !current.chatHidden })
  },
}

export function isArtifact(file: FilePart): boolean {
  return artifactKind(file) !== undefined
}

export function artifactKind(file: FilePart): "markdown" | "html" | undefined {
  const type = file.mimeType.split(";")[0]?.trim().toLowerCase()
  if (type === "text/markdown" || /\.(md|markdown)$/i.test(file.name)) return "markdown"
  if (type === "text/html" || /\.html?$/i.test(file.name)) return "html"
  return undefined
}

export function artifactTitle(file: FilePart, body?: string): string {
  if (body) {
    const kind = artifactKind(file)
    const heading =
      kind === "markdown"
        ? /^#\s+(.+)$/m.exec(body)?.[1]
        : /<title>([^<]+)<\/title>/i.exec(body)?.[1]
    if (heading?.trim()) return heading.trim()
  }
  return file.name
    .replace(/\.[^.]+$/, "")
    .replace(/[-_]+/g, " ")
    .replace(/^./, (c) => c.toUpperCase())
}
