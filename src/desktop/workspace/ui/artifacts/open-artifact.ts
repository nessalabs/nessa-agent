import { useSyncExternalStore } from "react"
import type { FilePart } from "../../model/transcript"

export type ArtifactMode = "viewing" | "editing"

export interface OpenArtifact {
  readonly sessionId: string
  readonly file: FilePart
  readonly mode: ArtifactMode
  readonly chatHidden: boolean
  readonly width: number
}

let current: OpenArtifact | undefined
const listeners = new Set<() => void>()

function set(next: OpenArtifact | undefined) {
  current = next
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
      width: current?.width ?? 0.6,
    })
  },
  close() {
    set(undefined)
  },
  mode(mode: ArtifactMode) {
    if (current) set({ ...current, mode })
  },
  toggleChat() {
    if (current) set({ ...current, chatHidden: !current.chatHidden })
  },
  resize(width: number) {
    if (current) set({ ...current, width: Math.min(0.75, Math.max(0.35, width)) })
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
