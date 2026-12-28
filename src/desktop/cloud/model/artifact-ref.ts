import { qualifyEntityId } from "../../workspace/model/gateway-id"

export interface ArtifactRef {
  readonly gatewayId: string
  readonly artifactId: string
}

export function artifactRefKey(artifact: ArtifactRef): string {
  return qualifyEntityId(artifact.gatewayId, artifact.artifactId)
}

export function sameArtifactRef(a: ArtifactRef, b: ArtifactRef): boolean {
  return a.gatewayId === b.gatewayId && a.artifactId === b.artifactId
}
