export const generalSpace = "~general"

export function isGeneral(project: string): boolean {
  return project === generalSpace
}

export type PinnedSite = { readonly url: string; readonly name: string }

export const samplePins: readonly PinnedSite[] = [
  { url: "https://github.com/", name: "GitHub" },
  { url: "https://www.youtube.com/", name: "YouTube" },
]

export function sameSite(a: string, b: string): boolean {
  if (!URL.canParse(a) || !URL.canParse(b)) return a === b
  const host = (url: string) => new URL(url).host.replace(/^www\./, "")
  return host(a) === host(b)
}
