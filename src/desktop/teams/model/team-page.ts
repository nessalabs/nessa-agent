import { maxTeamDepth } from "./team-tree"

export const teamRefusals = [
  "revision_conflict",
  "group_has_children",
  "group_owns_resources",
  "group_too_deep",
  "group_cycle",
  "group_capacity",
  "group_self_membership",
  "invalid_request",
  "group_not_found",
  "group_parent_not_found",
  "group_root_fixed",
  "unavailable",
] as const

export type TeamRefusal = (typeof teamRefusals)[number]

export function teamRefusal(code: string | undefined): TeamRefusal {
  return teamRefusals.find((known) => known === code) ?? "unavailable"
}

export type TeamChange =
  | { readonly kind: "rename"; readonly name: string }
  | { readonly kind: "move"; readonly parentId: string }
  | { readonly kind: "delete" }

export type TeamPageState =
  | { readonly kind: "idle"; readonly seq: number; readonly refusal?: TeamRefusal }
  | { readonly kind: "renaming"; readonly seq: number; readonly draft: string }
  | { readonly kind: "moving"; readonly seq: number; readonly pick?: string }
  | { readonly kind: "deleting"; readonly seq: number }
  | { readonly kind: "sending"; readonly seq: number; readonly change: TeamChange }

export type TeamPageEvent =
  | { readonly type: "rename"; readonly name: string }
  | { readonly type: "edit"; readonly draft: string }
  | { readonly type: "move" }
  | { readonly type: "pick"; readonly parentId: string }
  | { readonly type: "delete" }
  | {
      readonly type: "commit"
      readonly currentName: string
      readonly currentParent: string | null
    }
  | { readonly type: "cancel" }
  | { readonly type: "settled"; readonly seq: number }
  | { readonly type: "refused"; readonly seq: number; readonly code: TeamRefusal }

export const initialTeamPage: TeamPageState = { kind: "idle", seq: 0 }

export const maxTeamName = 80

const isControl = (code: number) => code < 0x20 || (code >= 0x7f && code <= 0x9f)

export function teamName(draft: string): string | undefined {
  const name = draft.trim()
  if (name.length === 0 || [...name].length > maxTeamName) return undefined
  if ([...name].some((char) => isControl(char.codePointAt(0) ?? 0))) return undefined
  return name
}

function changeOf(
  state: TeamPageState,
  currentName: string,
  currentParent: string | null,
): TeamChange | undefined {
  if (state.kind === "renaming") {
    const name = teamName(state.draft)
    return name !== undefined && name !== currentName
      ? { kind: "rename", name }
      : undefined
  }
  if (state.kind === "moving")
    return state.pick !== undefined && state.pick !== currentParent
      ? { kind: "move", parentId: state.pick }
      : undefined
  if (state.kind === "deleting") return { kind: "delete" }
  return undefined
}

export function teamPageReducer(
  state: TeamPageState,
  event: TeamPageEvent,
): TeamPageState {
  const idle: TeamPageState = { kind: "idle", seq: state.seq }
  switch (event.type) {
    case "rename":
      return state.kind === "idle"
        ? { kind: "renaming", seq: state.seq, draft: event.name }
        : state
    case "edit":
      return state.kind === "renaming"
        ? { ...state, draft: [...event.draft].slice(0, maxTeamName).join("") }
        : state
    case "move":
      return state.kind === "idle" ? { kind: "moving", seq: state.seq } : state
    case "pick":
      return state.kind === "moving" ? { ...state, pick: event.parentId } : state
    case "delete":
      return state.kind === "idle" ? { kind: "deleting", seq: state.seq } : state
    case "commit": {
      const change = changeOf(state, event.currentName, event.currentParent)
      if (change === undefined) return state.kind === "renaming" ? idle : state
      return { kind: "sending", seq: state.seq + 1, change }
    }
    case "cancel":
      return state.kind === "renaming" ||
        state.kind === "moving" ||
        state.kind === "deleting"
        ? idle
        : state
    case "settled":
      return state.kind === "sending" && event.seq === state.seq ? idle : state
    case "refused":
      return state.kind === "sending" && event.seq === state.seq
        ? { kind: "idle", seq: state.seq, refusal: event.code }
        : state
  }
}

export function refusalText(code: TeamRefusal): string {
  switch (code) {
    case "revision_conflict":
      return "Teams changed just now. Try again."
    case "group_has_children":
      return "It still has teams inside it."
    case "group_owns_resources":
      return "It still owns work."
    case "group_too_deep":
      return `That would nest teams more than ${maxTeamDepth} deep.`
    case "group_cycle":
      return "A team can't go inside itself."
    case "group_capacity":
      return "This organization has as many teams as it can hold."
    case "group_self_membership":
      return "Another admin changes your own place in a team."
    case "group_not_found":
    case "group_parent_not_found":
      return "That team isn't there any more."
    case "group_root_fixed":
      return "The top team stays where it is."
    case "invalid_request":
      return "That name can't be used."
    case "unavailable":
      return "That didn't go through. Try again."
  }
}
