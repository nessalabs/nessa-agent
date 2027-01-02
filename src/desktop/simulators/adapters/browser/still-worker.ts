import { readStill, type AskedStill, type ReadStill } from "./still-reader"

const here = self as unknown as {
  onmessage: ((event: MessageEvent<AskedStill>) => void) | null
  postMessage: (told: ReadStill, moved: Transferable[]) => void
}

here.onmessage = async ({ data: { number, bytes } }) => {
  try {
    const picture = await readStill(bytes)
    here.postMessage({ number, picture }, [picture])
  } catch {
    here.postMessage({ number }, [])
  }
}
