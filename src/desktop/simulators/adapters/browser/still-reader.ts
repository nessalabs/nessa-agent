export interface AskedStill {
  readonly number: number
  readonly bytes: Uint8Array<ArrayBuffer>
}

export interface ReadStill {
  readonly number: number
  readonly picture?: ImageBitmap
}

export interface StillReader {
  readonly read: (bytes: Uint8Array<ArrayBuffer>) => Promise<ImageBitmap | undefined>
  readonly close: () => void
}

export const readStill = (bytes: Uint8Array<ArrayBuffer>) =>
  createImageBitmap(new Blob([bytes], { type: "image/jpeg" }))

const aside = () =>
  new Worker(new URL("./still-worker.ts", import.meta.url), { type: "module" })

export function stillReader(open: () => Worker = aside): StillReader {
  const asked = new Map<number, (picture: ImageBitmap | undefined) => void>()
  let worker: Worker | undefined
  let isHere = false
  let isClosed = false
  let number = 0
  const leave = () => {
    worker?.terminate()
    worker = undefined
    for (const tell of asked.values()) tell(undefined)
    asked.clear()
  }
  const begin = () => {
    const begun = open()
    begun.onmessage = ({ data }: MessageEvent<ReadStill>) => {
      const tell = asked.get(data.number)
      asked.delete(data.number)
      if (tell) tell(data.picture)
      else data.picture?.close()
    }
    begun.onerror = () => {
      isHere = true
      leave()
    }
    return begun
  }
  const readAside = (bytes: Uint8Array<ArrayBuffer>) =>
    new Promise<ImageBitmap | undefined>((resolve) => {
      number += 1
      asked.set(number, resolve)
      try {
        worker ??= begin()
        worker.postMessage({ number, bytes } satisfies AskedStill)
      } catch {
        isHere = true
        leave()
      }
    })
  return {
    read: async (bytes) => {
      const picture = isHere ? undefined : await readAside(bytes)
      if (isClosed) {
        picture?.close()
        return undefined
      }
      return picture ?? readStill(bytes)
    },
    close: () => {
      isClosed = true
      leave()
    },
  }
}
