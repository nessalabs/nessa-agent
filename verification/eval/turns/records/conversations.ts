import type { ConversationView } from "@nessa/client/internal"
import { readFileSync } from "node:fs"
import type { RecordSourceFactory } from "../../src/api.ts"
import { nessaClient } from "../../src/index.ts"

export const CONVERSATION_VIEWS = "turns.conversations"

export const conversationRecords: RecordSourceFactory = (gateway) => ({
  records: [CONVERSATION_VIEWS],
  async rows(record) {
    if (record !== CONVERSATION_VIEWS) return []
    const { connectWindow } = await nessaClient()
    const client = await connectWindow({
      stage: "ci",
      url: gateway.url.replace(/^http/, "ws"),
      role: "surface",
      surface: { kind: "desktop", instance: "eval-records" },
      client: { id: "eval-records", version: "0.1.0", platform: "node" },
      profile: "product",
      auth: { credential: readFileSync(gateway.appTokenFile, "utf8").trim() },
    })
    try {
      const listed = await client.sessions.list()
      const views: ConversationView[] = []
      for (const item of listed.conversations) {
        views.push(await client.sessions.get({ conversationId: item.conversationId }))
      }
      return views.map((view) => ({
        record,
        key: [view.conversationId],
        value: view,
      }))
    } finally {
      client.close()
    }
  },
})
