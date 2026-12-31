const STARTUP_ANSWERS: ReadonlyMap<string, object> = new Map<string, object>([
  ["cloud.getStatus", { state: "disconnected" }],
  ["handovers.list", { items: [], complete: true }],
  ["sessionPlaces.list", { items: [], complete: true }],
  ["organization.getMembershipSource", { managed: false }],
  ["budgets.list", { revision: 0, items: [] }],
  ["window.publishBrowserPages", {}],
  ["machines.getOverview", {}],
  ["reminders.follow", {}],
  ["window.followAgentTabs", {}],
  ["secrets.list", { items: [], vaultLocked: false }],
  [
    "enterprise.get",
    {
      enterpriseId: "enterprise-of-one",
      name: "Personal",
      ofOne: true,
      role: null,
      organizations: [],
      complete: true,
      view: { revision: 1, issuedAtMs: 1, ageMs: 0, maxAgeMs: 60_000, fresh: true },
    },
  ],
])

export function startupAnswer(method: string | undefined): object | undefined {
  return method === undefined ? undefined : STARTUP_ANSWERS.get(method)
}
