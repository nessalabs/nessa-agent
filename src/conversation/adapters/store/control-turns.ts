export interface ControlTurn {
  readonly stopped: () => boolean
  readonly end: () => void
}

export interface ControlTurns {
  readonly take: (id: string) => ControlTurn
  readonly stopAndWait: (id: string) => Promise<void>
}

export function createControlTurns(): ControlTurns {
  const held = new Map<string, { stopped: boolean; readonly ended: Promise<void> }>()
  return {
    take(id) {
      let resolve = () => {}
      const ended = new Promise<void>((done) => {
        resolve = done
      })
      const turn = { stopped: false, ended }
      held.set(id, turn)
      return {
        stopped: () => turn.stopped,
        end: () => {
          if (held.get(id) === turn) held.delete(id)
          resolve()
        },
      }
    },
    async stopAndWait(id) {
      for (let turn = held.get(id); turn; turn = held.get(id)) {
        turn.stopped = true
        await turn.ended
      }
    },
  }
}
