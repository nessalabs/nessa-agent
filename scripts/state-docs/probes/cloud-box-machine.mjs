function replaceExactlyOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error("The expected unique cloud-box-machine action was not found")
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const control = (name, expectedRules, ...edits) => ({
  document: "gateway-cloud-box-machine",
  name,
  expectedRules,
  mutate: (spec) =>
    edits.reduce(
      (text, [before, after]) => replaceExactlyOnce(text, before, after),
      spec,
    ),
})

export const probes = [
  control(
    "Ask the cloud before the key is saved",
    ["NothingCostsUnseen"],
    [`phase' = "Asking" /\\ op' = "creating"`, `phase' = phase /\\ op' = "creating"`],
  ),
  control(
    "Take a new key while the old one may still have a machine",
    ["NothingCostsUnseen"],
    [`phase \\in {"None", "Failed"}`, `phase \\in {"None", "Failed", "Asking"}`],
  ),
  control(
    "Use the machine before its good answer is saved",
    ["UsedOnlyAfterSaved"],
    [
      `Use == /\\ op = "readying" /\\ vm[n] > 0 /\\ own`,
      `Use == /\\ vm[n] > 0 /\\ (op = "answered" \\/ (op = "readying" /\\ own))`,
    ],
  ),
  control(
    "Sweep away a used machine because it was refused",
    ["WorkGoesOnlyWhenAsked"],
    [
      `Sweep(k) == /\\ vm[k] > 0 /\\ k \\in retired`,
      `Sweep(k) == /\\ vm[k] > 0 /\\ (k \\in retired \\/ (k = n /\\ phase = "Refused"))`,
    ],
  ),
  control(
    "Take an extra machine for the box's own",
    ["SameMachine"],
    [
      `Use == /\\ op = "readying" /\\ vm[n] > 0 /\\ own`,
      `Use == /\\ op = "readying" /\\ vm[n] > 0`,
    ],
  ),
  control(
    "Believe another account that has no such machine",
    ["GoneIsTrue"],
    [
      `SaveRemoved == /\\ op = "removing" /\\ n \\in retired /\\ vm[n] = 0`,
      `SaveRemoved == /\\ op = "removing" /\\ n \\in retired`,
    ],
  ),
  control(
    "Give up the key before Removing is saved",
    ["GivenUpIsSaidFirst"],
    [
      `Retire == /\\ op = "removing"`,
      `Retire == /\\ (op = "removing" \\/ (op = "idle" /\\ phase = "Ready"))`,
    ],
  ),
  control(
    "Say it is removed without giving up its key",
    ["NothingCostsUnseen"],
    [
      `SaveRemoved == /\\ op = "removing" /\\ n \\in retired`,
      `SaveRemoved == /\\ op = "removing"`,
    ],
  ),
  control(
    "Sweep every machine that no box names",
    ["OthersUntouched"],
    [
      `Sweep(k) == /\\ vm[k] > 0 /\\ k \\in retired`,
      `Sweep(k) == /\\ vm[k] > 0 /\\ (k \\in retired \\/ k = Stranger)`,
    ],
  ),
  control(
    "Sweep only the keys that boxes name now",
    ["GivenUpIsSwept"],
    [`Sweep(k) == /\\ vm[k] > 0`, `Sweep(k) == /\\ k = n /\\ vm[k] > 0`],
  ),
  control(
    "Never sweep the account",
    ["GivenUpIsSwept"],
    [`         \\/ (\\E k \\in Machines : Sweep(k))\n`, ``],
  ),
  control(
    "Keep quiet about a second machine under a box's key",
    ["ExtraIsTold"],
    [`\\/ SaveRemoved \\/ Tell`, `\\/ SaveRemoved`],
  ),
  control(
    "Leave a box at Removing after a restart",
    ["RemovingGoesOn"],
    [`\\/ Resume \\/ Retire \\/ Delete`, `\\/ Retire \\/ Delete`],
  ),
  control(
    "Never save that the machine is gone",
    ["RemovingGoesOn"],
    [`\\/ Delete \\/ SaveRemoved \\/ Tell`, `\\/ Delete \\/ Tell`],
  ),
]
