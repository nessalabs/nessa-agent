export function returnedFromProvider(pageUrl: string): boolean {
  return new URL(pageUrl).searchParams.has("state")
}
