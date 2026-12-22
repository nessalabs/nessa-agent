import type { RecordSourceFactory } from "../../src/api.ts"
import type { PagesCloud } from "../pages-cloud.ts"

export const WENT_LIVE = "pages.went-live"
export const STANDING_AT_REST = "pages.standing-at-rest"

export type WentLive = { readonly edits: readonly string[] }
export type StandingAtRest = {
  readonly liveIsMine: boolean
  readonly hasLive: boolean
  readonly mineIsOffered: boolean
}

export type BuiltPage = {
  readonly cloud: PagesCloud
  readonly page: string
  standing?: StandingAtRest
}

const built = new Map<string, BuiltPage>()

export const editsIn = (html: string): readonly string[] =>
  [...html.matchAll(/<li>([^<]+)<\/li>/g)].map(([, edit]) => edit ?? "")

export const withEdits = (edits: readonly string[]): string =>
  `<!doctype html><title>Trip</title><ul>${[...new Set(edits)]
    .map((edit) => `<li>${edit}</li>`)
    .join("")}</ul>\n`

export function keepBuilt(directory: string, page: BuiltPage): void {
  built.set(directory, page)
}

export const builtIn = (directory: string): BuiltPage | undefined => built.get(directory)

export const builtPageRecords: RecordSourceFactory = (gateway) => ({
  records: [WENT_LIVE, STANDING_AT_REST],
  async rows(record) {
    const here = built.get(gateway.directory)
    if (here === undefined) return []
    if (record === STANDING_AT_REST)
      return here.standing === undefined
        ? []
        : [{ record, key: [here.page], value: here.standing }]
    return here.cloud
      .wentLive(here.page)
      .map((html, at) => ({ record, key: [at], value: { edits: editsIn(html) } }))
  },
})
