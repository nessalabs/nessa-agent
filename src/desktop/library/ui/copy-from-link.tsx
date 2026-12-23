import {
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react"
import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import { CopyPage } from "../../publish/ui/builders"
import type { ArtifactSource } from "../../workspace/application/ports"
import { LibraryHost } from "../library-host"
import type { LibraryMaking } from "./library-folders"
import type { LibraryShelf } from "./use-library-shelf"

export interface CopyFromLink {
  readonly making: Pick<LibraryMaking, "copy">
  readonly box: ReactNode
  readonly add: RefObject<HTMLButtonElement | null>
}

export function useCopyFromLink(
  { place, go, places }: Pick<LibraryShelf, "place" | "go" | "places">,
  copied: (artifact: ArtifactRef) => void,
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
        onOpen={({ artifact }) => {
          close()
          go({ type: "openAt", tab: "artifacts" })
          copied(artifact)
        }}
      />
    ) : null,
  }
}

export function useOpenCopy(
  source: Pick<ArtifactSource, "newest"> | undefined,
): (artifact: ArtifactRef) => void {
  const { openTab, shown } = useContext(LibraryHost)
  const turn = useRef(0)
  useEffect(
    () => () => {
      turn.current += 1
    },
    [shown],
  )
  return useCallback(
    ({ gatewayId, artifactId }) => {
      if (!source || !openTab) return
      turn.current += 1
      const asked = turn.current
      source.newest({ gatewayId, artifactId }).then(
        ({ version }) => {
          if (turn.current === asked) openTab({ ...version, gatewayId })
        },
        () => undefined,
      )
    },
    [source, openTab],
  )
}
