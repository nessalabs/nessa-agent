import { atWordTyped } from "../../model/at-word"
import type { SavedSecrets, SecretsGateway } from "../model/named-secrets"
import { findSecrets } from "../model/find-secrets"
import { namesWrittenIn, withKeysNamed } from "../model/named-text"
import {
  closedStep,
  stepOn,
  type SecretStep,
  type StepEffect,
  type StepEvent,
} from "../model/secret-step"

type Send = Extract<StepEffect, { type: "send" }>
type Keep = Extract<StepEffect, { type: "keep" }>

export interface StepPorts {
  readonly gateway: Pick<SecretsGateway, "list" | "keep" | "lend">
  readonly sessionId: string
  readonly unlock: () => Promise<boolean>
  readonly draftText: () => string
  readonly replaceDraft: (text: string) => void
  readonly send: () => void
}

export class SecretStepRun {
  private step: SecretStep = closedStep
  private seen: string | undefined
  private known: SavedSecrets | undefined
  private readonly listeners = new Set<() => void>()

  constructor(private readonly ports: StepPorts) {}

  readonly snapshot = () => this.step
  readonly subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => void this.listeners.delete(listener)
  }

  readonly press = () => {
    const text = this.ports.draftText()
    this.tell({ type: "send", text, found: findSecrets(text) })
  }

  readonly typed = (text: string) => {
    if (text === this.seen) return
    const word = this.seen === undefined ? undefined : atWordTyped(this.seen, text)
    this.seen = text
    this.tell({ type: "draft", text, word })
  }

  readonly leave = () => this.tell({ type: "draft", text: "" })

  readonly tell = (event: StepEvent) => {
    const { step, effect } = stepOn(this.step, event)
    if (step !== this.step) {
      this.step = step
      for (const listener of this.listeners) listener()
    }
    if (effect) this.run(effect)
  }

  private run(effect: StepEffect) {
    switch (effect.type) {
      case "unlock":
        void this.ports.unlock().then(
          (open) => this.tell({ type: "unlocked", attempt: effect.attempt, open }),
          () => this.tell({ type: "unlocked", attempt: effect.attempt, open: false }),
        )
        return
      case "list":
        this.list(effect.attempt)
        return
      case "insert":
        if (this.ports.draftText() === effect.was) this.ports.replaceDraft(effect.text)
        return
      case "keep":
        void this.keep(effect).then(this.tell)
        return
      case "send": {
        const wanted = namesWrittenIn(effect.text).filter(
          (name) => !effect.names.includes(name),
        )
        if (wanted.length === 0) this.sendAs(effect, effect.text)
        else void this.lend(effect.text, wanted).then((text) => this.sendAs(effect, text))
      }
    }
  }

  private list(attempt: number) {
    if (this.known)
      this.tell({ type: "listed", attempt, told: { ok: true, value: this.known } })
    void this.ports.gateway.list().then((told) => {
      if (told.ok) this.known = told.value
      this.tell({ type: "listed", attempt, told })
    })
  }

  private sendAs({ was }: Send, text: string) {
    if (this.ports.draftText() !== was) return
    if (text !== was) this.ports.replaceDraft(text)
    this.ports.send()
  }

  private async keep({ attempt, keepIn, rows }: Keep): Promise<StepEvent> {
    const { gateway, sessionId } = this.ports
    for (const [row, secret] of rows.entries()) {
      const told = await gateway.keep(secret, keepIn, sessionId)
      if (!told.ok) return { type: "refused", attempt, row, why: told.why }
    }
    return { type: "kept", attempt }
  }

  private async lend(text: string, wanted: readonly string[]): Promise<string> {
    const { gateway, sessionId } = this.ports
    const saved = await gateway.list()
    if (!saved.ok) return text
    const known = wanted.filter((name) =>
      saved.value.items.some((secret) => secret.name === name),
    )
    const lent = await Promise.all(
      known.map(async (name) => ((await gateway.lend(name, sessionId)).ok ? [name] : [])),
    )
    return withKeysNamed(text, [], lent.flat())
  }
}
