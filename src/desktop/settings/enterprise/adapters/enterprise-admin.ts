import type {
  AdminAnswer,
  AdminChange,
  AdminRow,
  InspectedInvite,
  InviteRows,
  PeoplePage,
  WaitingInvite,
} from "../model/enterprise-admin"

export class AdminRefusal extends Error {
  constructor(readonly code: string) {
    super(code)
  }
}

export interface AdminChangeSteps {
  readonly signal: AbortSignal
  signingIn(open: () => void): void
  signedIn(): void
}

export interface EnterpriseAdmin {
  invites(): Promise<InviteRows>
  admins(): Promise<readonly AdminRow[]>
  people(query: string, after: string | null): Promise<PeoplePage>
  inspectInvite(token: string): Promise<InspectedInvite>
  waitingInvite(): Promise<WaitingInvite | null>
  join(token: string): Promise<void>
  run(
    change: AdminChange,
    expectedRevision: number,
    steps: AdminChangeSteps,
  ): Promise<AdminAnswer>
}

export const codeOf = (error: unknown): string =>
  error instanceof AdminRefusal ? error.code : "failed"
