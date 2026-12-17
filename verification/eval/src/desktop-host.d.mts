export declare const STARTING: { readonly key: string; readonly waitMs: number }

export declare function gatewayHost(options: {
  readonly endpoint: string | null
  readonly credential: string | null
  readonly notices?: boolean
  readonly starting?: { readonly key: string; readonly waitMs: number } | null
  readonly setup?: boolean
  readonly panel?: boolean
  readonly zoomSteps?: readonly number[] | null
  readonly firstLaunch?: boolean
}): void
