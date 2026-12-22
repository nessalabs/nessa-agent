export type ReleaseManifest = {
  readonly version: string
  readonly notes: string
  readonly pub_date: string
  readonly platforms: Readonly<
    Record<string, { readonly signature: string; readonly url: string }>
  >
}

export const CHECK_ONLY_SIGNATURE: string

export function updaterTarget(platform: string, arch: string): string

export function releaseManifest(release: {
  readonly version: string
  readonly notes: string
  readonly platforms: ReleaseManifest["platforms"]
  readonly published: string
}): ReleaseManifest

export function checkOnlyManifest(release: {
  readonly version: string
  readonly notes: string
  readonly target: string
  readonly origin: string
  readonly published: string
}): ReleaseManifest

export function defaultArtifacts(
  platform: string,
  version: string,
  targetDirectory?: string,
): readonly string[]
