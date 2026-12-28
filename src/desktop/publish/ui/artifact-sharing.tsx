import { createContext, useContext, useMemo, type ReactNode } from "react"
import { useCloudSources } from "../../cloud"
import { artifactRefKey, type ArtifactRef } from "../../cloud/model/artifact-ref"
import type { PublishSource } from "../application/ports"
import { useSharing, type Sharing } from "./use-sharing"

interface SharedArtifact {
  readonly source: PublishSource
  readonly sharing: Sharing
}

const SharedArtifactContext = createContext<SharedArtifact | null>(null)

export const useSharedArtifact = () => useContext(SharedArtifactContext)

interface ArtifactSharingProps {
  readonly artifact: ArtifactRef
  readonly children: ReactNode
}

export function ArtifactSharing({ artifact, children }: ArtifactSharingProps) {
  const { publish } = useCloudSources()
  return publish ? (
    <Read key={artifactRefKey(artifact)} source={publish} artifact={artifact}>
      {children}
    </Read>
  ) : (
    children
  )
}

function Read({
  source,
  artifact,
  children,
}: ArtifactSharingProps & { source: PublishSource }) {
  const sharing = useSharing(source, { artifact })
  const value = useMemo(() => ({ source, sharing }), [source, sharing])
  return <SharedArtifactContext value={value}>{children}</SharedArtifactContext>
}
