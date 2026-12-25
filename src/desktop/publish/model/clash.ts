export interface PageClash {
  readonly change: number
  readonly theirs: {
    readonly what?: string
    readonly personId: string
    readonly by: string
    readonly at: number
  }
  readonly yours: {
    readonly what?: string
    readonly personId: string
    readonly at: number
  }
  readonly merge:
    | { readonly kind: "not_started" }
    | { readonly kind: "merging" }
    | { readonly kind: "merged"; readonly version: number }
    | { readonly kind: "failed" }
}
