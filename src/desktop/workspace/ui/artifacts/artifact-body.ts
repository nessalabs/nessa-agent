import { useEffect, useState, useSyncExternalStore } from "react"
import { useReadHeldFile } from "../../../../conversation"
import type { FilePart } from "../../model/transcript"

const bodies = new Map<string, string>()
const edits = new Map<string, { text: string; version: number }>()
const listeners = new Set<() => void>()
let revision = 0

function changed() {
  revision += 1
  for (const listener of listeners) listener()
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

function editKey(sessionId: string, file: FilePart) {
  return `${sessionId}\n${file.name}`
}

export function useArtifactBody(sessionId: string, file: FilePart) {
  useSyncExternalStore(subscribe, () => revision)
  const read = useReadHeldFile(sessionId)
  const [failed, setFailed] = useState(false)
  const held = bodies.get(file.digest)
  useEffect(() => {
    if (held !== undefined || !read) return
    const controller = new AbortController()
    read(file, controller.signal)
      .then((blob) => blob.text())
      .then((text) => {
        bodies.set(file.digest, text)
        changed()
      })
      .catch(() => {
        if (!controller.signal.aborted) setFailed(true)
      })
    return () => controller.abort()
  }, [file, held, read])
  const edited = edits.get(editKey(sessionId, file))
  return {
    text: edited?.text ?? held,
    version: 1 + (edited?.version ?? 0),
    failed,
  }
}

export function saveArtifactEdit(sessionId: string, file: FilePart, text: string) {
  const key = editKey(sessionId, file)
  const before = edits.get(key)
  if ((before?.text ?? bodies.get(file.digest)) === text) return
  edits.set(key, { text, version: (before?.version ?? 0) + 1 })
  changed()
}
