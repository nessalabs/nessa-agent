import {
  CallFailed,
  DefinitionErrorCode,
  NessaRequestTooLargeError,
  refusalAmong,
  refusalCode,
  refusalDetails,
  type ClientGroups,
  type DefinitionChanged,
  type DefinitionInvalidDetails,
  type DefinitionSource,
} from "@nessa/client/internal"
import type { Changed, DefinitionsGateway, Page, SavedBy } from "../application/ports"
import { refKey, type Ref } from "../model/definition"
import { onComputer } from "../model/found"
import type { Refusal } from "../model/refusal-words"

export type DefinitionsClient = Pick<ClientGroups, "definitions">

const only = ({ kind, name }: Ref) => ({ kind, name })

const definitionRefusal = refusalAmong(DefinitionErrorCode)

const comesLater = ["busy", "rate_limited", "unavailable"]

function whyOf(cause: unknown, isText: boolean): Refusal {
  const own = definitionRefusal(cause)
  if (own !== undefined) return own
  const isTooLarge =
    cause instanceof NessaRequestTooLargeError ||
    (cause instanceof CallFailed && cause.reason === "too_large")
  if (isTooLarge) return "too_long"
  const shared = refusalCode(cause)
  if (shared === "not_allowed") return "not_allowed"
  if (shared === "invalid_request" && isText) return "too_long"
  return shared === undefined || comesLater.includes(shared) ? "unanswered" : "refused"
}

async function everyPage<T, K>(
  read: (from: K | undefined) => Promise<Page<T>>,
  last: (item: T) => K,
): Promise<readonly T[]> {
  const all: T[] = []
  let page = await read(undefined)
  all.push(...page.items)
  while (page.more && page.items.length > 0) {
    page = await read(last(page.items[page.items.length - 1]))
    all.push(...page.items)
  }
  return all
}

export function definitionsGateway(options: {
  readonly connected: () => Promise<DefinitionsClient>
  readonly newId: () => string
}): DefinitionsGateway {
  const unanswered = new Map<string, { asked: string; requestId: string }>()

  const change = async (
    slot: SavedBy | "use" | "away" | "look" | "add",
    ref: Ref,
    ask: readonly unknown[],
    send: (client: DefinitionsClient, requestId: string) => Promise<DefinitionChanged>,
  ): Promise<Changed> => {
    const key = `${slot}:${refKey(ref)}`
    const asked = JSON.stringify(ask)
    const last = unanswered.get(key)
    const requestId = last?.asked === asked ? last.requestId : options.newId()
    unanswered.set(key, { asked, requestId })
    try {
      const now = await send(await options.connected(), requestId)
      unanswered.delete(key)
      return { ok: true, now }
    } catch (cause) {
      const why = whyOf(cause, slot === "draft" || slot === "runs")
      if (why !== "unanswered") unanswered.delete(key)
      return why === "definition_invalid"
        ? { ok: false, why, problem: refusalDetails(cause) as DefinitionInvalidDetails }
        : { ok: false, why }
    }
  }

  return {
    async list(kind) {
      const { definitions } = await options.connected()
      const items = await everyPage(
        (after: string | undefined) =>
          definitions.list({ kind, ...(after === undefined ? {} : { after }) }),
        ({ name }) => name,
      )
      return items.map((item) => ({ ...item, kind }))
    },
    get: async (ref, version) =>
      (await options.connected()).definitions.get({ ...only(ref), version }),
    async text(ref, version, path) {
      const { definitions } = await options.connected()
      let text = ""
      let from: number | undefined
      do {
        const part = await definitions.readFile({
          ...only(ref),
          version,
          path,
          ...(from === undefined ? {} : { from }),
        })
        text += part.text
        from = part.next
      } while (from !== undefined)
      return text
    },
    versions: async (ref, before) =>
      (await options.connected()).definitions.listVersions({
        ...only(ref),
        ...(before === undefined ? {} : { before }),
      }),
    async numbers(ref) {
      const { definitions } = await options.connected()
      return everyPage(
        (before: number | undefined) =>
          definitions.listNumbers({
            ...only(ref),
            ...(before === undefined ? {} : { before }),
          }),
        ({ version }) => version,
      )
    },
    turns: async (ref, before) =>
      (await options.connected()).definitions.listTurns({
        ...only(ref),
        ...(before === undefined ? {} : { before }),
      }),
    async found() {
      const { definitions } = await options.connected()
      const unread = new Set<DefinitionSource>()
      const items = await everyPage(
        async (after: string | undefined) => {
          const page = await definitions.listFound(after === undefined ? {} : { after })
          for (const source of page.unread) unread.add(source)
          return page
        },
        ({ id }) => id,
      ).catch((cause: unknown) => {
        if (refusalCode(cause) === "not_allowed") return []
        throw cause
      })
      return onComputer(items, [...unread])
    },
    save: (ref, { files, ...what }, by) =>
      change(by, ref, [files, what], ({ definitions }, requestId) =>
        definitions.save({ ...only(ref), files: [...files], ...what }, { requestId }),
      ),
    use: (ref, version, ifInUse) =>
      change("use", ref, [version, ifInUse], ({ definitions }, requestId) =>
        definitions.setInUse({ ...only(ref), version, ifInUse }, { requestId }),
      ),
    putAway: (ref, archived) =>
      change("away", ref, [archived], ({ definitions }, requestId) =>
        definitions.setArchived({ ...only(ref), archived }, { requestId }),
      ),
    draw: (ref, look) =>
      change("look", ref, [look], ({ definitions }, requestId) =>
        definitions.setLook({ ...only(ref), look }, { requestId }),
      ),
    add: (item, note) => {
      const { id, name, ready } = item
      return change("add", item, [id, ready.latest], ({ definitions }, requestId) =>
        definitions.addFound({ id, name, note, ifLatest: ready.latest }, { requestId }),
      )
    },
  }
}
