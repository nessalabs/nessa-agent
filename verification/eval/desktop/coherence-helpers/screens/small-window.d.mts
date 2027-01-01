import type { Page } from "playwright"
import type { CoherenceScreen } from "../shared.mjs"

export declare const screens: readonly (Required<CoherenceScreen> & {
  readonly check: (page: Page) => Promise<readonly string[]>
})[]
