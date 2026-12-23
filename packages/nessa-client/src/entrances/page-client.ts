import { createNessaPage, type NessaPage } from "../presentation/nessa-page.js"
import { GatewayClient } from "../presentation/gateway-client.js"
import type { PageHostContext, PageTheme } from "../protocol/page-messages.js"
import { PageLink } from "../application/page-link.js"
import type { PagePort } from "../ports/page-port.js"
import { PageSession } from "../application/page-session.js"
import { noFollows } from "../application/no-follows.js"
import { pieceUpload } from "../application/piece-upload.js"
import { systemClock } from "../transport/system-clock.js"
import { Calls } from "../application/calls.js"
import { NessaClientConfig } from "../application/client-config.js"
import { longestWait } from "../domain/method-waits.js"
import { pluginGroups } from "../generated/product-groups.js"
import { productMethodRules } from "../generated/product-method-rules.js"
import { sharedRefusals, type ProductMethods } from "../generated/product-methods.js"
import { groupsOf } from "../presentation/client-groups.js"
import { checkedAnswer } from "../protocol/product-shape.js"

export interface PageHost {
  readonly port: PagePort
  readonly theme: PageTheme
  readonly wear: (context: PageHostContext) => void
  readonly random: (bytes: Uint8Array<ArrayBuffer>) => Uint8Array
}

const noNetwork = () =>
  Promise.reject(new Error("A plugin's page has no network of its own"))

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
  const client = GatewayClient.overSession(session, {
    newRequestId: () => uuid(random),
    upload: pieceUpload(session),
    resources: { get: noNetwork },
    httpTimer: systemClock.after,
    follower: noFollows,
  })
  const calls = groupsOf(
    pluginGroups,
    new Calls<ProductMethods>({
      connection: session,
      clock: systemClock,
      ids: { requestId: () => uuid(random) },
      rules: productMethodRules,
      sharedRefusals,
      timeoutMs: new NessaClientConfig().requestTimeoutMs,
      longestWait,
      readAnswer: checkedAnswer,
    }),
  )
  return createNessaPage(link, { client, calls }, theme, wear)
}
