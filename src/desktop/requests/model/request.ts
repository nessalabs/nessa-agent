export interface RequestText {
  readonly method: string
  readonly address: string
  readonly headers: string
  readonly body: string
  readonly bodyFile?: string
}

export interface Listed {
  readonly id: string
  readonly file?: string
  readonly name?: string
  readonly method: string
  readonly address: string
  readonly mark: string
}

export interface Found {
  readonly requests: readonly Listed[]
  readonly hasMore: boolean
  readonly ports?: readonly number[]
}

export type LookRefusal = "busy" | "unanswered" | "unavailable" | "not_allowed"

export type TextRefusal = LookRefusal | "gone" | "too_large"

export type SendRefusal =
  "nothing_there" | "too_late" | "nessas_own_port" | "not_allowed" | "busy" | "unanswered"

export interface NotAnswered {
  readonly why: SendRefusal
  readonly mayHaveArrived: boolean
}

export interface Header {
  readonly name: string
  readonly value: string
}

export interface Answer {
  readonly status: number
  readonly headers: readonly Header[]
  readonly body: Uint8Array
  readonly size: number
  readonly isCut: boolean
  readonly milliseconds: number
  readonly leftOut: readonly string[]
}

export const sameText = (a: RequestText, b: RequestText): boolean =>
  a.method === b.method &&
  a.address === b.address &&
  a.headers === b.headers &&
  a.body === b.body &&
  a.bodyFile === b.bodyFile
