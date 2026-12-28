export type Cloud = "boat" | "agent37"

export interface CloudProvider {
  readonly id: Cloud
  readonly name: string
  readonly kind: string
  readonly detail: string
  readonly site: string
}

const providers = {
  boat: {
    id: "boat",
    name: "Boat",
    kind: "Cloud VMs",
    detail: "Cloud workspaces using your connected agent subscriptions.",
    site: "https://boat.dev",
  },
  agent37: {
    id: "agent37",
    name: "Agent37",
    kind: "Cloud VMs",
    detail: "Cloud workspaces on your own Agent37 account.",
    site: "https://www.agent37.com/dashboard/cloud",
  },
} as const satisfies { readonly [id in Cloud]: CloudProvider & { readonly id: id } }

export const clouds: readonly CloudProvider[] = Object.values(providers)

export function cloudProvider(id: Cloud): CloudProvider {
  return providers[id]
}

export interface CloudChoice {
  readonly id: Cloud
  readonly label: string
  readonly disabled: boolean
}

export function cloudChoices(
  connected: (id: Cloud) => boolean,
  say: "named" | "with-state" = "named",
): readonly CloudChoice[] {
  return clouds.map(({ id, name }) => {
    const ready = connected(id)
    return {
      id,
      label: ready || say === "named" ? name : `${name} (not connected)`,
      disabled: !ready,
    }
  })
}
