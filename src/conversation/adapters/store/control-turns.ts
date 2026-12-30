export interface ControlTurn {
  readonly stopped: () => boolean
  readonly end: () => boolean
}

export interface ControlTurns {
  readonly take: (id: string) => ControlTurn | undefined
  readonly stop: (id: string) => void
  readonly sending: (id: string) => boolean
  readonly takeNext: (id: string) => Promise<ControlTurn>
}

interface Held {
  readonly sends: boolean
  stopped: boolean
  start: () => void
}

export function createControlTurns(): ControlTurns {
  const lines = new Map<string, Held[]>()
  const join = (id: string, held: Held): ControlTurn => {
    const line = lines.get(id) ?? []
    lines.set(id, line)
    line.push(held)
    return {
      stopped: () => held.stopped,
      end: () => {
        const place = line.indexOf(held)
        if (place >= 0) line.splice(place, 1)
        if (line.length === 0) lines.delete(id)
        else if (place === 0) line[0]?.start()
        return line.length === 0
      },
    }
  }
  return {
    take: (id) =>
      lines.has(id)
        ? undefined
        : join(id, { sends: false, stopped: false, start: () => {} }),
    stop: (id) => {
      for (const held of lines.get(id) ?? []) if (!held.sends) held.stopped = true
    },
    sending: (id) => lines.get(id)?.some((held) => held.sends) === true,
    takeNext: (id) =>
      new Promise((resolve) => {
        const held: Held = { sends: true, stopped: false, start: () => {} }
        const turn = join(id, held)
        held.start = () => resolve(turn)
        if (lines.get(id)?.[0] === held) resolve(turn)
      }),
  }
}
