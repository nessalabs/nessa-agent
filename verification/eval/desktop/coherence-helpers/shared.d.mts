import type { Page } from "playwright"

export interface CoherenceScreen {
  readonly name: string
  readonly page: string
  readonly ready: string
  readonly size?: { readonly width: number; readonly height: number }
  readonly open?: (page: Page) => Promise<void>
}

export declare const keys: { readonly settings: string }

export declare function answerBrowserPane(page: Page): Promise<void>
