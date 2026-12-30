export class SpokenKeys {
  private readonly fields = new Set<(event: KeyboardEvent) => void>()
  private held: string | null = null

  hear(field: (event: KeyboardEvent) => void): () => void {
    this.fields.add(field)
    return () => void this.fields.delete(field)
  }

  ignoreUntilReleased(key: string): void {
    this.held = key
  }

  listen(view: Window): () => void {
    const pressed = (event: KeyboardEvent) => {
      if (event.key === this.held && event.repeat) {
        event.preventDefault()
        event.stopImmediatePropagation()
        return
      }
      this.held = null
      for (const field of this.fields) if (!event.defaultPrevented) field(event)
    }
    view.addEventListener("keydown", pressed, true)
    return () => view.removeEventListener("keydown", pressed, true)
  }
}
