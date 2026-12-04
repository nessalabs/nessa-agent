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
  | { readonly kind: "add"; readonly membershipIds: readonly string[] }
  | { readonly kind: "remove"; readonly membershipId: string }
  | { readonly kind: "name"; readonly principalId: string; readonly name: string }

export type TeamPageState =
  | { readonly kind: "idle"; readonly seq: number; readonly refusal?: TeamRefusal }
  | { readonly kind: "renaming"; readonly seq: number; readonly draft: string }
  | {
      readonly kind: "naming"
      readonly seq: number
      readonly principalId: string
      readonly was: string | undefined
      readonly draft: string
    }
  | { readonly kind: "moving"; readonly seq: number; readonly pick?: string }
  | { readonly kind: "deleting"; readonly seq: number; readonly blocked?: DeleteBlock }
  | { readonly kind: "adding"; readonly seq: number; readonly picks: readonly string[] }
  | { readonly kind: "sending"; readonly seq: number; readonly change: TeamChange }

export type TeamPageEvent =
  | { readonly type: "rename"; readonly name: string }
  | { readonly type: "edit"; readonly draft: string }
  | {
      readonly type: "namePerson"
      readonly principalId: string
      readonly name: string | undefined
    }
  | { readonly type: "move" }
  | { readonly type: "pick"; readonly parentId: string }
  | { readonly type: "delete" }
  | { readonly type: "addPeople" }
  | { readonly type: "picks"; readonly membershipIds: readonly string[] }
  | { readonly type: "remove"; readonly membershipId: string }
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

export const MAX_PERSON_NAME_CHARS = 64

export function personDisplayName(draft: string): string | undefined {
  const name = draft.trim()
  const chars = [...name]
  return chars.length === 0 ||
    chars.length > MAX_PERSON_NAME_CHARS ||
    chars.some((char) => /\p{Cc}/u.test(char))
    ? undefined
    : name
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
  if (state.kind === "naming") {
    const name = personDisplayName(state.draft)
    return name !== undefined && name !== state.was
      ? { kind: "name", principalId: state.principalId, name }
      : undefined
  }
  if (state.kind === "moving")
    return state.pick !== undefined && state.pick !== currentParent
      ? { kind: "move", parentId: state.pick }
      : undefined
  if (state.kind === "deleting") return { kind: "delete" }
  if (state.kind === "adding")
    return state.picks.length > 0
      ? { kind: "add", membershipIds: state.picks }
      : undefined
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
      return state.kind === "renaming" || state.kind === "naming"
        ? { ...state, draft: event.draft }
        : state
    case "namePerson":
      return state.kind === "idle"
        ? {
            kind: "naming",
            seq: state.seq,
            principalId: event.principalId,
            was: event.name,
            draft: event.name ?? "",
          }
        : state
    case "move":
      return state.kind === "idle" ? { kind: "moving", seq: state.seq } : state
    case "pick":
      return state.kind === "moving" ? { ...state, pick: event.parentId } : state
    case "delete":
      return state.kind === "idle" ? { kind: "deleting", seq: state.seq } : state
    case "addPeople":
      return state.kind === "idle" ? { kind: "adding", seq: state.seq, picks: [] } : state
    case "picks":
      return state.kind === "adding" ? { ...state, picks: event.membershipIds } : state
    case "remove":
      return state.kind === "idle"
        ? {
            kind: "sending",
            seq: state.seq + 1,
            change: { kind: "remove", membershipId: event.membershipId },
          }
        : state
    case "commit": {
      const change = changeOf(state, event.currentName, event.currentParent)
      if (change === undefined)
        return state.kind === "renaming" || state.kind === "naming" ? idle : state
      return { kind: "sending", seq: state.seq + 1, change }
    }
    case "cancel":
      return state.kind === "renaming" ||
        state.kind === "naming" ||
        state.kind === "moving" ||
        state.kind === "deleting" ||
        state.kind === "adding"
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

export interface TeamChanges {
  rename(revision: number, teamId: string, name: string): Promise<number>
  move(revision: number, teamId: string, parentId: string): Promise<number>
  delete(revision: number, teamId: string): Promise<number>
  addMember(revision: number, teamId: string, membershipId: string): Promise<number>
  removeMember(revision: number, teamId: string, membershipId: string): Promise<number>
  renamePerson(revision: number, principalId: string, name: string): Promise<number>
}

const alreadyDone: Readonly<Record<"add" | "remove", string>> = {
  add: "group_already_member",
  remove: "group_not_member",
}

export async function sendTeamChange(
  changes: TeamChanges,
  revision: number,
  teamId: string,
  change: TeamChange,
  codeOf: (error: unknown) => string | undefined,
): Promise<number> {
  const unlessDone = async (
    kind: "add" | "remove",
    at: number,
    send: () => Promise<number>,
  ) => {
    try {
      return await send()
    } catch (error) {
      if (codeOf(error) === alreadyDone[kind]) return at
      throw error
    }
  }
  switch (change.kind) {
    case "rename":
      return changes.rename(revision, teamId, change.name)
    case "move":
      return changes.move(revision, teamId, change.parentId)
    case "delete":
      return changes.delete(revision, teamId)
    case "name":
      return changes.renamePerson(revision, change.principalId, change.name)
    case "remove":
      return unlessDone("remove", revision, () =>
        changes.removeMember(revision, teamId, change.membershipId),
      )
    case "add": {
      let at = revision
      for (const membershipId of change.membershipIds) {
        const from = at
        at = await unlessDone("add", from, () =>
          changes.addMember(from, teamId, membershipId),
        )
      }
      return at
    }
  }
}
