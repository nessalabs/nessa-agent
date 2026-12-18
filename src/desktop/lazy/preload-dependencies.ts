export interface PreloadHost {
  readonly hostType: "html" | "js"
}

export function preloadedWithLazyChunk(
  _filename: string,
  dependencies: readonly string[],
  { hostType }: PreloadHost,
): string[] {
  if (hostType === "html") return [...dependencies]
  return dependencies.filter((dependency) => dependency.endsWith(".css"))
}
