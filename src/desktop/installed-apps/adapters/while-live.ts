import type { InstalledAppsGateway } from "./installed-apps-gateway"

export class GatewayReplacedError extends Error {
  constructor() {
    super("The gateway this change was made on has been replaced")
    this.name = "GatewayReplacedError"
  }
}

export function whileLive(
  gateway: InstalledAppsGateway,
  live: () => boolean,
): InstalledAppsGateway {
  const checked = async <T>(answer: Promise<T>): Promise<T> => {
    const settled = await answer.then(
      (value) => ({ value }),
      (cause: unknown) => ({ cause }),
    )
    if (!live()) throw new GatewayReplacedError()
    if ("cause" in settled) throw settled.cause
    return settled.value
  }
  return {
    pageStarter: (...args) => checked(gateway.pageStarter(...args)),
    review: (...args) => checked(gateway.review(...args)),
    install: (...args) => checked(gateway.install(...args)),
    update: (...args) => checked(gateway.update(...args)),
    installed: () => checked(gateway.installed()),
    read: (...args) => checked(gateway.read(...args)),
    catalogue: () => checked(gateway.catalogue()),
    catalogueRead: (...args) => checked(gateway.catalogueRead(...args)),
    uninstall: (...args) => checked(gateway.uninstall(...args)),
    setMounted: (...args) => checked(gateway.setMounted(...args)),
    setPermission: (...args) => checked(gateway.setPermission(...args)),
    issueCredential: (...args) => checked(gateway.issueCredential(...args)),
    revokeCredentials: (...args) => checked(gateway.revokeCredentials(...args)),
    stop: (...args) => checked(gateway.stop(...args)),
  }
}
