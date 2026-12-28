export type WireEvents = {
  text(raw: string): void
  closed(code: number, reason: string): void
}

export interface Wire {
  readonly isOpen: boolean
  listen(events: WireEvents): void
  opened(signal?: AbortSignal): Promise<void>
  send(text: string): void
  close(): void
}
