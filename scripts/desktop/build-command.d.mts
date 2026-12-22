export function bundleResources(build: {
  readonly environment: Readonly<Record<string, string | undefined>>
  readonly present: (path: string) => boolean
}): Readonly<Record<string, string>>
