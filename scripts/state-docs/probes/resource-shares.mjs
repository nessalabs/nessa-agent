const shares = "auth-resource-shares"
const credential = "auth-shared-use-credential"

const access = ["NoAccessAfterShareEnds"]

export const probes = [
  {
    document: shares,
    name: "Reuse the turn's start decision for later tool calls",
    expectedRules: access,
    mutate: (spec) => spec.replace(`  /\\ IF Decide("drive")\n`, `  /\\ IF TRUE\n`),
  },
  {
    document: shares,
    name: "Ignore the share's end time",
    expectedRules: [...access, "RoleRespected"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Covers(s.role, want)\n  /\\ ~s.past\n`,
        `  /\\ Covers(s.role, want)\n`,
      ),
  },
  {
    document: shares,
    name: "Decide a team share without checking the person is in the team",
    expectedRules: [...access, "RoleRespected"],
    mutate: (spec) =>
      spec.replace(
        `Decide(want) == Asks(shareB, TRUE, want) \\/ Asks(shareG, bInG /\\ gLive, want)`,
        `Decide(want) == Asks(shareB, TRUE, want) \\/ Asks(shareG, gLive, want)`,
      ),
  },
  {
    document: shares,
    name: "Write a note after letting the guard go",
    expectedRules: access,
    mutate: (spec) =>
      spec.replace(
        `  /\\ guard' = TRUE /\\ noting' = TRUE\n`,
        `  /\\ guard' = FALSE /\\ noting' = TRUE\n`,
      ),
  },
  {
    document: shares,
    name: "Send a read without asking again",
    expectedRules: access,
    mutate: (spec) =>
      spec.replace(`Read ==\n  /\\ Decide("read")\n`, `Read ==\n  /\\ TRUE\n`),
  },
  {
    document: shares,
    name: "Let a read share start a turn",
    expectedRules: ["RoleRespected"],
    mutate: (spec) =>
      spec.replace(
        `/\\ turn = "off" /\\ Decide("drive")`,
        `/\\ turn = "off" /\\ Decide("read")`,
      ),
  },
  {
    document: shares,
    name: "Let someone a share reaches share it on",
    expectedRules: ["SharedByOwner"],
    mutate: (spec) =>
      spec.replace(
        `MayShare(x) == x = "a" /\\ aIn`,
        `MayShare(x) == (x = "a" /\\ aIn) \\/ (x = "b" /\\ Truth("read"))`,
      ),
  },
  {
    document: shares,
    name: "Let someone who left the owner keep sharing",
    expectedRules: ["SharedByOwner"],
    mutate: (spec) =>
      spec.replace(`MayShare(x) == x = "a" /\\ aIn`, `MayShare(x) == x = "a"`),
  },
  {
    document: shares,
    name: "Delete a team the grant store still names",
    expectedRules: ["NoShareToDeletedTeam"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ Registry /\\ gLive /\\ ~shareG.on\n`,
        `  /\\ Registry /\\ gLive\n`,
      ),
  },
  {
    document: shares,
    name: "Delete a team while a share to it is held",
    expectedRules: ["NoShareToDeletedTeam"],
    mutate: (spec) =>
      spec.replace(`Registry == gHold = NoShare /\\ ~guard`, `Registry == ~guard`),
  },
  {
    document: shares,
    name: "Revoke between a call's check and its start",
    expectedRules: access,
    mutate: (spec) =>
      spec.replace(
        `  /\\ ~guard /\\ MayShare(x) /\\ shareB.on /\\ shareB' = NoShare\n`,
        `  /\\ MayShare(x) /\\ shareB.on /\\ shareB' = NoShare\n`,
      ),
  },
  {
    document: shares,
    name: "Change a member between a call's check and its start",
    expectedRules: access,
    mutate: (spec) =>
      spec.replace(
        `Registry == gHold = NoShare /\\ ~guard`,
        `Registry == gHold = NoShare`,
      ),
  },
  {
    document: shares,
    name: "Send a shared turn's question to the owner",
    expectedRules: ["AskToInitiator"],
    mutate: (spec) => spec.replace(`AskTarget == initiator`, `AskTarget == "a"`),
  },
  {
    document: shares,
    name: "Take the sharee's answer without asking again",
    expectedRules: access,
    mutate: (spec) =>
      spec.replace(`  /\\ asked = "b"\n  /\\ Decide("drive")\n`, `  /\\ asked = "b"\n`),
  },
  {
    document: credential,
    name: "Let a use share drive a chat whose agent runs on its owner's subscription",
    expectedRules: ["RoleRespected"],
    mutate: (spec) => spec.replace(`Decide == shared /\\ KeyNow`, `Decide == shared`),
  },
  {
    document: credential,
    name: "Ask about the stored credential instead of what the running agent started with",
    expectedRules: ["RoleRespected"],
    mutate: (spec) =>
      spec.replace(`Decide == shared /\\ KeyNow`, `Decide == shared /\\ stored`),
  },
]
