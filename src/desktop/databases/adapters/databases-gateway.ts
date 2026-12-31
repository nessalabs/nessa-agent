import {
  DatabaseErrorCode,
  refusalAmong,
  refusalCode,
  refusalDetails,
  type ClientGroups,
} from "@nessa/client/internal"
import type { ChatIds } from "../../workspace/model/chat-place"
import type { DatabasesSource } from "../application/ports"
import type { DatabaseRefusal, Query } from "../model/database"
import type { Question, Told } from "../model/page"

export type DatabasesClient = Pick<ClientGroups, "databases">

const databaseRefusal = refusalAmong(DatabaseErrorCode)

const words: Readonly<Record<DatabaseErrorCode, DatabaseRefusal>> = {
  session_not_found: "unavailable",
  session_works_elsewhere: "unavailable",
  database_gone: "gone",
  database_is_another: "another_now",
  database_elsewhere: "elsewhere",
  database_table_not_found: "no_table",
  database_query_refused: "query",
  database_too_slow: "too_slow",
  database_unreachable: "unreachable",
  database_sign_in_refused: "sign_in",
  database_not_answered: "unanswered",
  database_question_replaced: "unanswered",
  databases_busy: "busy",
  session_is_working: "chat_works",
  database_copy_not_found: "no_copy",
  database_there_now: "there_now",
  database_not_ignored: "not_ignored",
  database_in_use: "in_use",
  database_too_large: "too_large",
  database_no_room: "no_room",
}

const sharedWords = new Map<string | undefined, DatabaseRefusal>([
  ["not_allowed", "not_allowed"],
  ["invalid_request", "too_much"],
])

function refused(cause: unknown): Told {
  const code = databaseRefusal(cause)
  if (code === undefined)
    return { told: "refused", why: sharedWords.get(refusalCode(cause)) ?? "unanswered" }
  const message = messageOf(refusalDetails(cause))
  return { told: "refused", why: words[code], ...(message ? { message } : {}) }
}

const messageOf = (details: unknown): string | undefined =>
  typeof details === "object" &&
  details !== null &&
  "message" in details &&
  typeof details.message === "string"
    ? details.message
    : undefined

const read = (query: Query) =>
  query.by === "sql"
    ? { sql: query.sql }
    : {
        table: query.table,
        filters: query.filters.map((filter) => ({ ...filter })),
        ...(query.order ? { order: query.order } : {}),
      }

async function answer(
  { databases }: DatabasesClient,
  sessionId: string,
  viewId: string,
  question: Question,
): Promise<Told> {
  if (question.about === "find")
    return { told: "found", databases: await databases.list({ sessionId }) }
  if (question.about === "set_back") {
    await databases.setBack({
      sessionId,
      path: question.copy.path,
      replaces: question.replaces,
    })
    return { told: "set_back" }
  }
  const about = { sessionId, viewId, number: question.ask, database: question.database }
  if (question.about === "tables")
    return { told: "tables", tables: await databases.listTables(about) }
  const rows = await databases.listRows({
    ...about,
    ...read(question.query),
    from: question.from,
  })
  return { told: "rows", rows }
}

export function gatewayDatabases(
  connected: (gatewayId: string) => Promise<DatabasesClient>,
  { runsOn }: Pick<ChatIds, "runsOn">,
): DatabasesSource {
  return {
    ask: async (chat, view, question) => {
      try {
        const { gatewayId, rawId } = runsOn(chat)
        return await answer(await connected(gatewayId), rawId, view, question)
      } catch (cause) {
        return refused(cause)
      }
    },
  }
}
