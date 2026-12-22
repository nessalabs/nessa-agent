import type { PublishSource } from "../application/ports"
import { ReturnFocus } from "./return-focus"
import { ShareBoxSurface } from "./share-box-surface"
import type { ShareAsk } from "./share-host"
import { useSharing } from "./use-sharing"

function focusComposer() {
  document.querySelector<HTMLElement>(".desktop-composer textarea")?.focus()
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
