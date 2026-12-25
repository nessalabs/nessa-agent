import { composerFieldSelector } from "../../model/composer-field"
import type { PublishSource } from "../application/ports"
import { ReturnFocus } from "./return-focus"
import { ShareBoxSurface } from "./share-box-surface"
import type { ShareAsk } from "./share-host"
import { useSharing } from "./use-sharing"

function focusComposer() {
  const field = `.desktop-composer ${composerFieldSelector}`
  const focused = document.querySelector<HTMLElement>(`[data-pane-focused] ${field}`)
  ;(focused ?? document.querySelector<HTMLElement>(field))?.focus()
}

export default function AskedShareBox({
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
