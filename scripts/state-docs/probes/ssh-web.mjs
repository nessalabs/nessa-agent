// Negative controls for the SSH forward the desktop host owns (SshForward.tla)
// and the gateway's one-time browser login code (BrowserLoginClaim.tla).
// Each mutation removes one guard the design relies on; the harness checks
// that the named rule breaks.
const forward = "desktop-ssh-forward"

export const probes = [
  {
    document: forward,
    name: "Apply a late ready from an older forward",
    expectedRules: ["UpIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ IF g = gen /\\ phase = "Starting"\n     THEN phase' = "Up"`,
        `  /\\ IF phase = "Starting"\n     THEN phase' = "Up"`,
      ),
  },
  {
    document: forward,
    name: "Arm the backoff when a start times out, without waiting for its exit",
    expectedRules: ["OneLive"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ phase = "Starting" /\\ phase' = "Lost"\n  /\\ UNCHANGED <<gen, upPort, timer,`,
        `  /\\ phase = "Starting" /\\ phase' = "Lost" /\\ timer' = TRUE\n  /\\ UNCHANGED <<gen, upPort,`,
      ),
  },
  {
    document: forward,
    name: "Leave the backoff timer armed when the gateway is removed",
    expectedRules: ["RemovedStaysDown"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ upPort' = 0 /\\ timer' = FALSE /\\ removed' = TRUE`,
        `  /\\ upPort' = 0 /\\ timer' = timer /\\ removed' = TRUE`,
      ),
  },
  {
    document: forward,
    name: "Retry the entry's last URL instead of asking the owner",
    expectedRules: ["HandedIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ entry = "Waiting" /\\ phase = "Up"\n  /\\ entry' = "Connecting" /\\ via' = upPort`,
        `  /\\ entry = "Waiting" /\\ (phase = "Up" \\/ via # 0)\n  /\\ entry' = "Connecting" /\\ via' = IF phase = "Up" THEN upPort ELSE via`,
      ),
  },
  {
    document: forward,
    name: "Send the credential over plain ws through the forward",
    expectedRules: ["CredentialStaysHome"],
    mutate: (spec) => spec.replace(`UsesTls == TRUE`, `UsesTls == FALSE`),
  },
  {
    document: forward,
    name: "Back off and retry a forward that needed interactive auth",
    expectedRules: ["NoRetryWhileStopped"],
    mutate: (spec) =>
      spec.replace(
        `           THEN phase' = "NeedsAuth" /\\ timer' = FALSE /\\ upPort' = 0 /\\ UNCHANGED fails`,
        `           THEN phase' = "Backoff" /\\ timer' = TRUE /\\ upPort' = 0 /\\ UNCHANGED fails`,
      ),
  },
  {
    document: forward,
    name: "Never stop after repeated fast failures",
    expectedRules: ["NoRetryWhileStopped"],
    mutate: (spec) =>
      spec.replace(`           ELSE IF current /\\ fails + 1 >= K\n`, `           ELSE IF FALSE\n`),
  },
  {
    document: forward,
    name: "Call a key that does not match at the owner's current URL a wrong gateway",
    expectedRules: ["RefusalIsReal"],
    mutate: (spec) =>
      spec.replace(
        `             [] at = "relay" -> entry' = "Waiting"`,
        `             [] at = "relay" -> entry' = IF phase = "Up" /\\ upPort = via THEN "WrongGateway" ELSE "Waiting"`,
      ),
  },
]

const claim = "host-startup-browser-login-claim"

probes.push(
  {
    document: claim,
    name: "Accept a cookie on a reused port without finding it in this gateway's store",
    expectedRules: ["SessionStaysWithGateway"],
    mutate: (spec) => spec.replace(`InStore == atPort = "A"`, `InStore == TRUE`),
  },
  {
    document: claim,
    name: "Check only that the Origin starts with a loopback http prefix",
    expectedRules: ["RefusedOriginKeepsCode", "OriginExactEverywhere"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ (route = "static" \\/ origin = "http://" \\o host)`,
        `  /\\ (route = "static" \\/ (Len(origin) >= 17 /\\ SubSeq(origin, 1, 17) = "http://127.0.0.1:"))`,
      ),
  },
  {
    document: claim,
    name: "Require an exact Origin on static GETs too",
    expectedRules: ["PageLoads"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ (route = "static" \\/ origin = "http://" \\o host)`,
        `  /\\ origin = "http://" \\o host`,
      ),
  },
  {
    document: claim,
    name: "Mint the browser credential with the code instead of at claim",
    expectedRules: ["UnclaimedLeavesNoCredential"],
    mutate: (spec) =>
      spec.replace(
        `Init == /\\ now = 0 /\\ code = "unused" /\\ cred = "none" /\\ atPort = "A"`,
        `Init == /\\ now = 0 /\\ code = "unused" /\\ cred = "live" /\\ atPort = "A"`,
      ),
  },
  {
    document: claim,
    name: "Read the code, then mark it consumed in a later step",
    expectedRules: ["OneSessionPerCode"],
    mutate: (spec) =>
      spec.replace(
        `     THEN /\\ code' = "consumed" /\\ req' = [req EXCEPT ![c] = "consumed"]`,
        `     THEN /\\ code' = IF \\E d \\in Claims: d # c /\\ req[d] = "admitted" THEN code ELSE "consumed"\n          /\\ req' = [req EXCEPT ![c] = "consumed"]`,
      ),
  },
  {
    document: claim,
    name: "Take the code without checking its expiry",
    expectedRules: ["ExpiredYieldsNothing"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ IF code = "unused" /\\ now < Expiry /\\ atPort = "A"`,
        `  /\\ IF code = "unused" /\\ atPort = "A"`,
      ),
  },
  {
    document: claim,
    name: "Accept a session because its row exists, without verifying the credential",
    expectedRules: ["RevokedNeverServes"],
    mutate: (spec) =>
      spec.replace(`VerifiesCredential == TRUE`, `VerifiesCredential == FALSE`),
  },
)
