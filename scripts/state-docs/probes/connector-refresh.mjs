const replaceOnce = (spec, from, to) =>
  spec.split(from).length === 2 ? spec.replace(from, to) : spec

const scoped = (spec, from, to, scope) =>
  replaceOnce(
    replaceOnce(spec, from, to),
    "\nControlScope == TRUE",
    `\nControlScope == ${scope}`,
  )

export const probes = [
  {
    document: "gateway-connector-refresh",
    name: "Keep the single flight in memory only: nothing is persisted before the POST",
    expectedRules: ["NoRefreshReuse", "ReadyRowIsLive"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nClaimBeforePost == TRUE",
        "\nClaimBeforePost == FALSE",
        'scenario = "refresh"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Keep the single flight in memory only, with ReadyRowIsLive set aside: the POST log alone catches the reuse",
    expectedRules: ["NoRefreshReuse"],
    mutate: (spec) =>
      scoped(
        replaceOnce(
          spec,
          "\nReadyRowIsLive ==\n",
          "\nReadyRowIsLive == TRUE\nReadyRowIsLiveAsDesigned ==\n",
        ),
        "\nClaimBeforePost == TRUE",
        "\nClaimBeforePost == FALSE",
        'scenario = "refresh"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Claim with a blind write on a store with no fence",
    expectedRules: ["NoRefreshReuse"],
    mutate: (spec) =>
      scoped(
        replaceOnce(spec, "\nCasClaim == TRUE", "\nCasClaim == FALSE"),
        "\nStoreFence == TRUE",
        "\nStoreFence == FALSE",
        'scenario = "refresh"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Re-send the refresh token of a claim a deposed leader made",
    expectedRules: ["NoRefreshReuse"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nStaleClaimToConsent == TRUE",
        "\nStaleClaimToConsent == FALSE",
        'scenario = "refresh"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Exchange a code without the attempt's PKCE verifier (the adversary redeems a stolen code of another deployment's admin in its own session)",
    expectedRules: ["ConsentByOwnAdmin"],
    mutate: (spec) =>
      scoped(spec, "\nPkce == TRUE", "\nPkce == FALSE", 'scenario = "consent"'),
  },
  {
    document: "gateway-connector-refresh",
    name: "Complete an attempt in any browser session, not only the one that started it (account injection)",
    expectedRules: ["ConsentByOwnAdmin"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nSessionBound == TRUE",
        "\nSessionBound == FALSE",
        'scenario = "consent"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Witness: the adversary consents with its own account on a leaked consent URL",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        "\nWitness == NoInjectedCode",
        'scenario = "consent"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Complete a superseded consent attempt",
    expectedRules: ["LatestAttemptOnly"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nLatestOnly == TRUE",
        "\nLatestOnly == FALSE",
        'scenario = "consent"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Store the token as soon as the callback completes, with no confirmation of the shown account (login CSRF)",
    expectedRules: ["ConsentByOwnAdmin"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nConfirmStep == TRUE",
        "\nConfirmStep == FALSE",
        'scenario = "consent"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Witness: the admin's own browser presents an injected code, which waits for a confirmation it never gets",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        "\nWitness == NoForeignPending",
        'scenario = "consent"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Keep the attempt open after a callback from another session (consent lure)",
    expectedRules: ["ConsentByOwnAdmin"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nOneDelivery == TRUE",
        "\nOneDelivery == FALSE",
        'scenario = "consent"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Witness: the victim admin's browser delivers a code for its own account on the adversary's attempt",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        "\nWitness == NoLuredCode",
        'scenario = "consent"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Witness: the new leader completes a refresh at epoch 2",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        "\nWitness == NoRefreshAtEpoch2",
        'scenario = "refresh"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Witness: a zombie's refresh ends in a consent request",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        "\nWitness == NoConsentFallback",
        'scenario = "refresh"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Witness: two rotations in a row",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        "\nWitness == NoSecondRotation",
        'scenario = "refresh"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Witness: a consent completes",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        "\nWitness == NoPublished",
        'scenario = "consent"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Revoke dropped tokens with a POST held in memory, so a crash before it succeeds leaves them live",
    expectedRules: ["NothingDroppedStaysLive"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nDurableQueue == TRUE",
        "\nDurableQueue == FALSE",
        'scenario = "lifecycle"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Keep exchanged tokens only in the attempt's memory until confirm, so a crash leaves them live",
    expectedRules: ["NothingDroppedStaysLive"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nParkIssued == TRUE",
        "\nParkIssued == FALSE",
        'scenario = "lifecycle"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Remove a connector without retiring its attempt and row",
    expectedRules: ["RemovedHoldsNothing"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nRetireOnRemove == TRUE",
        "\nRetireOnRemove == FALSE",
        'scenario = "lifecycle"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Witness: a second consent replaces the first token",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        "\nWitness == NoReplacedToken",
        'scenario = "lifecycle"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Witness: a removal of a connector that held a token completes",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        "\nWitness == NoRemovalDone",
        'scenario = "lifecycle"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Witness: a queued token is revoked at the provider",
    expectedRules: ["Witness"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nWitness == TRUE",
        "\nWitness == NoProviderRevocation",
        'scenario = "lifecycle"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Let the sweep revoke a queued token the row holds (a write whose answer was lost)",
    expectedRules: ["HeldIsLive"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nSweepChecksRow == TRUE",
        "\nSweepChecksRow == FALSE",
        'scenario = "lifecycle"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Let parking a token again clear the claim of its revocation in flight, so a new sign-in stores a token the provider is revoking",
    expectedRules: ["HeldIsLive"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nParkKeepsClaim == TRUE",
        "\nParkKeepsClaim == FALSE",
        'scenario = "claims" /\\ retry = 0 /\\ issued <= 1',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Answer a repeated revoke by retiring whatever the row holds now",
    expectedRules: ["RetryKeepsLaterSignIn"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nRetryDeduped == TRUE",
        "\nRetryDeduped == FALSE",
        'scenario = "claims"',
      ),
  },
  {
    document: "gateway-connector-refresh",
    name: "Keep no record of a revoke that found nothing to retire, so its repeat retires a later sign-in",
    expectedRules: ["RetryKeepsLaterSignIn"],
    mutate: (spec) =>
      scoped(
        spec,
        "\nNoopRemembered == TRUE",
        "\nNoopRemembered == FALSE",
        'scenario = "claims"',
      ),
  },
]
