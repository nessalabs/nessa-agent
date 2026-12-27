export type GithubView =
  | { readonly kind: "signedOut"; readonly ended?: string; readonly installUrl: string }
  | {
      readonly kind: "connecting"
      readonly userCode: string
      readonly verificationUri: string
      readonly expiresInSeconds: number
      readonly installUrl: string
    }
  | {
      readonly kind: "connected"
      readonly accountId: number
      readonly login: string
      readonly liveEvents?: {
        readonly enabled: boolean
        readonly repositories: number
        readonly gaps: number
      }
      readonly unrecorded?: string
      readonly installUrl: string
    }

export type GithubOutcome =
  | { readonly ok: true; readonly view: GithubView }
  | { readonly ok: false; readonly sentence: string }
