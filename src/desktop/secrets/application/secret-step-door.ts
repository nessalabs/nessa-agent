import type { SecretStep, StepEvent } from "../model/secret-step"
import { saysVault } from "../model/vault-word"
import type { SecretStepRun, StepPorts } from "./secret-step-run"

interface StepParts {
  readonly SecretStepRun: new (ports: StepPorts) => SecretStepRun
}

export interface DoorPorts extends StepPorts {
  readonly hold: () => () => boolean
}

export interface StepCode {
  readonly request: () => Promise<StepParts>
  readonly loaded: () => StepParts | undefined
}

export type DoorView =
  | { readonly kind: "shut" }
  | { readonly kind: "open"; readonly step: SecretStep }
  | { readonly kind: "failed"; readonly cause: unknown }

const shut: DoorView = { kind: "shut" }

export class SecretStepDoor {
  private view: DoorView = shut
  private run: SecretStepRun | undefined
  private heard: readonly string[] = []
  private unchanged: (() => boolean) | undefined
  private left = false
  private readonly listeners = new Set<() => void>()

  constructor(
    private readonly code: StepCode,
    private readonly ports: DoorPorts,
  ) {
    this.ready()
  }

  readonly snapshot = () => this.view
  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => void this.listeners.delete(listener)
  }

  readonly press = () => {
    const run = this.ready()
    if (run) return run.press()
    this.unchanged = this.ports.hold()
    this.load()
  }

  readonly typed = (text: string) => {
    this.left = false
    const run = this.ready()
    if (run) return run.typed(text)
    const [before, asked = text] = this.heard
    this.heard = before !== undefined && saysVault(text) ? [before, asked, text] : [text]
    if (this.view.kind === "failed") this.show(shut)
    else if (text !== "") this.load()
  }

  readonly leave = () => {
    this.left = true
    this.run?.leave()
  }

  readonly tell = (event: StepEvent) => this.run?.tell(event)

  private load() {
    this.code.request().then(
      () => void this.ready(),
      (cause: unknown) => {
        if (!this.unchanged?.()) return
        this.unchanged = undefined
        this.show({ kind: "failed", cause })
      },
    )
  }

  private ready(): SecretStepRun | undefined {
    const parts = this.run ? undefined : this.code.loaded()
    if (!parts) return this.run
    const run = new parts.SecretStepRun(this.ports)
    this.run = run
    const show = () => this.show({ kind: "open", step: run.snapshot() })
    run.subscribe(show)
    show()
    for (const text of this.heard) run.typed(text)
    if (this.unchanged?.()) run.press()
    this.unchanged = undefined
    if (this.left) run.leave()
    return run
  }

  private show(view: DoorView) {
    this.view = view
    for (const listener of this.listeners) listener()
  }
}
