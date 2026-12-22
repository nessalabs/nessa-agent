import {
  codeReducer,
  makingCode,
  type CodeEvent,
  type CodeState,
  type Refused,
} from "../model/recovery-code"
import { VaultRefusal, type VaultFailure, type VaultSource } from "./ports"

type CodeSource = Pick<VaultSource, "makeRecoveryCode" | "confirmRecoveryCode">

export class RecoveryCodeController {
  private state: CodeState<VaultFailure> | undefined
  private attempts = 0
  private listeners = new Set<() => void>()

  constructor(private readonly source: CodeSource) {}

  snapshot = () => this.state?.step
  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }
  start = () => {
    this.stop()
    this.state = makingCode(this.attempts + 1)
    this.tell()
    void this.make()
  }
  saved = () => this.apply({ kind: "saved" })
  showAgain = () => this.apply({ kind: "show_again" })
  makeAgain = () => {
    if (this.apply({ kind: "make_again" })) void this.make()
  }
  confirm = async (typed: string) => {
    if (!this.apply({ kind: "typed_back" }) || !this.state) return
    const { attempt } = this.state
    try {
      await this.source.confirmRecoveryCode(typed)
      this.apply({ kind: "taken", attempt })
    } catch (cause) {
      const failure = refusal(cause, "vault_recovery_code_not_confirmed")
      this.apply({ kind: "refused", attempt, means: meaning(failure), failure })
    }
  }
  stop = () => {
    this.attempts = this.state?.attempt ?? this.attempts
    this.state = undefined
  }

  private async make() {
    if (!this.state) return
    const { attempt } = this.state
    try {
      const code = await this.source.makeRecoveryCode()
      this.apply({ kind: "made", attempt, code })
    } catch (cause) {
      const failure = refusal(cause, "vault_unavailable")
      this.apply({ kind: "refused", attempt, means: "gone", failure })
    }
  }
  private apply(event: CodeEvent<VaultFailure>): boolean {
    const before = this.state
    if (!before) return false
    this.state = codeReducer(before, event)
    if (this.state === before) return false
    this.tell()
    return true
  }
  private tell() {
    for (const listener of this.listeners) listener()
  }
}

function refusal(cause: unknown, lost: VaultFailure): VaultFailure {
  return cause instanceof VaultRefusal ? cause.code : lost
}

function meaning(failure: VaultFailure): Refused {
  switch (failure) {
    case "vault_wrong_recovery_code":
    case "vault_recovery_code_invalid":
    case "vault_busy":
      return "mistyped"
    case "vault_recovery_code_not_confirmed":
      return "unsure"
    default:
      return "gone"
  }
}
