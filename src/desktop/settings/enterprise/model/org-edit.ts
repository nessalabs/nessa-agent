export type RuleKey = "listed" | "sharingOut" | "sharingIn"

export interface OrgRule {
  readonly listed: boolean
  readonly sharingOut: boolean
  readonly sharingIn: boolean
}

export interface OrgRuleRead {
  readonly revision: number
  readonly rule: OrgRule
  readonly chosen: boolean
}

export type RuleRefusal = "conflict" | "capacity" | "unavailable" | "forbidden" | "failed"

export type LeaveRefusal =
  "ofOne" | "refused" | "tooLarge" | "unavailable" | "forbidden" | "failed"

export interface RuleSave {
  readonly seq: number
  readonly revision: number
  readonly rule: OrgRule
}

export type LeaveStep =
  | { readonly kind: "idle" }
  | { readonly kind: "confirming" }
  | { readonly kind: "asking"; readonly seq: number }
  | { readonly kind: "asked" }
  | { readonly kind: "refused"; readonly refusal: LeaveRefusal }

export interface OrgEdit {
  readonly seq: number
  readonly saving: RuleSave | undefined
  readonly settled: { readonly revision: number; readonly rule: OrgRule } | undefined
  readonly ruleRefusal: RuleRefusal | undefined
  readonly rereads: number
  readonly leave: LeaveStep
}

export type OrgEditEvent =
  | { readonly type: "toggle"; readonly read: OrgRuleRead; readonly key: RuleKey }
  | { readonly type: "saved"; readonly seq: number; readonly revision: number }
  | { readonly type: "saveRefused"; readonly seq: number; readonly refusal: RuleRefusal }
  | { readonly type: "leaveOpen" }
  | { readonly type: "leaveCancel" }
  | { readonly type: "leaveConfirm" }
  | { readonly type: "leaveAnswered"; readonly seq: number }
  | {
      readonly type: "leaveRefused"
      readonly seq: number
      readonly refusal: LeaveRefusal
    }

export const noOrgEdit: OrgEdit = {
  seq: 0,
  saving: undefined,
  settled: undefined,
  ruleRefusal: undefined,
  rereads: 0,
  leave: { kind: "idle" },
}

export function shownRule(read: OrgRuleRead, edit: OrgEdit): OrgRule {
  if (edit.saving) return edit.saving.rule
  return edit.settled && read.revision < edit.settled.revision
    ? edit.settled.rule
    : read.rule
}

export function orgEditReducer(edit: OrgEdit, event: OrgEditEvent): OrgEdit {
  switch (event.type) {
    case "toggle": {
      if (edit.saving) return edit
      const seq = edit.seq + 1
      const rule = { ...event.read.rule, [event.key]: !event.read.rule[event.key] }
      return {
        ...edit,
        seq,
        ruleRefusal: undefined,
        saving: { seq, revision: event.read.revision, rule },
      }
    }
    case "saved":
      if (edit.saving?.seq !== event.seq) return edit
      return {
        ...edit,
        saving: undefined,
        settled: { revision: event.revision, rule: edit.saving.rule },
        rereads: edit.rereads + 1,
      }
    case "saveRefused":
      if (edit.saving?.seq !== event.seq) return edit
      return {
        ...edit,
        saving: undefined,
        ruleRefusal: event.refusal,
        rereads: edit.rereads + 1,
      }
    case "leaveOpen":
      if (edit.leave.kind !== "idle" && edit.leave.kind !== "refused") return edit
      return { ...edit, leave: { kind: "confirming" } }
    case "leaveCancel":
      if (edit.leave.kind !== "confirming") return edit
      return { ...edit, leave: { kind: "idle" } }
    case "leaveConfirm": {
      if (edit.leave.kind !== "confirming") return edit
      const seq = edit.seq + 1
      return { ...edit, seq, leave: { kind: "asking", seq } }
    }
    case "leaveAnswered":
      if (edit.leave.kind !== "asking" || edit.leave.seq !== event.seq) return edit
      return { ...edit, leave: { kind: "asked" } }
    case "leaveRefused":
      if (edit.leave.kind !== "asking" || edit.leave.seq !== event.seq) return edit
      return { ...edit, leave: { kind: "refused", refusal: event.refusal } }
  }
}
