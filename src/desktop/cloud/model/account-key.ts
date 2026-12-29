export interface KeyRequest {
  readonly requestId: string
  readonly name: string
  readonly number: string
  readonly at: number
  readonly until: number
}

export interface KeyDevice {
  readonly deviceId: string
  readonly name: string
  readonly kind: "computer" | "phone" | "browser"
  readonly here: boolean
  readonly opens?: boolean
  readonly signedIn: boolean
  readonly nessaLetInAt?: number
}

export type ServerAccess = "only_me" | "servers" | "changing"

export interface NessaHelp {
  readonly nessaHelps?: boolean
}

export type AccountKeyStanding =
  | ({ readonly kind: "none" } & NessaHelp)
  | ({
      readonly kind: "locked"
      readonly version: number
      readonly devices: readonly string[]
    } & NessaHelp)
  | ({
      readonly kind: "waiting"
      readonly version: number
      readonly requestId: string
      readonly devices: readonly string[]
      readonly number?: string
      readonly confirmed: boolean
      readonly until: number
    } & NessaHelp)
  | ({
      readonly kind: "open"
      readonly servers: ServerAccess
      readonly requests: readonly KeyRequest[]
      readonly numberPending?: true
      readonly codeWaits?: true
    } & NessaHelp)
  | { readonly kind: "replaced"; readonly version: number }

export type AccountKeyChange =
  | { readonly kind: "create"; readonly nessaHelps?: true }
  | { readonly kind: "let_nessa_help"; readonly understood: true }
  | { readonly kind: "stop_nessa_help" }
  | { readonly kind: "open_with_nessa" }
  | { readonly kind: "ask_devices" }
  | { readonly kind: "confirm"; readonly requestId: string; readonly number: string }
  | { readonly kind: "stop_asking" }
  | { readonly kind: "use_recovery_code"; readonly code: string }
  | { readonly kind: "start_over"; readonly version: number; readonly understood: true }
  | { readonly kind: "accept_replaced"; readonly version: number }
  | { readonly kind: "replace_code"; readonly old: "lost" | { readonly typed: string } }
  | { readonly kind: "approve"; readonly requestId: string; readonly number: string }
  | { readonly kind: "turn_away"; readonly requestId: string }
  | { readonly kind: "remove_device"; readonly deviceId: string; readonly code: string }
  | { readonly kind: "sign_out_device"; readonly deviceId: string }
  | { readonly kind: "let_servers_unlock"; readonly understood: true }
  | { readonly kind: "stop_servers" }
