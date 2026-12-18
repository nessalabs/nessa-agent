const document = "desktop-workspace-project-tab-places"

export const probes = [
  {
    document,
    name: "Show the parked front whatever project it was parked from",
    expectedRules: ["ShownScoped"],
    mutate: (spec) =>
      spec.replace(
        `  IF \\E e \\in ParkedIn(pk, sh) : e.t = pf`,
        `  IF \\E e \\in pk : e.t = pf`,
      ),
  },
  {
    document,
    name: "Restore a stashed layout with chats that ended",
    expectedRules: ["ViewAlive"],
    mutate: (spec) =>
      spec.replace(
        `Restore(k, stillAlive) == IF stash = k THEN Extra \\cap stillAlive ELSE {}`,
        `Restore(k, stillAlive) == IF stash = k THEN Extra ELSE {}`,
      ),
  },
  {
    document,
    name: "Park a tab without moving the layout to its new key",
    expectedRules: ["LiveIsShown"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Swap(front', parked', pfront, shown)\n\nShowParked`,
        `  /\\ UNCHANGED <<live, panes, stash>>\n\nShowParked`,
      ),
  },
  {
    document,
    name: "Keep a parked chat after it ended",
    expectedRules: ["ParkingAlive"],
    mutate: (spec) =>
      spec.replace(`  /\\ parked' = {e \\in parked : e.t # s}`, `  /\\ parked' = parked`),
  },
  {
    document,
    name: "Unpark without taking the item off the pill",
    expectedRules: ["OneHome"],
    mutate: (spec) =>
      spec.replace(
        `    /\\ parked' = parked \\ {e}\n    /\\ pfront' = None`,
        `    /\\ parked' = parked\n    /\\ pfront' = None`,
      ),
  },
  {
    document,
    name: "Close the front tab and leave it in front",
    expectedRules: ["FrontExists"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ front' = [front EXCEPT ![shown] = IF @ = t THEN next ELSE @]`,
        `  /\\ UNCHANGED front`,
      ),
  },
]
