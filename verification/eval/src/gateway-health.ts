import type { RecordSource } from "./api.ts"
import { realTimer, type Timer } from "./time.ts"

export async function waitHealthy(
  url: string,
  abort: AbortSignal,
  timer: Timer = realTimer(),
): Promise<void> {
  while (!abort.aborted) {
    try {
      const response = await fetch(`${url}/health`, { signal: abort })
      if (response.ok) return
    } catch {
      if (abort.aborted) return
    }
    await timer.sleep(100, abort)
  }
}

export function healthRecords(url: string): RecordSource {
  return {
    records: ["gateway.health"],
    async rows(record) {
      if (record !== "gateway.health") return []
      const response = await fetch(`${url}/health`)
      const text = await response.text()
      let value: unknown
      try {
        value = JSON.parse(text)
      } catch {
        value = text
      }
      return [{ record, key: [1], value: { status: response.status, body: value } }]
    },
  }
}
