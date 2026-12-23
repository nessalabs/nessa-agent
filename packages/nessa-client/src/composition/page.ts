import { createNessaPage, type NessaPage } from "../presentation/nessa-page.js"
import { NessaClient } from "../presentation/nessa-client.js"
import type { PageHostContext, PageTheme } from "../protocol/page-messages.js"
import { PageLink, type PagePort } from "../transport/page-link.js"
import { PageSession } from "../transport/page-session.js"
import { pieceUpload } from "../transport/piece-upload.js"
import { httpTimer } from "./root.js"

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
  const client = NessaClient.overSession(session, {
    newRequestId: () => uuid(random),
    upload: pieceUpload(session),
    resources: { get: noNetwork },
    httpTimer,
  })
  return createNessaPage(link, client, theme, wear)
}
