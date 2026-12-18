import type {
  AdminAnswer,
  AdminChange,
  AdminRow,
  InspectedInvite,
  InviteRow,
  PeoplePage,
} from "../model/enterprise-admin"

export class AdminRefusal extends Error {
  constructor(readonly code: string) {
    super(code)
  }
}

export interface EnterpriseAdmin {
  invites(): Promise<readonly InviteRow[]>
  admins(): Promise<readonly AdminRow[]>
  people(query: string, after: string | null): Promise<PeoplePage>
  inspectInvite(token: string): Promise<InspectedInvite>
  join(token: string): Promise<void>
  run(change: AdminChange, expectedRevision: number): Promise<AdminAnswer>
}

export const codeOf = (error: unknown): string =>
  error instanceof AdminRefusal ? error.code : "failed"
