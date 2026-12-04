const names = "auth-person-names"

export const probes = [
  {
    document: names,
    name: "Let a member rename someone",
    expectedRules: ["OnlyAdminsName"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ IF actor \\in Admins /\\ base[actor] = rev /\\ x \\in Registered`,
        `  /\\ IF base[actor] = rev /\\ x \\in Registered`,
      ),
  },
  {
    document: names,
    name: "Apply a rename read at an older revision",
    expectedRules: ["NoLostEdit"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ IF actor \\in Admins /\\ base[actor] = rev /\\ x \\in Registered`,
        `  /\\ IF actor \\in Admins /\\ x \\in Registered`,
      ),
  },
  {
    document: names,
    name: "Let a member register a person",
    expectedRules: ["OnlyAdminsName"],
    mutate: (spec) =>
      spec.replace(
        `Register(actor, x, n) ==\n  /\\ actor \\in Admins\n`,
        `Register(actor, x, n) ==\n`,
      ),
  },
  {
    document: names,
    name: "Let a rename clear a name",
    expectedRules: ["NamedStayNamed"],
    mutate: (spec) =>
      spec.replace(
        `       THEN /\\ Commit(actor, [name EXCEPT ![x] = n])`,
        `       THEN /\\ Commit(actor, [name EXCEPT ![x] = None])`,
      ),
  },
]
