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
import { LOCAL_GATEWAY_ID } from "../../workspace/model/gateway-id"
import type { Channel } from "../../workspace/model/workspace-index"
import { LibraryHost } from "../library-host"
import { copyPlaces, placeOpen } from "../model/copy-places"
import type { LibraryMaking } from "./library-folders"
import type { LibraryFolders } from "./use-library-folders"
import type { LibraryShelf } from "./use-library-shelf"

export interface CopyFromLink {
  readonly making: Pick<LibraryMaking, "copy">
  readonly box: ReactNode
  readonly add: RefObject<HTMLButtonElement | null>
}

export function useCopyFromLink(
  {
    place,
    go,
    places,
    folders,
  }: Pick<LibraryShelf, "place" | "go" | "places"> & {
    readonly folders: Pick<LibraryFolders, "all">
  },
  channels: readonly Channel[],
  copied: (artifact: ArtifactRef) => void,
): CopyFromLink {
  const [asking, setAsking] = useState(false)
  const add = useRef<HTMLButtonElement>(null)
  const { pages } = places.known
  const publishes = pages !== undefined && pages !== "absent"
  const choices = useMemo(
    () => copyPlaces(folders.all, channels, LOCAL_GATEWAY_ID),
    [folders.all, channels],
  )
  const here = placeOpen(place, choices, channels, LOCAL_GATEWAY_ID)
  const offered = publishes && here !== undefined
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
        places={choices}
        {...(here ? { startsAt: here } : {})}
        onClose={close}
        onOpen={({ artifact }, chosen) => {
          close()
          go({
            type: "openAt",
            tab: "artifacts",
            ...choices.find(({ id }) => id === chosen?.id)?.opens,
          })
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
