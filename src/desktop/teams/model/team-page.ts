export type DeleteBlock = "children" | "owns"

const deleteBlocks: Readonly<Record<string, DeleteBlock>> = {
  group_has_children: "children",
  group_owns_resources: "owns",
}

export interface TeamRefusal {
  readonly code: string | undefined
  readonly change: TeamChange["kind"] | "create"
}

export type TeamChange =
  | { readonly kind: "rename"; readonly name: string }
  | { readonly kind: "move"; readonly parentId: string }
  | { readonly kind: "delete" }

export type TeamPageState =
  | { readonly kind: "idle"; readonly seq: number; readonly refusal?: TeamRefusal }
  | { readonly kind: "renaming"; readonly seq: number; readonly draft: string }
  | { readonly kind: "moving"; readonly seq: number; readonly pick?: string }
  | { readonly kind: "deleting"; readonly seq: number; readonly blocked?: DeleteBlock }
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
  | { readonly type: "refused"; readonly seq: number; readonly code: string | undefined }

export const initialTeamPage: TeamPageState = { kind: "idle", seq: 0 }

export function teamName(draft: string): string | undefined {
  const name = draft.trim()
  return name.length === 0 ? undefined : name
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
      return state.kind === "renaming" ? { ...state, draft: event.draft } : state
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
    case "refused": {
      if (state.kind !== "sending" || event.seq !== state.seq) return state
      const blocked =
        state.change.kind === "delete" &&
        event.code !== undefined &&
        Object.hasOwn(deleteBlocks, event.code)
          ? deleteBlocks[event.code]
          : undefined
      if (blocked) return { kind: "deleting", seq: state.seq, blocked }
      return {
        kind: "idle",
        seq: state.seq,
        refusal: { code: event.code, change: state.change.kind },
      }
    }
  }
}
