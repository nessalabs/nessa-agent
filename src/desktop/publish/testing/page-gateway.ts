import { clashIn } from "./clash-in"
import {
  NessaRpcError,
  type ArtifactPlace,
  type NessaCloudStatus,
  type NessaCloudUsage,
  type Page,
  type PagePerson,
  type PageSummary as WireSummary,
} from "@nessa/client/internal"
import { answeringClient, losing, offline } from "@nessa/client/testing"
import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import { refusalOf, type CloudRefusalKind } from "../../cloud/model/refusal"
import { LOCAL_GATEWAY_ID } from "../../workspace/model/gateway-id"
import type { PublishClient } from "../adapters/gateway/page-calls"
import type { AppChats } from "../adapters/gateway/merge-chat"
import type { ArtifactSource, OutgoingMessage } from "../../workspace/application/ports"
import type { SessionStatus, SessionSummary } from "../../workspace/model/workspace-index"
import type { ArtifactHere } from "../adapters/gateway/artifact-here"
import type { PublishSource } from "../application/ports"
import type { CopyPlace } from "../model/bring"
import type { PageAccess, PageSummary, PersonRole, PublishedPage } from "../model/page"
import type { PageChange } from "../model/page-change"

type Asked = Record<string, unknown>

export interface PageGateway {
  readonly client: Pick<PublishClient, "cloud">
  readonly library: ArtifactSource["library"]
  readonly chats: AppChats
  readonly said: readonly OutgoingMessage[]
  readonly sent: { readonly method: string; readonly params: Asked }[]
  readonly wirePage: (pageId: string) => string
  readonly wireArtifact: (artifactId: string) => string
  readonly set: (over: Partial<PageGatewayAnswers>) => void
}

export interface PageGatewayAnswers {
  readonly status: NessaCloudStatus
  readonly usage: NessaCloudUsage
  readonly standing: Asked
  readonly refuse: Readonly<Record<string, string | NessaRpcError>>
  readonly chat: SessionStatus | "put away" | "deleted"
}

const codes: Partial<Record<CloudRefusalKind, string>> = {
  not_available: "not_supported",
  unavailable: "cloud_unreachable",
  signed_out: "cloud_not_connected",
  username_needed: "username_needed",
  paused: "publishing_paused",
  page_stopped: "page_stopped",
  locked: "vault_locked",
  not_allowed: "not_allowed",
  gone: "page_not_found",
  already_invited: "already_invited",
  limit_reached: "page_limit_reached",
  address_taken: "address_taken",
  address_not_allowed: "invalid_request",
  changed_since: "page_changed",
  not_publishable: "not_publishable",
  unpublished_versions: "unpublished_versions",
  copies_off: "copies_off",
  shared_content_stays: "shared_content_stays",
}

export const usedLittle: NessaCloudUsage = {
  account: "user_sam",
  username: "sam",
  needsUsername: false,
  tier: "free",
  publishing: "allowed",
  pages: { used: 1, limit: 10 },
  liveSeconds: { used: 0 },
  storedBytes: { used: 0 },
  publishesToday: { used: 1, limit: 50 },
  liveBytes: 10,
  pageBytes: 20,
  readAtMs: 30,
}

export const signedIn: NessaCloudStatus = {
  state: "connected",
  account: { account: "user_sam", name: "Sam" },
}

const chatId = "00000000-0000-4000-8000-000000000001"

const chatNow = (status: SessionStatus, now: number): SessionSummary => ({
  id: chatId,
  channelId: "default",
  title: "Trip planner",
  model: { provider: "anthropic", modelId: "opus" },
  status,
  startedAt: now,
  updatedAt: now,
  preview: "",
  pinned: false,
  unread: false,
  revision: 1,
})

function hex(text: string): string {
  if (/^[0-9a-f]{32}$/.test(text)) return text
  const bytes = [...text].map((each) => (each.codePointAt(0) ?? 0).toString(16))
  return bytes.join("").slice(-32).padStart(32, "0")
}

function causeOf(error: unknown): unknown {
  const { kind } = refusalOf(error)
  if (kind === "offline") return offline()
  if (kind === "unanswered") return losing()
  return new NessaRpcError(codes[kind] ?? "a_code_from_later", "No.")
}

export function pageGateway(
  source: PublishSource,
  artifacts: readonly ArtifactRef[],
  now: number,
): PageGateway {
  const known = new Map<string, string>()
  const said: OutgoingMessage[] = []
  const sent: { method: string; params: Asked }[] = []
  let answers: PageGatewayAnswers = {
    status: signedIn,
    usage: usedLittle,
    standing: {},
    refuse: {},
    chat: "running",
  }
  const coded = (prefix: string, id: string) => {
    const wire = `${prefix}${hex(id)}`
    known.set(wire, id)
    return wire
  }
  const own = (wire: unknown) => known.get(String(wire)) ?? String(wire)
  const refOf = (artifactId: unknown): ArtifactRef => ({
    gatewayId: "local",
    artifactId: own(artifactId),
  })
  const summary = (page: PageSummary): WireSummary => ({
    pageId: coded("page_", page.pageId),
    ...(page.artifact ? { artifactId: coded("", page.artifact.artifactId) } : {}),
    kind: page.kind,
    title: page.name,
    url: page.url,
    ...(page.link === undefined ? {} : { link: page.link }),
    state: page.state,
    access: page.access,
    role: page.yourRole,
    ...(page.state === "live" && page.releaseId !== undefined
      ? { release: coded("release_", page.releaseId) }
      : {}),
    ...(page.state === "live" && page.liveVersion !== undefined
      ? { artifactVersion: page.liveVersion }
      : {}),
    ...(page.state === "live" && page.publishedAt !== undefined
      ? { publishedAtMs: page.publishedAt }
      : {}),
    revision: page.change,
    seen: 1,
  })
  const whole = (page: PublishedPage): Page => ({
    summary: summary(page),
    options: page.options,
    live: {
      together: page.together.on,
      revision: page.together.change,
      ...(page.together.anyone ? { anyone: page.together.anyone } : {}),
    },
    badge: page.badge,
    ...(page.access === "private" ? { serverUnlock: page.serversCanRead } : {}),
    ...(page.accessFixed ? { accessFixed: page.accessFixed } : {}),
    ...(page.draft
      ? {
          draft: {
            release: coded("release_", page.draft.releaseId),
            url: page.draft.url,
            by: page.draft.by,
            atMs: page.draft.atMs,
            hasLive: page.draft.hasLive,
            ...(page.draft.artifact && page.draft.version !== undefined
              ? {
                  artifactId: coded("", page.draft.artifact.artifactId),
                  artifactVersion: page.draft.version,
                }
              : {}),
          },
        }
      : {}),
  })
  const personOf = (person: {
    readonly personId: string
    readonly role: PersonRole | "owner"
  }) => ({ ...person, personId: coded("member_", person.personId) }) as PagePerson
  const cursor = ({ after: at }: Asked) => (at === undefined ? undefined : String(at))
  const newest = (page: PublishedPage) => page.ready?.version ?? page.liveVersion ?? 1
  const change = async (params: Asked, made: PageChange) => {
    await source.change(String(params.requestId), made)
    return {
      requestId: params.requestId,
      page: whole(await source.page(own(params.pageId))),
    }
  }
  const onPage = (params: Asked) => ({
    pageId: own(params.pageId),
    over: Number(params.ifRevision),
  })
  const onTogether = (params: Asked) => ({
    pageId: own(params.pageId),
    overTogether: Number(params.ifLiveRevision),
  })
  const onPerson = (params: Asked) => ({
    pageId: own(params.pageId),
    personId: own(params.personId),
    overPerson: Number(params.ifPersonRevision),
  })
  const publish = async (params: Asked) => {
    const { version, first } = params as {
      version: number
      first?: { access: string; name?: string; options: never; together: boolean }
    }
    if (!first) return change(params, { kind: "update", version, ...onPage(params) })
    const artifact = refOf(params.artifactId)
    const { options, together } = first
    const { anyone = "view" } = first as { anyone?: "view" }
    await source.change(String(params.requestId), {
      kind: "publish",
      artifact,
      version,
      to:
        first.access === "public"
          ? { access: "public", name: String(first.name) }
          : { access: first.access === "link" ? "link" : "private" },
      rules: { options, together, anyone },
    })
    const standing = await source.standing(artifact)
    if (standing.kind !== "page") throw new Error("Not published")
    return { requestId: params.requestId, page: whole(standing.page) }
  }
  const invited = async (params: Asked, isTheirs: (person: PagePerson) => boolean) => {
    const { items: people } = await source.people(own(params.pageId))
    const person = people.map(personOf).find(isTheirs)
    return { requestId: params.requestId, person }
  }
  const standing = async (params: Asked) => {
    const page = await source.page(own(params.pageId))
    const clash = await clashIn(source, page.pageId)
    const { artifact, releaseId, publishedAt } = page
    const apart = clash?.merge.kind === "not_started" || clash?.merge.kind === "failed"
    return {
      pageId: params.pageId,
      seen: 1,
      ...(artifact
        ? { artifactId: coded("", artifact.artifactId), newest: newest(page) }
        : {}),
      hasLive: !apart,
      published: !page.ready,
      ...(clash?.merge.kind === "merging" ? { merging: newest(page) } : {}),
      ...(releaseId === undefined
        ? {}
        : {
            live: {
              release: coded("release_", releaseId),
              ...(clash
                ? {
                    personId: coded("member_", clash.theirs.personId),
                    by: clash.theirs.by,
                  }
                : {}),
              ...(page.state === "live" && publishedAt !== undefined
                ? { atMs: publishedAt }
                : {}),
            },
          }),
      ...(clash ? { you: coded("member_", clash.yours.personId) } : {}),
      ...answers.standing,
    }
  }
  const checkOut = async (params: Asked) => {
    const pageId = own(params.pageId)
    const requestId = String(params.requestId)
    const { artifact, version } =
      params.over === undefined
        ? await source.bring(requestId, {
            kind: "live",
            pageId,
            access: params.access as PageAccess,
          })
        : await merged(requestId, pageId, params.access as PageAccess)
    return broughtAnswer(params, artifact, version)
  }
  const merged = async (requestId: string, pageId: string, access: PageAccess) => {
    const clash = await clashIn(source, pageId)
    if (!clash) throw new Error("Nothing to merge")
    await source.change(requestId, {
      kind: "merge",
      pageId,
      overClash: clash.change,
      access,
    })
    const page = await source.page(pageId)
    if (!page.artifact) throw new Error("No artifact")
    return { artifact: page.artifact, version: newest(page) }
  }
  const broughtAnswer = (params: Asked, artifact: ArtifactRef, version: number) => ({
    requestId: params.requestId,
    artifactId: coded("", artifact.artifactId),
    version,
    release: coded("release_", "brought"),
  })
  const methods: Readonly<Record<string, (params: Asked) => Promise<unknown>>> = {
    "cloud.getUsage": async () => answers.usage,
    "pages.list": async (params) => {
      const { pages, next } = await source.pages(LOCAL_GATEWAY_ID, cursor(params))
      return { items: pages.map(summary), ...(next ? { next } : {}) }
    },
    "pages.findByArtifact": async ({ artifactId }) => {
      const found = await source.standing(refOf(artifactId))
      return { artifactId, ...(found.kind === "page" ? { page: whole(found.page) } : {}) }
    },
    "pages.get": async (params) => ({
      page: whole(await source.page(own(params.pageId))),
    }),
    "pages.getStanding": standing,
    "pages.listReleases": async (params) => {
      const pageId = own(params.pageId)
      const page = await source.page(pageId)
      const { releases, next } = await source.releases(pageId, cursor(params))
      return {
        items: releases.map((each) => ({
          release: coded("release_", each.releaseId),
          ...(each.version === undefined ? {} : { artifactVersion: each.version }),
          ...(each.what === undefined ? {} : { note: each.what }),
          by: each.by,
          atMs: each.at,
          lastLiveAtMs: each.live ? now : each.at,
          live: each.live && page.state === "live",
        })),
        ...(next ? { next } : {}),
      }
    },
    "pages.listVisits": async (params) => ({
      items: (await source.visits(own(params.pageId), 30))
        .filter((each) => each.opens > 0)
        .map(({ day, opens }) => ({ day, visits: opens })),
    }),
    "pages.listSaves": async (params) => {
      const { copies, next } = await source.contentCopies(
        own(params.pageId),
        cursor(params),
      )
      return {
        items: copies.map(({ copyId, ...copy }) => ({
          saveId: coded("save_", copyId),
          ...copy,
        })),
        ...(next ? { next } : {}),
      }
    },
    "pages.listPeople": async (params) => {
      const { items: people, next } = await source.people(
        own(params.pageId),
        cursor(params),
      )
      return { items: people.map(personOf), ...(next ? { next } : {}) }
    },
    "pages.publish": publish,
    "pages.restoreRelease": (params) =>
      change(params, {
        kind: "make_live",
        releaseId: own(params.release),
        ...(params.fromDraft ? { fromDraft: true } : {}),
        ...onPage(params),
      }),
    "pages.setAccess": (params) =>
      change(
        params,
        params.access === "public"
          ? { kind: "make_public", name: String(params.name), ...onPage(params) }
          : {
              kind: params.access === "link" ? "make_link_only" : "make_private",
              ...onPage(params),
            },
      ),
    "pages.replaceLink": (params) =>
      change(params, { kind: "renew_link", ...onPage(params) }),
    "pages.setOptions": (params) =>
      change(params, {
        kind: "set_options",
        options: params.options as never,
        ...onPage(params),
      }),
    "pages.setLive": (params) =>
      change(params, {
        kind: "set_together",
        on: params.together === true,
        ...(params.anyone === undefined ? {} : { anyone: params.anyone as "view" }),
        ...onTogether(params),
      }),
    "pages.setServerUnlock": (params) =>
      change(params, {
        kind: "let_servers_read",
        pageId: own(params.pageId),
        on: params.on === true,
        understood: true,
      }),
    "pages.unpublish": (params) =>
      change(params, { kind: "take_down", ...onPage(params) }),
    "pages.delete": async (params) => {
      await source.change(String(params.requestId), { kind: "delete", ...onPage(params) })
      return { requestId: params.requestId, pageId: params.pageId }
    },
    "pages.restoreSave": (params) =>
      change(params, {
        kind: "go_back_to_content",
        copyId: own(params.saveId),
        ...onTogether(params),
      }),
    "pages.invite": async (params) => {
      const email = String(params.email)
      const role = params.role as PersonRole
      const invite = { kind: "invite", pageId: own(params.pageId), email, role } as const
      await source.change(String(params.requestId), invite)
      return invited(params, (each) => each.email === email)
    },
    "pages.setRole": async (params) => {
      const role = params.role as PersonRole
      await source.change(String(params.requestId), {
        kind: "set_role",
        role,
        ...onPerson(params),
      })
      return invited(params, (each) => each.personId === params.personId)
    },
    "pages.removePerson": async (params) => {
      const removing = { kind: "remove_person", ...onPerson(params) } as const
      await source.change(String(params.requestId), removing)
      return { requestId: params.requestId, personId: params.personId }
    },
    "pages.publishDraft": (params) =>
      change(params, {
        kind: "publish_draft",
        pageId: own(params.pageId),
        artifact: refOf(params.artifactId),
        version: Number(params.version),
        ...(params.replaces === undefined ? {} : { replaces: own(params.replaces) }),
      }),
    "pages.closeDraft": (params) =>
      change(params, {
        kind: "close_draft",
        pageId: own(params.pageId),
        releaseId: own(params.release),
      }),
    "pages.copy": async (params) => {
      const { folderId, projectId }: ArtifactPlace = params.place ?? {}
      const place: CopyPlace = {
        ...(folderId === undefined ? {} : { folderId }),
        ...(projectId === undefined ? {} : { channelId: projectId }),
      }
      const asked = { kind: "copy", url: String(params.url), place } as const
      const { artifact, version } = await source.bring(String(params.requestId), asked)
      return broughtAnswer(params, artifact, version)
    },
    "pages.createArtifact": checkOut,
  }
  const rowOf = async (artifact: ArtifactRef): Promise<ArtifactHere> => {
    const found = await source.standing(artifact)
    const isPage = found.kind === "page"
    const { kind, name } = isPage ? found.page : found.offer
    return {
      ...(answers.chat === "deleted" ? {} : { conversationId: chatId }),
      artifactId: artifact.artifactId,
      name,
      mediaType: kind === "app" ? "text/html" : "text/markdown",
      kind: kind === "app" ? "page" : "document",
      size: 1,
      version: isPage ? newest(found.page) : found.offer.version,
      digest: `sha256:${"0".repeat(64)}`,
      recordedAtMs: (isPage ? found.page.ready?.at : undefined) ?? now,
      publisher: "agent",
      reach: "own",
      revision: 1,
    }
  }
  const request = async (method: string, params: unknown) => {
    const asked = params as Asked
    sent.push({ method, params: asked })
    const refused = answers.refuse[method]
    if (refused !== undefined)
      throw typeof refused === "string" ? new NessaRpcError(refused, "No.") : refused
    try {
      const answer = methods[method]
      if (!answer) throw new Error(`No answer to ${method}`)
      return await answer(asked)
    } catch (error) {
      if (refusalOf(error).kind === "malformed") return { broken: true }
      throw causeOf(error)
    }
  }
  const { calls } = answeringClient(
    Object.fromEntries(
      Object.keys(methods).map((method) => [
        method,
        (params: unknown) => request(method, params) as never,
      ]),
    ),
  )
  return {
    client: { cloud: { ...calls.cloud } },
    library: async () => ({
      rows: await Promise.all(artifacts.map(rowOf)),
      whole: true,
    }),
    chats: {
      index: async () => ({
        sections: [],
        channels: [],
        sessions:
          answers.chat === "put away" || answers.chat === "deleted"
            ? []
            : [chatNow(answers.chat, now)],
      }),
      send: async (message) => {
        sent.push({ method: "chat.send", params: { ...message } })
        if (answers.refuse["chat.send"] !== undefined) throw new Error("Not taken")
        said.push(message)
      },
    },
    said,
    sent,
    wireArtifact: (artifactId) => coded("", artifactId),
    wirePage: (pageId) => coded("page_", pageId),
    set: (over) => {
      answers = { ...answers, ...over }
    },
  }
}
