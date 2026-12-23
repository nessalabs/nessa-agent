import type { ClientFiles, ClientGroups } from "@nessa/client/internal"

export type AppGateway = Pick<
  ClientGroups["plugins"],
  | "callMcpAppTool"
  | "getMcpAppResource"
  | "releaseMcpApp"
  | "sendMcpAppMessage"
  | "setMcpAppModelContext"
> &
  Pick<ClientFiles, "readAppResource">

export function appGateway(
  connected: () => Promise<{
    readonly calls: Pick<ClientGroups, "plugins">
    readonly files: Pick<ClientFiles, "readAppResource">
  }>,
  whileReviewed: <T>(conversationId: string, act: () => Promise<T>) => Promise<T>,
): AppGateway {
  const plugins = () => connected().then(({ calls }) => calls.plugins)
  return {
    callMcpAppTool: (params, options) =>
      whileReviewed(params.conversationId, async () =>
        (await plugins()).callMcpAppTool(params, options),
      ),
    sendMcpAppMessage: (params, options) =>
      whileReviewed(params.conversationId, async () =>
        (await plugins()).sendMcpAppMessage(params, options),
      ),
    getMcpAppResource: async (params, options) =>
      (await plugins()).getMcpAppResource(params, options),
    setMcpAppModelContext: async (params, options) =>
      (await plugins()).setMcpAppModelContext(params, options),
    releaseMcpApp: async (params, options) =>
      (await plugins()).releaseMcpApp(params, options),
    readAppResource: async (resource, options) =>
      (await connected()).files.readAppResource(resource, options),
  }
}
