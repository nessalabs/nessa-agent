import { useMemo, useRef, useState, type ReactNode, type RefObject } from "react"
import { CopyPage } from "../../publish/ui/builders"
import type { LibraryMaking } from "./library-folders"
import type { LibraryShelf } from "./use-library-shelf"

export interface CopyFromLink {
  readonly making: Pick<LibraryMaking, "copy">
  readonly box: ReactNode
  readonly add: RefObject<HTMLButtonElement | null>
}

export function useCopyFromLink(
  { place, go, places }: Pick<LibraryShelf, "place" | "go" | "places">,
  copied: () => void,
): CopyFromLink {
  const [asking, setAsking] = useState(false)
  const add = useRef<HTMLButtonElement>(null)
  const { pages } = places.known
  const publishes = pages !== undefined && pages !== "absent"
  const offered = publishes && place.project === null && place.folder === null
  const making = useMemo(
    () => (offered ? { copy: () => setAsking(true) } : {}),
    [offered],
  )
  const close = () => {
    setAsking(false)
    requestAnimationFrame(() => add.current?.focus())
  }
  return {
    making,
    add,
    box: asking ? (
      <CopyPage
        onClose={close}
        onOpen={() => {
          close()
          go({ type: "openAt", tab: "artifacts" })
          copied()
        }}
      />
    ) : null,
  }
}
