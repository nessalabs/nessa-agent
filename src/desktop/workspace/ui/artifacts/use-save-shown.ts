import { useCallback, useRef, useState } from "react"
import {
  HELD_FILE_NOT_SAVED_TEXT,
  useSaveBytes,
  useSaveHeldFile,
  type HeldFileSaving,
} from "../../../../conversation"
import { useRaiseFailure } from "../../../toasts"
import type { FilePart } from "../../model/transcript"

export interface SavingFile {
  readonly saving: HeldFileSaving
  readonly save: (() => void) | undefined
}

const nothing = { digest: "", mimeType: "", size: 0 }

export function useSaveShown(
  sessionId: string,
  file: FilePart | undefined,
  unsaved: string | undefined,
): SavingFile {
  const held = useSaveHeldFile(sessionId, file ?? nothing, file?.name ?? "")
  const keep = useSaveBytes()
  const [saving, setSaving] = useState<HeldFileSaving>({ state: "idle" })
  const going = useRef(false)
  const raise = useRaiseFailure()
  const artifactId = file?.artifactId
  const name = file?.name
  const mimeType = file?.mimeType
  const saveUnsaved = useCallback(() => {
    if (!keep || name === undefined || unsaved === undefined || going.current) return
    going.current = true
    setSaving({ state: "saving" })
    keep(new Blob([unsaved], { type: mimeType }), name)
      .then(
        () => setSaving({ state: "idle" }),
        () => {
          setSaving({ state: "failed" })
          raise({ key: `save:${artifactId}`, title: HELD_FILE_NOT_SAVED_TEXT })
        },
      )
      .finally(() => {
        going.current = false
      })
  }, [artifactId, keep, mimeType, name, raise, unsaved])
  if (!file) return { saving: held.saving, save: undefined }
  return unsaved === undefined ? held : { saving, save: keep && saveUnsaved }
}
