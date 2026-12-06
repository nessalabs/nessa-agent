import { writeFileSync } from "node:fs"
import { join } from "node:path"
import { startFakeModelProvider } from "../lib/fake-model-provider.mjs"

export default {
  name: "modelProvider",
  needs: [],
  async start(context) {
    const provider = await startFakeModelProvider({
      seed: Number(context.knobs?.seed ?? 1),
    })
    context.defer(() => provider.close())
    const prices = provider.priceBook(join(context.directory, "model-prices.json"))
    const reportAccounts = join(context.directory, "report-accounts.json")
    writeFileSync(
      reportAccounts,
      `${JSON.stringify({ everyMs: 300, finalAfterMs: 0, accounts: [] })}\n`,
      { mode: 0o600 },
    )
    return {
      ...provider,
      prices,
      reportAccounts,
      environment: {
        NESSA_EGRESS_REPORT_ACCOUNTS: reportAccounts,
        NESSA_EGRESS_ANTHROPIC_URL: provider.url,
        NESSA_EGRESS_OPENAI_URL: `${provider.url}/v1`,
      },
      close: undefined,
    }
  },
}
