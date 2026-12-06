import { readFileSync } from "node:fs"
import { App, DefaultStackSynthesizer, Validations } from "aws-cdk-lib"
import nag from "cdk-nag"
import { STACK_NAME } from "./names.ts"
import { NessaStack } from "./nessa-stack.ts"

const settings = JSON.parse(
  readFileSync(new URL("../cdk.json", import.meta.url), "utf8"),
) as {
  context: Record<string, unknown>
}

export function nessaApp(outdir?: string): { app: App; stack: NessaStack } {
  const app = new App({ outdir, analyticsReporting: false, context: settings.context })
  const stack = new NessaStack(app, STACK_NAME, {
    synthesizer: new DefaultStackSynthesizer({ generateBootstrapVersionRule: false }),
  })
  Validations.of(app).addPlugins(new nag.AwsSolutionsChecks(app))
  return { app, stack }
}
