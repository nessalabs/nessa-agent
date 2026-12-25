import type { ClientGroups, PagesGetStandingResult } from "@nessa/client/internal"
import { CloudRefused } from "../../../cloud/model/refusal"
import { parseQualifiedId } from "../../../workspace/model/gateway-id"
import type { FirstPublish, PageChange } from "../../model/page-change"
import { artifactHere, type ArtifactHere, type LibraryRead } from "./artifact-here"
import { askForMerge, chatOf, isAtWork, mergeWords, type AppChats } from "./merge-chat"
import { clashingVersion } from "./page-views"

export type PageCalls = Pick<
  ClientGroups["cloud"],
  | "listPages"
  | "findPageByArtifact"
  | "getPage"
  | "getPageStanding"
  | "listPageReleases"
  | "listPageVisits"
  | "listPageSaves"
  | "listPagePeople"
  | "publishPage"
  | "restorePageRelease"
  | "setPageAccess"
  | "replacePageLink"
  | "setPageOptions"
  | "unpublishPage"
  | "deletePage"
  | "setPageLive"
  | "restorePageSave"
  | "setPageServerUnlock"
  | "invitePage"
  | "setPageRole"
  | "removePagePerson"
  | "publishPageDraft"
  | "closePageDraft"
  | "copyPage"
  | "createPageArtifact"
  | "getUsage"
>

export interface PublishClient {
  readonly cloud: PageCalls
  readonly library: LibraryRead
}

export type PageCall = (cloud: PageCalls, requestId: string) => Promise<unknown>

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

async function artifactOf(cloud: PageCalls, pageId: string): Promise<string> {
  const { artifactId } = (await cloud.getPage({ pageId })).page.summary
  if (artifactId === undefined) throw new CloudRefused({ kind: "gone" })
  return artifactId
}

function seenClash(standing: PagesGetStandingResult, overClash: number): number {
  const clashing = clashingVersion(standing)
  if (clashing?.change !== overClash) throw new CloudRefused({ kind: "changed_since" })
  return clashing.over
}

async function chatArtifact(
  { library }: PublishClient,
  artifactId: string | undefined,
): Promise<ArtifactHere> {
  const here =
    artifactId === undefined ? undefined : await artifactHere(library, artifactId)
  if (!here) throw new CloudRefused({ kind: "gone" })
  return here
}

async function mergeCall(
  client: PublishClient,
  chats: AppChats,
  { pageId: qualified, overClash, access }: Extract<PageChange, { kind: "merge" }>,
): Promise<PageCall> {
  const { cloud } = client
  const { gatewayId, rawId: pageId } = parseQualifiedId(qualified)
  const standing = await cloud.getPageStanding({ pageId })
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
  return async (cloud, requestId) => {
    const { version: theirs } = await cloud.createPageArtifact(
      { pageId, access, over },
      { requestId },
    )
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
    return (cloud, requestId) => cloud.publishPage({ ...first }, { requestId })
  }
  const pageId = parseQualifiedId(change.pageId).rawId
  switch (change.kind) {
    case "update": {
      const { version, over: expectedChange } = change
      const artifactId = await artifactOf(client.cloud, pageId)
      return (cloud, requestId) =>
        cloud.publishPage(
          { artifactId, version, pageId, ifRevision: expectedChange },
          { requestId },
        )
    }
    case "make_live": {
      const { releaseId: release, over: expectedChange, fromDraft } = change
      const back = {
        pageId,
        ifRevision: expectedChange,
        release,
        ...(fromDraft ? { fromDraft } : {}),
      }
      return (cloud, requestId) => cloud.restorePageRelease({ ...back }, { requestId })
    }
    case "make_public": {
      const { name, over: expectedChange } = change
      return (cloud, requestId) =>
        cloud.setPageAccess(
          { pageId, ifRevision: expectedChange, access: "public", name },
          { requestId },
        )
    }
    case "make_link_only":
    case "make_private": {
      const access = change.kind === "make_private" ? "private" : "link"
      return (cloud, requestId) =>
        cloud.setPageAccess({ pageId, ifRevision: change.over, access }, { requestId })
    }
    case "renew_link":
      return (cloud, requestId) =>
        cloud.replacePageLink({ pageId, ifRevision: change.over }, { requestId })
    case "set_options": {
      const { options, over: expectedChange } = change
      return (cloud, requestId) =>
        cloud.setPageOptions(
          { pageId, ifRevision: expectedChange, options },
          { requestId },
        )
    }
    case "take_down":
      return (cloud, requestId) =>
        cloud.unpublishPage({ pageId, ifRevision: change.over }, { requestId })
    case "delete":
      return (cloud, requestId) =>
        cloud.deletePage({ pageId, ifRevision: change.over }, { requestId })
    case "set_together": {
      const { on: together, overTogether: expectedLiveChange } = change
      const anyone =
        change.anyone ?? (await client.cloud.getPage({ pageId })).page.live.anyone
      return (cloud, requestId) =>
        cloud.setPageLive(
          {
            pageId,
            ifLiveRevision: expectedLiveChange,
            together,
            ...(anyone === undefined ? {} : { anyone }),
          },
          { requestId },
        )
    }
    case "go_back_to_content": {
      const { copyId: saveId, overTogether: expectedLiveChange } = change
      return (cloud, requestId) =>
        cloud.restorePageSave(
          { pageId, saveId, ifLiveRevision: expectedLiveChange },
          { requestId },
        )
    }
    case "let_servers_read": {
      const { on, understood: confirmed } = change
      return (cloud, requestId) =>
        cloud.setPageServerUnlock({ pageId, on, confirmed }, { requestId })
    }
    case "invite": {
      const { email, role } = change
      return (cloud, requestId) =>
        cloud.invitePage({ pageId, email, role }, { requestId })
    }
    case "set_role": {
      const { personId, role, overPerson: expectedPersonChange } = change
      return (cloud, requestId) =>
        cloud.setPageRole(
          { pageId, personId, role, ifPersonRevision: expectedPersonChange },
          { requestId },
        )
    }
    case "remove_person": {
      const { personId, overPerson: expectedPersonChange } = change
      return (cloud, requestId) =>
        cloud.removePagePerson(
          { pageId, personId, ifPersonRevision: expectedPersonChange },
          { requestId },
        )
    }
    case "publish_draft": {
      const { version, replaces } = change
      const { artifactId } = change.artifact
      return (cloud, requestId) =>
        cloud.publishPageDraft(
          {
            pageId,
            artifactId,
            version,
            ...(replaces === undefined ? {} : { ifDraft: replaces }),
          },
          { requestId },
        )
    }
    case "close_draft": {
      const { releaseId: release } = change
      return (cloud, requestId) =>
        cloud.closePageDraft({ pageId, release }, { requestId })
    }
    case "merge":
      return mergeCall(client, chats, change)
  }
}
