const document = "desktop-workspace-browser-bridge-effect"

function replaceOnce(spec, oldText, newText) {
  const count = spec.split(oldText).length - 1
  if (count !== 1) {
    throw new Error(
      `${document}: expected one match, found ${count} for ${JSON.stringify(oldText)}`,
    )
  }
  return spec.replace(oldText, newText)
}

function replaceAll(spec, pairs) {
  return pairs.reduce(
    (current, [oldText, newText]) => replaceOnce(current, oldText, newText),
    spec,
  )
}

export const probes = [
  {
    document,
    name: "host checks on receipt, page runs later",
    expectedRules: ["EffectOnApprovedDoc"],
    mutate: (spec) =>
      replaceAll(spec, [
        [
          "          /\\ IF doc = approved[i] /\\ ~Expired(i)\n",
          "          /\\ IF ~Expired(i)\n",
        ],
        [
          '  /\\ i = cur /\\ out[i] = "pending" /\\ i \\notin sent\n',
          '  /\\ i = cur /\\ out[i] = "pending" /\\ i \\notin sent /\\ doc = approved[i]\n',
        ],
      ]),
  },
  {
    document,
    name: "host ignores the deadline",
    expectedRules: ["NoRunAfterGiveUp"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        "          /\\ IF doc = approved[i] /\\ ~Expired(i)\n",
        "          /\\ IF doc = approved[i]\n",
      ),
  },
  {
    document,
    name: "a resent request runs again",
    expectedRules: ["NoFalseRefusal"],
    mutate: (spec) => replaceOnce(spec, "  /\\ IF i \\in ran\n", "  /\\ IF FALSE\n"),
  },
  {
    document,
    name: "timeout told as refused",
    expectedRules: ["NoFalseRefusal"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        '  /\\ out\' = [out EXCEPT ![cur] = "unconfirmed"]\n',
        '  /\\ out\' = [out EXCEPT ![cur] = "refused"]\n',
      ),
  },
  {
    document,
    name: "answer taken without its id",
    expectedRules: ["OkIsItsOwn", "NoFalseRefusal"],
    mutate: (spec) =>
      replaceOnce(
        spec,
        '  /\\ r \\in ans /\\ r.id = cur /\\ out[r.id] = "pending"\n',
        '  /\\ r \\in ans /\\ cur # 0 /\\ (IF cur = 0 THEN FALSE ELSE out[cur] = "pending")\n',
      ),
  },
]
