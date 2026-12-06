import { mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { nessaApp } from "./app.ts"
import { STACK_NAME, TEMPLATE_BODY_LIMIT_BYTES } from "./names.ts"

export interface Synthesized {
  readonly template: Record<string, any>
  readonly pretty: string
  readonly bodyBytes: number
}

export function synthesize(): Synthesized {
  const outdir = mkdtempSync(join(tmpdir(), "nessa-cdk-"))
  try {
    const { app } = nessaApp(outdir)
    const assembly = app.synth()
    const artifact = assembly.getStackByName(STACK_NAME)
    const assets = JSON.parse(
      readFileSync(join(outdir, `${STACK_NAME}.assets.json`), "utf8"),
    ) as { files?: Record<string, unknown>; dockerImages?: Record<string, unknown> }
    const extra = Object.entries(assets.files ?? {}).filter(
      ([, file]) =>
        (file as { source: { path: string } }).source.path !== artifact.templateFile,
    )
    if (extra.length > 0 || Object.keys(assets.dockerImages ?? {}).length > 0) {
      throw new Error("The stack needs assets. It must deploy from its template alone.")
    }
    const template = artifact.template as Record<string, any>
    const bodyBytes = Buffer.byteLength(JSON.stringify(template))
    if (bodyBytes > TEMPLATE_BODY_LIMIT_BYTES) {
      throw new Error(
        `The template is ${bodyBytes} bytes. CloudFormation takes at most ${TEMPLATE_BODY_LIMIT_BYTES} in a request.`,
      )
    }
    return { template, pretty: `${JSON.stringify(template, null, 2)}\n`, bodyBytes }
  } finally {
    rmSync(outdir, { recursive: true, force: true })
  }
}

export const TEMPLATE_PATH = new URL("../template/nessa.template.json", import.meta.url)
