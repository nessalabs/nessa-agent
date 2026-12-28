import contract from "../../../protocol/defaults/vault-contract.json"
import {
  VaultRefusal,
  type VaultSource,
  type VaultState,
  type VaultStatus,
} from "../application/ports"

export const pretendCode = "AAAA-BBBB-CCCC-DDDD-EEEE-FFFF-GGGG"

const codeSetAt = 1_798_000_000_000

export class PretendVault implements VaultSource {
  state: VaultState
  password: string | undefined
  codeSetAt: number | undefined
  retryAfterSeconds = 0
  keyStore = true
  keyLost = false
  dropAfterConfirm = false
  readonly calls: string[] = []
  private made: string | undefined
  private typedBack = false

  constructor(password?: string, codeSetAt?: number) {
    this.password = password
    this.codeSetAt = codeSetAt
    this.state = password === undefined ? "unconfigured" : "locked"
  }

  forgetCode() {
    this.made = undefined
    this.typedBack = false
  }

  status = async (): Promise<VaultStatus> => ({
    state: this.state,
    shortPassword: this.keyStore,
    retryAfterSeconds: this.retryAfterSeconds,
    ...(this.codeSetAt === undefined ? {} : { recoveryCodeSetAtMs: this.codeSetAt }),
  })
  setup = async (password: string): Promise<VaultState> => {
    this.calls.push(`setup ${password}`)
    this.take(password)
    return (this.state = "unlocked")
  }
  unlock = async (password: string): Promise<VaultState> => {
    this.calls.push(`unlock ${password}`)
    if (this.retryAfterSeconds > 0) throw new VaultRefusal("vault_cooldown")
    if (this.keyLost) throw new VaultRefusal("vault_device_key_missing")
    if (password !== this.password) throw new VaultRefusal("vault_wrong_passphrase")
    return (this.state = "unlocked")
  }
  changePassphrase = async (password: string) => {
    this.calls.push(`change ${password}`)
    this.take(password)
    this.keyLost = false
    this.state = "locked"
    return "locked" as const
  }
  makeRecoveryCode = async () => {
    this.calls.push("make")
    return (this.made = pretendCode)
  }
  confirmRecoveryCode = async (code: string): Promise<VaultState> => {
    this.calls.push(`confirm ${code}`)
    if (this.made === undefined) throw new VaultRefusal("vault_recovery_code_needed")
    if (code !== this.made) throw new VaultRefusal("vault_wrong_recovery_code")
    if (this.state !== "unconfigured") this.codeSetAt = codeSetAt
    else if (this.dropAfterConfirm) this.dropAfterConfirm = false
    else this.typedBack = true
    return this.state
  }
  unlockWithRecoveryCode = async (code: string): Promise<VaultState> => {
    this.calls.push(`code ${code}`)
    if (code !== pretendCode) throw new VaultRefusal("vault_wrong_recovery_code")
    this.retryAfterSeconds = 0
    return (this.state = "unlocked")
  }
  lock = async (): Promise<VaultState> => (this.state = "locked")

  private take(password: string) {
    const short = Array.from(password).length < contract.minimumAloneCharacters
    if (short && this.codeSetAt === undefined && !this.typedBack)
      throw new VaultRefusal("vault_recovery_code_needed")
    if (this.typedBack) this.codeSetAt = codeSetAt
    this.forgetCode()
    this.password = password
  }
}
