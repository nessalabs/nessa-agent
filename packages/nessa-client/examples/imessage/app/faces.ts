import type { NessaPage } from "@nessa/client"

const AT_ONCE = 3

export type Faces = ReturnType<typeof openFaces>

export function openFaces(
  getPerson: NessaPage["client"]["messages"]["getPerson"],
  arrived: (address: string, picture: string) => void,
) {
  const known = new Map<string, string | undefined>()
  const failed = new Set<string>()
  const waiting: string[] = []
  let busy = 0
  let round = 0

  const next = () => {
    while (busy < AT_ONCE && waiting.length > 0) void look(waiting.shift() as string)
  }

  async function look(address: string) {
    const mine = round
    busy += 1
    try {
      const { picture } = await getPerson({ address })
      if (mine !== round || !picture) return
      const drawn = `data:image/${picture.kind};base64,${picture.data}`
      known.set(address, drawn)
      arrived(address, drawn)
    } catch {
      if (mine === round) failed.add(address)
    } finally {
      busy -= 1
      next()
    }
  }

  return {
    of: (address: string) => known.get(address),
    ask: (address: string) => {
      if (known.has(address)) return
      known.set(address, undefined)
      waiting.push(address)
      next()
    },
    again: () => {
      for (const address of failed) known.delete(address)
      failed.clear()
    },
    forget: () => {
      round += 1
      waiting.length = 0
      known.clear()
      failed.clear()
    },
  }
}
