import type { PagesApi, PageStandingResult } from "@nessa/client"
import { CloudRefused } from "../../../cloud/model/refusal"
import { parseQualifiedId } from "../../../workspace/model/gateway-id"
import type { FirstPublish, PageChange } from "../../model/page-change"
import { clashingVersion } from "./page-views"

export type PageCall = (requestId: string) => Promise<unknown>

export function gatewayOf(change: PageChange): string {
  return change.kind === "publish"
    ? change.artifact.gatewayId
    : parseQualifiedId(change.pageId).gatewayId
}

function firstOf({ artifact, version, to, rules }: FirstPublish) {
  const { options, together, anyone } = rules
  const { artifactId } = artifact
  return {
    artifactId,
    version,
    first:
      to.access === "public"
        ? { access: to.access, name: to.name, options, together, anyone }
        : { access: to.access, options: { ...options, searchable: false }, together },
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
  if (standing.merging !== undefined) throw new CloudRefused({ kind: "not_allowed" })
  return clashing.over
}

export async function pageCall(pages: PagesApi, change: PageChange): Promise<PageCall> {
  if (change.kind === "publish") {
    const first = firstOf(change)
    return (requestId) => pages.publish({ requestId, ...first })
  }
  const pageId = parseQualifiedId(change.pageId).rawId
  switch (change.kind) {
    case "update": {
      const { version, over: expectedChange } = change
      const artifactId = await artifactOf(pages, pageId)
      return (requestId) =>
        pages.publish({ requestId, artifactId, version, pageId, expectedChange })
    }
    case "make_live": {
      const { releaseId: release, over: expectedChange } = change
      return (requestId) => pages.restore({ requestId, pageId, expectedChange, release })
    }
    case "make_public": {
      const { name, over: expectedChange } = change
      return (requestId) =>
        pages.setAccess({ requestId, pageId, expectedChange, access: "public", name })
    }
    case "make_private":
      return (requestId) =>
        pages.setAccess({
          requestId,
          pageId,
          expectedChange: change.over,
          access: "private",
        })
    case "set_options": {
      const { options, over: expectedChange } = change
      return (requestId) =>
        pages.setOptions({ requestId, pageId, expectedChange, options })
    }
    case "take_down":
      return (requestId) =>
        pages.takeDown({ requestId, pageId, expectedChange: change.over })
    case "delete":
      return (requestId) =>
        pages.delete({ requestId, pageId, expectedChange: change.over })
    case "set_together": {
      const { on: together, overTogether: expectedLiveChange } = change
      const anyone = change.anyone ?? (await pages.read({ pageId })).page.live.anyone
      return (requestId) =>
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
      return (requestId) =>
        pages.restoreSave({ requestId, pageId, saveId, expectedLiveChange })
    }
    case "let_servers_read": {
      const { on, understood: confirmed } = change
      return (requestId) => pages.setServerUnlock({ requestId, pageId, on, confirmed })
    }
    case "invite": {
      const { email, role } = change
      return (requestId) => pages.invite({ requestId, pageId, email, role })
    }
    case "set_role": {
      const { personId, role, overPerson: expectedPersonChange } = change
      return (requestId) =>
        pages.setRole({ requestId, pageId, personId, role, expectedPersonChange })
    }
    case "remove_person": {
      const { personId, overPerson: expectedPersonChange } = change
      return (requestId) =>
        pages.removePerson({ requestId, pageId, personId, expectedPersonChange })
    }
    case "publish_draft": {
      const { version, replaces } = change
      const { artifactId } = change.artifact
      return (requestId) =>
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
      return (requestId) => pages.closeDraft({ requestId, pageId, release })
    }
    case "merge": {
      const over = seenClash(await pages.standing({ pageId }), change.overClash)
      return (requestId) => pages.checkOut({ requestId, pageId, over })
    }
  }
}
