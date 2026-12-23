import type {
  ArtifactsApi,
  NessaCloudApi,
  PagesApi,
  PageStandingResult,
} from "@nessa/client/internal"
import { CloudRefused } from "../../../cloud/model/refusal"
import { parseQualifiedId } from "../../../workspace/model/gateway-id"
import type { FirstPublish, PageChange } from "../../model/page-change"
import { artifactHere, type ArtifactHere } from "./artifact-here"
import { askForMerge, chatOf, isAtWork, mergeWords, type AppChats } from "./merge-chat"
import { clashingVersion } from "./page-views"

export interface PublishClient {
  readonly pages: PagesApi
  readonly artifacts: Pick<ArtifactsApi, "library">
  readonly nessaCloud: Pick<NessaCloudApi, "status" | "usage">
}

export type PageCall = (pages: PagesApi, requestId: string) => Promise<unknown>

export function gatewayOf(change: PageChange): string {
  return change.kind === "publish"
    ? change.artifact.gatewayId
    : parseQualifiedId(change.pageId).gatewayId
}

function firstOf({ artifact, version, to, rules }: FirstPublish) {
  const { options, together, anyone } = rules
  const { artifactId } = artifact
  const unlisted = { ...options, searchable: false }
  switch (to.access) {
    case "public":
      return { artifactId, version, first: { ...to, options, together, anyone } }
    case "link": {
      const locked = { ...unlisted, copies: false }
      return { artifactId, version, first: { ...to, options: locked, together, anyone } }
    }
    case "private":
      return { artifactId, version, first: { ...to, options: unlisted, together } }
  }
}

async function artifactOf(pages: PagesApi, pageId: string): Promise<string> {
  const { artifactId } = (await pages.read({ pageId })).page.summary
  if (artifactId === undefined) throw new CloudRefused({ kind: "gone" })
  return artifactId
}

function seenClash(standing: PageStandingResult, overClash: number): number {
  const clashing = clashingVersion(standing)
  if (clashing?.change !== overClash) throw new CloudRefused({ kind: "changed_since" })
  return clashing.over
}

async function chatArtifact(
  { artifacts }: PublishClient,
  artifactId: string | undefined,
): Promise<ArtifactHere> {
  const here =
    artifactId === undefined ? undefined : await artifactHere(artifacts, artifactId)
  if (!here) throw new CloudRefused({ kind: "gone" })
  return here
}

async function mergeCall(
  client: PublishClient,
  chats: AppChats,
  { pageId: qualified, overClash, access }: Extract<PageChange, { kind: "merge" }>,
): Promise<PageCall> {
  const { pages } = client
  const { gatewayId, rawId: pageId } = parseQualifiedId(qualified)
  const standing = await pages.standing({ pageId })
  const over = seenClash(standing, overClash)
  const here = await chatArtifact(client, standing.artifactId)
  const chat = await chatOf(chats, gatewayId, here)
  if (!chat) throw new CloudRefused({ kind: "chat_put_away" })
  const { merging, hasLive } = standing
  if (merging !== undefined && hasLive) {
    if (isAtWork(chat)) throw new CloudRefused({ kind: "changed_since" })
    const words = mergeWords(here, { theirs: over, yours: merging })
    return (_, requestId) => askForMerge(chats, chat, words, requestId)
  }
  const yours = merging ?? over
  return async (pages, requestId) => {
    const { version: theirs } = await pages.checkOut({
      requestId,
      pageId,
      access,
      over,
    })
    await askForMerge(chats, chat, mergeWords(here, { theirs, yours }), requestId)
  }
}

export async function pageCall(
  client: PublishClient,
  chats: AppChats,
  change: PageChange,
): Promise<PageCall> {
  if (change.kind === "publish") {
    const first = firstOf(change)
    return (pages, requestId) => pages.publish({ requestId, ...first })
  }
  const pageId = parseQualifiedId(change.pageId).rawId
  switch (change.kind) {
    case "update": {
      const { version, over: expectedChange } = change
      const artifactId = await artifactOf(client.pages, pageId)
      return (pages, requestId) =>
        pages.publish({ requestId, artifactId, version, pageId, expectedChange })
    }
    case "make_live": {
      const { releaseId: release, over: expectedChange, fromDraft } = change
      const back = {
        pageId,
        expectedChange,
        release,
        ...(fromDraft ? { fromDraft } : {}),
      }
      return (pages, requestId) => pages.restore({ requestId, ...back })
    }
    case "make_public": {
      const { name, over: expectedChange } = change
      return (pages, requestId) =>
        pages.setAccess({ requestId, pageId, expectedChange, access: "public", name })
    }
    case "make_link_only":
    case "make_private": {
      const { over: expectedChange } = change
      const access = change.kind === "make_private" ? "private" : "link"
      return (pages, requestId) =>
        pages.setAccess({ requestId, pageId, expectedChange, access })
    }
    case "renew_link":
      return (pages, requestId) =>
        pages.replaceLink({ requestId, pageId, expectedChange: change.over })
    case "set_options": {
      const { options, over: expectedChange } = change
      return (pages, requestId) =>
        pages.setOptions({ requestId, pageId, expectedChange, options })
    }
    case "take_down":
      return (pages, requestId) =>
        pages.takeDown({ requestId, pageId, expectedChange: change.over })
    case "delete":
      return (pages, requestId) =>
        pages.delete({ requestId, pageId, expectedChange: change.over })
    case "set_together": {
      const { on: together, overTogether: expectedLiveChange } = change
      const anyone =
        change.anyone ?? (await client.pages.read({ pageId })).page.live.anyone
      return (pages, requestId) =>
        pages.setLive({
          requestId,
          pageId,
          expectedLiveChange,
          together,
          ...(anyone === undefined ? {} : { anyone }),
        })
    }
    case "go_back_to_content": {
      const { copyId: saveId, overTogether: expectedLiveChange } = change
      return (pages, requestId) =>
        pages.restoreSave({ requestId, pageId, saveId, expectedLiveChange })
    }
    case "let_servers_read": {
      const { on, understood: confirmed } = change
      return (pages, requestId) =>
        pages.setServerUnlock({ requestId, pageId, on, confirmed })
    }
    case "invite": {
      const { email, role } = change
      return (pages, requestId) => pages.invite({ requestId, pageId, email, role })
    }
    case "set_role": {
      const { personId, role, overPerson: expectedPersonChange } = change
      return (pages, requestId) =>
        pages.setRole({ requestId, pageId, personId, role, expectedPersonChange })
    }
    case "remove_person": {
      const { personId, overPerson: expectedPersonChange } = change
      return (pages, requestId) =>
        pages.removePerson({ requestId, pageId, personId, expectedPersonChange })
    }
    case "publish_draft": {
      const { version, replaces } = change
      const { artifactId } = change.artifact
      return (pages, requestId) =>
        pages.publishDraft({
          requestId,
          pageId,
          artifactId,
          version,
          ...(replaces === undefined ? {} : { replaces }),
        })
    }
    case "close_draft": {
      const { releaseId: release } = change
      return (pages, requestId) => pages.closeDraft({ requestId, pageId, release })
    }
    case "merge":
      return mergeCall(client, chats, change)
  }
}
