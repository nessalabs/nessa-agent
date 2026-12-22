import type { GatewayAsk } from "./setup-sheet"

export type AppPermissions =
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | {
      readonly kind: "read"
      readonly requested: readonly GatewayAsk[]
      readonly off: readonly GatewayAsk[]
    }

export interface ProgramSignIn {
  readonly hand: number
  readonly kind: "replacing" | "failed" | "retrying"
  readonly wasRunning: boolean
}

export interface PermissionsReader<Source> {
  readonly source: Source | undefined
  readonly ask: number
  readonly reading: AppPermissions
  readonly waiting?: boolean
  readonly changing?: { readonly ask: number; readonly name: GatewayAsk }
  readonly failed?: { readonly name: GatewayAsk; readonly words: string }
  readonly signIn?: ProgramSignIn
}

export type PermissionsEvent<Source> =
  | { readonly type: "asked"; readonly source: Source; readonly ask: number }
  | {
      readonly type: "answered"
      readonly ask: number
      readonly reading: Extract<AppPermissions, { kind: "read" | "unread" }>
    }
  | {
      readonly type: "change"
      readonly source: Source
      readonly ask: number
      readonly name: GatewayAsk
    }
  | {
      readonly type: "changed"
      readonly ask: number
      readonly off: readonly GatewayAsk[]
    }
  | { readonly type: "refused"; readonly ask: number; readonly words: string }
  | { readonly type: "hand"; readonly source: Source; readonly hand: number }
  | {
      readonly type: "handed"
      readonly hand: number
      readonly signedIn: boolean
      readonly wasRunning: boolean
    }

export const unaskedPermissions: PermissionsReader<never> = {
  source: undefined,
  ask: 0,
  reading: { kind: "reading" },
}

export function permissionsAfter<Source>(
  reader: PermissionsReader<Source>,
  event: PermissionsEvent<Source>,
): PermissionsReader<Source> {
  switch (event.type) {
    case "asked":
      if (reader.source !== event.source)
        return {
          source: event.source,
          ask: event.ask,
          reading: { kind: "reading" },
          waiting: true,
        }
      if (reader.changing) return reader
      return { ...reader, ask: event.ask, waiting: true }
    case "answered":
      if (event.ask !== reader.ask) return reader
      return {
        ...reader,
        waiting: false,
        reading:
          event.reading.kind === "unread" && reader.reading.kind === "read"
            ? reader.reading
            : event.reading,
      }
    case "change":
      if (
        reader.source !== event.source ||
        reader.changing ||
        reader.reading.kind !== "read" ||
        !reader.reading.requested.includes(event.name)
      )
        return reader
      return {
        source: reader.source,
        ask: event.ask,
        reading: reader.reading,
        changing: { ask: event.ask, name: event.name },
        signIn: reader.signIn,
      }
    case "changed": {
      if (reader.changing?.ask !== event.ask || reader.reading.kind !== "read")
        return reader
      return {
        source: reader.source,
        ask: reader.ask,
        reading: { ...reader.reading, off: event.off },
        signIn: reader.signIn,
      }
    }
    case "refused": {
      if (reader.changing?.ask !== event.ask) return reader
      return {
        source: reader.source,
        ask: reader.ask,
        reading: reader.reading,
        failed: { name: reader.changing.name, words: event.words },
        signIn: reader.signIn,
      }
    }
    case "hand":
      if (reader.source !== event.source) return reader
      return {
        ...reader,
        signIn: {
          hand: event.hand,
          kind:
            reader.signIn === undefined || reader.signIn.kind === "replacing"
              ? "replacing"
              : "retrying",
          wasRunning: reader.signIn?.wasRunning ?? false,
        },
      }
    case "handed":
      if (reader.signIn?.hand !== event.hand) return reader
      return {
        ...reader,
        signIn: event.signedIn
          ? undefined
          : { hand: event.hand, kind: "failed", wasRunning: event.wasRunning },
      }
  }
}
