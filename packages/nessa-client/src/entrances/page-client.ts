import "../protocol/product-shapes-at-once.js"
import { createNessaPage, type NessaPage } from "../presentation/nessa-page.js"
import { chatFiles } from "../application/client-files.js"
import type { PageHostContext, PageTheme } from "../protocol/page-messages.js"
import { pageLiveFeeds } from "../application/page-live-feeds.js"
import { PageLink } from "../application/page-link.js"
import type { PagePort } from "../ports/page-port.js"
import { PageSession } from "../application/page-session.js"
import { pieceUpload } from "../application/piece-upload.js"
import { systemClock } from "../transport/system-clock.js"
import { Calls } from "../application/calls.js"
import { NessaClientConfig } from "../application/client-config.js"
import { longestWait } from "../domain/method-waits.js"
import { pluginGroups } from "../generated/product-groups.js"
import { productMethodRules } from "../generated/product-method-rules.js"
import type { ProductMethods } from "../generated/product-methods.js"
import { gatewayFollows } from "../application/gateway-follows.js"
import { pluginClientFollows } from "../presentation/client-follows.js"
import { groupsOf, together } from "../presentation/client-groups.js"
import { checkedAnswer } from "../protocol/answer-rules.js"
import { productListsCode } from "../protocol/product-shape.js"

export interface PageHost {
  readonly port: PagePort
  readonly theme: PageTheme
  readonly wear: (context: PageHostContext) => void
  readonly random: (bytes: Uint8Array<ArrayBuffer>) => Uint8Array
}

function uuid(random: PageHost["random"]): string {
  const bytes = random(new Uint8Array(16))
  bytes[6] = ((bytes[6] ?? 0) & 0x0f) | 0x40
  bytes[8] = ((bytes[8] ?? 0) & 0x3f) | 0x80
  const hex = Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("")
  return hex.replace(/^(.{8})(.{4})(.{4})(.{4})(.{12})$/, "$1-$2-$3-$4-$5")
}

export function openNessaPage({ port, theme, wear, random }: PageHost): NessaPage {
  const link = new PageLink(port)
  const session = new PageSession(link)
  const newId = () => uuid(random)
  const timeoutMs = new NessaClientConfig().requestTimeoutMs
  const calls = new Calls<ProductMethods>({
    connection: session,
    clock: systemClock,
    ids: { requestId: newId },
    rules: productMethodRules,
    listsCode: productListsCode,
    timeoutMs,
    longestWait,
    readAnswer: checkedAnswer,
  })
  const files = chatFiles({
    upload: pieceUpload((piece, options) =>
      calls.request("attachments.writeUpload", piece, options),
    ),
    readRange: (range, options) => calls.request("artifacts.read", range, options),
    clock: systemClock,
  })
  const follower = gatewayFollows({
    connection: session,
    clock: systemClock,
    chance: Math.random,
    answerWithinMs: timeoutMs,
  })
  const client = Object.freeze({
    ...together(groupsOf(pluginGroups, calls), pluginClientFollows(follower)),
    files,
    live: pageLiveFeeds(link),
  })
  return createNessaPage(link, client, theme, wear)
}
