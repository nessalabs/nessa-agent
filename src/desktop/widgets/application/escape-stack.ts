export interface EscapeStack {
  push(stepBack: () => void): () => void
  escape(): boolean
}

export function escapeStack(): EscapeStack {
  const steps: { readonly run: () => void }[] = []
  return {
    push: (run) => {
      const entry = { run }
      steps.push(entry)
      return () => {
        const at = steps.indexOf(entry)
        if (at >= 0) steps.splice(at, 1)
      }
    },
    escape: () => {
      const top = steps.at(-1)
      if (!top) return false
      top.run()
      return true
    },
  }
}
