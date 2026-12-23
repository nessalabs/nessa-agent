import {
  VaultRefusal,
  type BiometricStatus,
  type VaultSource,
  type VaultFailure,
  type VaultStatus,
} from "./ports"
export type VaultDialog =
  | { readonly kind: "closed" }
  | { readonly kind: "checking" }
  | { readonly kind: "unavailable"; readonly failure: VaultFailure }
  | (Open & { readonly kind: "setup"; readonly needsCode?: true | undefined })
  | (Open & {
      readonly kind: "unlock"
      readonly way: "password" | "code"
      /** The system's Touch ID prompt is up. */
      readonly fingerprint?: boolean
    })
  | (Open & { readonly kind: "new-password" })
interface Open {
  readonly standing: VaultStatus
  readonly busy: boolean
  readonly failure?: VaultFailure
  readonly biometric?: BiometricStatus
}
type OpenDialog = Extract<VaultDialog, Open>
const none: BiometricStatus = { available: false, saved: false }
/** Coalesces protected-use requests into one dialog. It stores lifecycle only;
 * passphrase input belongs to the transient form and is not retained here. */
export class VaultController {
  private view: VaultDialog = { kind: "closed" }
  private listeners = new Set<() => void>()
  private pending:
    { promise: Promise<boolean>; resolve: (accepted: boolean) => void } | undefined
  private active = true
  private readRevision = 0
  /** The request whose Touch ID prompt has been shown on its own already. */
  private prompted: Promise<boolean> | undefined
  constructor(private readonly source: VaultSource) {}
  snapshot = () => this.view
  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => {
      this.listeners.delete(listener)
    }
  }
  private publish(view: VaultDialog) {
    if (!this.active) return
    this.view = view
    for (const listener of this.listeners) listener()
  }
  activate() {
    this.active = true
  }
  ensure = (showLoading = false): Promise<boolean> => {
    if (this.pending) return this.pending.promise
    let resolve!: (accepted: boolean) => void
    const promise = new Promise<boolean>((done) => {
      resolve = done
    })
    this.pending = { promise, resolve }
    void this.read(showLoading)
    return promise
  }
  private async read(showLoading = false) {
    const pending = this.pending
    const revision = ++this.readRevision
    if (!pending) return
    if (showLoading) this.publish({ kind: "checking" })
    try {
      const standing = await this.source.status()
      if (!this.active || this.pending !== pending || revision !== this.readRevision)
        return
      if (standing.state === "unlocked") {
        this.finish(true)
        return
      }
      // Read only where Touch ID can exist, so no other source waits on it.
      const biometric = this.source.biometrics ? await this.biometricStatus() : none
      if (!this.active || this.pending !== pending || revision !== this.readRevision)
        return
      const kind = standing.state === "unconfigured" ? "setup" : "unlock"
      const failure = this.view.kind === kind ? lasting(this.view.failure) : undefined
      this.publish(
        formFor(standing, {
          ...(this.source.biometrics ? { biometric } : {}),
          ...(failure ? { failure } : {}),
        }),
      )
      // Asked once on its own per request: a dismissed prompt leaves the
      // form, and the window regaining focus from the prompt must not reopen it.
      const asks =
        kind === "unlock" && biometric.saved && standing.retryAfterSeconds === 0
      if (asks && this.prompted !== pending.promise) {
        this.prompted = pending.promise
        void this.useBiometric()
      }
    } catch (cause) {
      if (isOpen(this.view)) return
      if (this.active && this.pending === pending && revision === this.readRevision)
        this.publish({ kind: "unavailable", failure: reason(cause) })
    }
  }
  refreshPending = () => {
    const { view } = this
    if (!this.pending || (isOpen(view) && view.busy)) return
    if (view.kind === "setup" && view.needsCode) return
    if (view.kind === "unlock" && view.way === "code") return
    if (view.kind === "new-password") return
    void this.read()
  }
  retry = () => {
    if (this.pending) void this.read(true)
  }
  cancel = () => {
    if (isOpen(this.view) && this.view.busy) return
    this.finish(this.view.kind === "new-password")
  }
  use = (way: "password" | "code") => {
    const { view } = this
    if (view.kind !== "unlock" || view.busy || view.way === way) return
    this.readRevision += 1
    this.publish({ ...view, way, failure: undefined })
  }
  private finish(accepted: boolean) {
    const pending = this.pending
    this.pending = undefined
    this.publish({ kind: "closed" })
    pending?.resolve(accepted)
  }
  private async biometricStatus(): Promise<BiometricStatus> {
    try {
      return (await this.source.biometrics?.status()) ?? none
    } catch {
      return none
    }
  }
  /** Touch ID instead of typing: the host shows its prompt and unlocks with
   * the passphrase it kept. Any refusal leaves the passphrase form. */
  useBiometric = async () => {
    const { view } = this
    const { biometrics } = this.source
    if (view.kind !== "unlock" || view.busy || !view.biometric?.saved || !biometrics)
      return
    await this.attempt({ ...view, busy: true, fingerprint: true }, async () => {
      if ((await biometrics.unlock()) !== "unlocked")
        throw new VaultRefusal("vault_unavailable")
      return "open"
    })
  }
  submit = async (passphrase: string, remember = false) => {
    const { view } = this
    if ((view.kind !== "setup" && view.kind !== "unlock") || view.busy) return
    const keep = remember && view.biometric?.available === true
    const sent = { ...view, busy: true, needsCode: undefined }
    await this.attempt(sent, async () => {
      if ((await this.source[view.kind](passphrase, keep)) !== "unlocked")
        throw new VaultRefusal("vault_unavailable")
      return "open"
    })
  }
  submitCode = async (code: string) => {
    const { view } = this
    if (view.kind !== "unlock" || view.way !== "code" || view.busy) return
    await this.attempt({ ...view, busy: true }, async () => {
      if ((await this.source.unlockWithRecoveryCode(code)) !== "unlocked")
        throw new VaultRefusal("vault_unavailable")
      return "new-password"
    })
  }
  submitNew = async (passphrase: string) => {
    const { view } = this
    if (view.kind !== "new-password" || view.busy) return
    await this.attempt({ ...view, busy: true }, async (current) => {
      if ((await this.source.changePassphrase(passphrase)) !== "locked")
        throw new VaultRefusal("vault_change_not_confirmed")
      if (!current()) return "new-password"
      if ((await this.source.unlock(passphrase)) !== "unlocked")
        throw new VaultRefusal("vault_unavailable")
      return "open"
    })
  }
  private async attempt(
    trying: OpenDialog,
    send: (current: () => boolean) => Promise<"open" | "new-password">,
  ): Promise<void> {
    const pending = this.pending
    const revision = ++this.readRevision
    const current = () =>
      this.active && this.pending === pending && revision === this.readRevision
    this.publish({ ...trying, failure: undefined })
    let failure: VaultFailure
    try {
      const next = await send(current)
      if (!current()) return
      if (next === "open") return this.finish(true)
      this.publish({
        kind: "new-password",
        busy: false,
        standing: { ...trying.standing, state: "unlocked" },
        ...(trying.biometric ? { biometric: trying.biometric } : {}),
      })
      return
    } catch (cause) {
      if (!current()) return
      failure = reason(cause)
    }
    let standing = trying.standing
    try {
      standing = await this.source.status()
    } catch {
      if (trying.kind === "new-password") {
        if (current()) this.publish({ kind: "unavailable", failure })
        return
      }
    }
    const biometric =
      trying.kind === "unlock" && trying.fingerprint
        ? await this.biometricStatus()
        : trying.biometric
    if (!current()) return
    this.publish(refused(trying, standing, failure, biometric))
  }
  dispose() {
    this.finish(false)
    this.active = false
    this.listeners.clear()
  }
}
function isOpen(view: VaultDialog): view is OpenDialog {
  return view.kind === "setup" || view.kind === "unlock" || view.kind === "new-password"
}
function formFor(
  standing: VaultStatus,
  rest: Pick<Open, "failure" | "biometric">,
): OpenDialog {
  return standing.state === "unconfigured"
    ? { kind: "setup", busy: false, standing, ...rest }
    : { kind: "unlock", busy: false, standing, way: "password", ...rest }
}
function refused(
  tried: OpenDialog,
  standing: VaultStatus,
  failure: VaultFailure,
  biometric: BiometricStatus | undefined,
): OpenDialog {
  const kept = biometric ? { biometric } : {}
  if (tried.kind === "new-password" && standing.state === "unlocked")
    return { kind: "new-password", busy: false, standing, failure, ...kept }
  if (standing.state === "unconfigured" && failure === "vault_recovery_code_needed")
    return { kind: "setup", busy: false, standing, needsCode: true, ...kept }
  const form = formFor(standing, {
    ...(failure === "biometric_cancelled" ? {} : { failure }),
    ...kept,
  })
  if (form.kind !== "unlock") return form
  const byCode =
    failure === "vault_device_key_missing" ||
    (tried.kind === "unlock" && tried.way === "code")
  return byCode ? { ...form, way: "code" } : form
}
const passing: ReadonlySet<VaultFailure> = new Set([
  "vault_unavailable",
  "vault_busy",
  "vault_session_closed",
  "vault_session_owned",
])
function lasting(failure: VaultFailure | undefined): VaultFailure | undefined {
  return failure && !passing.has(failure) ? failure : undefined
}
function reason(cause: unknown): VaultFailure {
  return cause instanceof VaultRefusal ? cause.code : "vault_unavailable"
}
