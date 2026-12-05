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
    return { ...provider, prices, environment: {}, close: undefined }
  },
}
