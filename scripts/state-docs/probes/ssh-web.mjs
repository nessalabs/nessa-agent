const forward = "desktop-ssh-forward"

export const probes = [
  {
    document: forward,
    name: "Unbind the listener while the master is down, as a forward owned by ssh does",
    expectedRules: ["PortHeld", "CredentialStaysHome"],
    mutate: (spec) =>
      spec.replace(`ListenerFollowsMaster == FALSE`, `ListenerFollowsMaster == TRUE`),
  },
  {
    document: forward,
    name: "Forward to the gateway's TCP port on the host, which another user can bind while the gateway is down",
    expectedRules: ["CredentialStaysHome"],
    mutate: (spec) => spec.replace(`Target == "unix"`, `Target == "tcp"`),
  },
  {
    document: forward,
    name: "Apply a late ready from an older master",
    expectedRules: ["UpIsCurrent"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ IF g = gen /\\ phase = "Starting"\n     THEN /\\ phase' = "Up"`,
        `  /\\ IF phase = "Starting"\n     THEN /\\ phase' = "Up"`,
      ),
  },
  {
    document: forward,
    name: "Arm the backoff when a start times out, without waiting for its exit",
    expectedRules: ["OneMaster"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ phase = "Starting" /\\ phase' = "Lost"\n  /\\ UNCHANGED <<gen, timer, fails,`,
        `  /\\ phase = "Starting" /\\ phase' = "Lost" /\\ timer' = TRUE\n  /\\ UNCHANGED <<gen, fails,`,
      ),
  },
  {
    document: forward,
    name: "Keep the listener bound after Remove",
    expectedRules: ["RemoveEndsAll"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ bound' = FALSE\n  /\\ Close(Conns)\n  /\\ UNCHANGED <<gen,`,
        `  /\\ Close(Conns)\n  /\\ UNCHANGED <<bound, gen,`,
      ),
  },
  {
    document: forward,
    name: "Back off and retry a master that needed interactive auth",
    expectedRules: ["NoRetryWhileStopped"],
    mutate: (spec) =>
      spec.replace(
        `           THEN phase' = "NeedsAuth" /\\ timer' = FALSE /\\ UNCHANGED fails`,
        `           THEN phase' = "Backoff" /\\ timer' = TRUE /\\ UNCHANGED fails`,
      ),
  },
  {
    document: forward,
    name: "Never stop after repeated fast failures",
    expectedRules: ["NoRetryWhileStopped"],
    mutate: (spec) =>
      spec.replace(
        `           ELSE IF current /\\ fails + 1 >= K\n`,
        `           ELSE IF FALSE\n`,
      ),
  },
  {
    document: forward,
    name: "Connect again after authRefused or wrong_gateway",
    expectedRules: ["RefusalHolds"],
    mutate: (spec) =>
      spec.replace(
        `  /\\ conn[c] = "idle" /\\ ~removed /\\ refusal = "none"`,
        `  /\\ conn[c] = "idle" /\\ ~removed`,
      ),
  },
  {
    document: forward,
    name: "Read the id before the credential, so a reinstalled host reads as wrong_gateway",
    expectedRules: ["RefusalIsReal"],
    mutate: (spec) =>
      spec.replace(
        `              THEN {CASE hostGw = "fresh" -> "authRefused"`,
        `              THEN {CASE hostGw = "fresh" -> "wrong_gateway"`,
      ),
  },
  {
    document: forward,
    name: "Witness: a reinstalled host reaches authRefused (rule replaced by its negation)",
    expectedRules: ["RefusalIsReal"],
    mutate: (spec) =>
      spec.replace(
        `RefusalIsReal == /\\ refusal = "authRefused" => hostGw = "fresh"`,
        `RefusalIsReal == /\\ refusal # "authRefused"`,
      ),
  },
  {
    document: forward,
    name: "Witness: a gateway with another id reaches wrong_gateway (rule replaced by its negation)",
    expectedRules: ["RefusalIsReal"],
    mutate: (spec) =>
      spec.replace(
        `                 /\\ refusal = "wrong_gateway" => hostGw = "copied"`,
        `                 /\\ refusal # "wrong_gateway"`,
      ),
  },
  {
    document: forward,
    name: "Give the app's and the CLI's masters the same local socket name",
    expectedRules: ["UpMeansReachable"],
    mutate: (spec) => spec.replace(`SameName == FALSE`, `SameName == TRUE`),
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
        `                          \\/ LoopbackHost(host) /\\ origin = "http://" \\o host`,
        `                          \\/ LoopbackOrigin(origin)`,
      ),
  },
  {
    document: claim,
    name: "Require an exact Origin on static GETs too",
    expectedRules: ["PageLoads"],
    mutate: (spec) =>
      spec.replace(
        `  CASE kind = "static" -> LoopbackHost(host)`,
        `  CASE kind = "static" -> LoopbackHost(host) /\\ origin = "http://" \\o host`,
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
  {
    document: claim,
    name: "Apply the exact cookie rule to bearer /connection as well",
    expectedRules: ["ClientsConnect"],
    mutate: (spec) =>
      spec.replace(
        `    [] kind = "bearer" -> origin \\in {"none", "tauri://localhost"} \\/ LoopbackOrigin(origin)`,
        `    [] kind = "bearer" -> LoopbackHost(host) /\\ origin = "http://" \\o host`,
      ),
  },
  {
    document: claim,
    name: "Let an https Origin through from any host",
    expectedRules: ["RefusedOriginKeepsCode", "OriginExactEverywhere"],
    mutate: (spec) =>
      spec.replace(
        `    [] kind = "cookie" -> \\/ origin = "https://" \\o host`,
        `    [] kind = "cookie" -> \\/ (Len(origin) >= 8 /\\ SubSeq(origin, 1, 8) = "https://")`,
      ),
  },
)

const windowCredential = "host-startup-browser-window-credential"

probes.push(
  {
    document: windowCredential,
    name: "Claim a waiting code without checking its minter is still live",
    expectedRules: ["ClaimNeedsLiveMinter"],
    mutate: (spec) =>
      spec.replace(`ClaimChecksMinter == TRUE`, `ClaimChecksMinter == FALSE`),
  },
  {
    document: windowCredential,
    name: "Issue the window on a path that rotates the principal it joins",
    expectedRules: ["WindowNeverEndsOperator"],
    mutate: (spec) => spec.replace(`WindowRotates == FALSE`, `WindowRotates == TRUE`),
  },
  {
    document: windowCredential,
    name: "Always issue the window to the panel, also on a host with no panel",
    expectedRules: ["SameChatsAsDesktop"],
    mutate: (spec) =>
      spec.replace(
        `WindowPrincipal(catalogue) == catalogue`,
        `WindowPrincipal(catalogue) == "panel"`,
      ),
  },
  {
    document: windowCredential,
    name: "Leave windows live when the operator provisions the panel or recovers the owner",
    expectedRules: ["SameChatsAsDesktop", "OfflineIssueEndsWindows"],
    mutate: (spec) =>
      spec.replace(`OfflineEndsWindows == TRUE`, `OfflineEndsWindows == FALSE`),
  },
)
