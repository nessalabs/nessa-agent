import { useCallback, useEffect, useState } from "react"
import { useCloudSources } from "../../cloud"
import { artifactRefKey, type ArtifactRef } from "../../cloud/model/artifact-ref"
import { ShareBoxSurface } from "./share-box-surface"
import { ReturnFocus } from "./return-focus"
import { useSharing } from "./use-sharing"
import type { PublishSource } from "../application/ports"

const openEvent = "nessa-share-artifact"

export interface ShareAsk {
  readonly artifact: ArtifactRef
  readonly name: string
}

export function openShareBox(asked: ShareAsk) {
  window.dispatchEvent(new CustomEvent<ShareAsk>(openEvent, { detail: asked }))
}

export function ShareBoxHost() {
  const { publish } = useCloudSources()
  const [asked, setAsked] = useState<ShareAsk | null>(null)
  const close = useCallback(() => setAsked(null), [])
  useEffect(() => {
    const open = (event: Event) => {
      if (event instanceof CustomEvent) setAsked(event.detail as ShareAsk)
    }
    window.addEventListener(openEvent, open)
    return () => window.removeEventListener(openEvent, open)
  }, [])
  return publish && asked ? (
    <AskedBox
      key={artifactRefKey(asked.artifact)}
      source={publish}
      asked={asked}
      onClose={close}
    />
  ) : null
}

function focusComposer() {
  document.querySelector<HTMLElement>(".desktop-composer textarea")?.focus()
}

function AskedBox({
  source,
  asked,
  onClose,
}: {
  source: PublishSource
  asked: ShareAsk
  onClose: () => void
}) {
  const sharing = useSharing(source, { artifact: asked.artifact })
  return (
    <ReturnFocus value={focusComposer}>
      <ShareBoxSurface
        source={source}
        sharing={sharing}
        name={asked.name}
        onClose={onClose}
      />
    </ReturnFocus>
  )
}
