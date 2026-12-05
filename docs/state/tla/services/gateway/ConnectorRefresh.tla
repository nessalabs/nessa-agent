---- MODULE ConnectorRefresh ---------------------------------------------------
\* A team- or org-owned connector's token in the SecretStore row of one org
\* deployment (plan rev 4, contracts 2, 3, 13, 18). Two scenarios share the
\* module; a behaviour stays in the one chosen at Init.
\*
\* "refresh": one connector whose authorization server rotates refresh
\* tokens and revokes the whole token family when a used refresh token is
\* presented again (OAuth 2.1 reuse detection). One leader change can happen
\* (epoch 1 -> 2) and the deposed leader keeps running as a zombie until it
\* next touches a fenced store. Each leader runs at most one refresh flight
\* at a time (the in-process single flight); the SecretStore row is the one
\* authority on which generation is current and whether a refresh has been
\* dispatched. The provider effect log `posts` keeps every refresh token
\* presented to the authorization server, one entry per POST (tagged with its
\* position, so a second POST of the same token by the same leader is a new
\* entry).
\*
\* "consent": one central callback host serves two org deployments d1 and d2.
\* The admin of each deployment starts consent attempts on it; the admin of
\* d2 (a2) is also the adversary against d1. Threat model: every state and
\* every consent URL leaks (they are in URLs), so the adversary (1) may
\* consent with its OWN account on d1's leaked consent URL, which carries
\* d1's state and d1's PKCE challenge (account injection), and (2) may make
\* ANY browser, the victim admin's included, present any code it has seen
\* with any state (login CSRF: a link or an image the admin's browser loads).
\* The state is (deployment, a random attempt nonce); the central host routes
\* by the deployment it names, and that deployment's leader completes only a
\* nonce of its own live attempt, so a state is not signed (a forged
\* deployment field reaches a leader that does not know the nonce). A
\* callback completes an attempt only in the browser session that started it
\* and only into a pending result; the completion page shows the consented
\* account and the session's person confirms it, which an honest admin does
\* only for an account they control (the adversary confirms anything in its
\* own session). The adversary may also lure the victim admin's browser onto
\* the adversary's own consent URL; a provider that does not force a consent
\* prompt then issues a code for the victim's account, which the victim's
\* browser delivers and which leaks after that delivery (consent lure). The
\* effect log `published` keeps every token a deployment stored, with the
\* account that consented to its code.
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS None, MaxPosts, Scenarios

\* Design choices. Each is a definition, not a constant, so a negative
\* control is one edit of this block (scripts/state-docs/probes).
ClaimBeforePost == TRUE      \* FALSE: single flight only in memory; nothing is persisted before the POST
CasClaim == TRUE             \* FALSE: the claim is a blind write, not a compare-and-set on the row revision
StaleClaimToConsent == TRUE  \* FALSE: a new leader re-sends the refresh token of a claim it did not make
StoreFence == TRUE           \* the SecretStore refuses a write below its fence
Pkce == TRUE                 \* the leader keeps each attempt's verifier; the code must match it
LatestOnly == TRUE           \* only the latest attempt of a connector may complete
SessionBound == TRUE         \* an attempt completes only in the browser session that started it
ConfirmStep == TRUE          \* a completed callback is pending until the session's person confirms the shown account
OneDelivery == TRUE          \* the first callback carrying an attempt's nonce ends the attempt, whatever its session
OwnedSteps == TRUE           \* FALSE: a step holding a token runs on the caller's request, which can be dropped mid-step
RetireOnRemove == TRUE       \* FALSE: removing a connector leaves its row and its open attempt

Epochs == {1, 2}
Gens == 0..MaxPosts
Deps == {"d1", "d2"}
Attempts == {1, 2}
Admin(d) == IF d = "d1" THEN "a1" ELSE "a2"

VARIABLES
  scenario,
  \* refresh
  epoch,    \* the lease store's epoch
  fence,    \* the SecretStore's fence, raised to the new epoch on acquire
  row,      \* the SecretStore row: [gen, rev, claim, state]
  prov,     \* the authorization server: [cur, revoked]
  pc,       \* [Epochs -> step of that leader's flight]
  lg,       \* [Epochs -> generation the flight read]
  lrev,     \* [Epochs -> row revision the flight read]
  resp,     \* [Epochs -> [k: "none" | "gen" | "refused" | "lost", g: generation]]
  posts,    \* effect log: <<refresh generation presented, leader epoch, position>>
  \* consent
  latest,   \* [Deps -> latest attempt started, 0 for none]
  codes,    \* codes issued, all seen by the adversary: [acct, chal]
  pending,  \* completed callbacks awaiting confirmation: [d, acct, attempt, latestThen, sess]
  ended,    \* attempts a callback has ended: <<d, attempt>>
  published, \* effect log: [d, acct, attempt, latestThen]
  \* lifecycle of one connector's credential
  exists,   \* the connector is in the registry
  removal,  \* "none" | "committed" | "done"
  open,     \* an attempt is open for the connector
  issued,   \* tokens the provider issued so far
  live,     \* tokens the provider still honours
  shown,    \* token held by a shown attempt, or 0
  held,     \* token in the credential row, or 0
  hand,     \* token held by a running step, or 0
  task      \* "idle" | "confirm" | "revoke": the step holding the connector's lock

vars == <<scenario, epoch, fence, row, prov, pc, lg, lrev, resp, posts, latest, codes, pending, ended, published,
          exists, removal, open, issued, live, shown, held, hand, task>>
rvars == <<epoch, fence, row, prov, pc, lg, lrev, resp, posts>>
cvars == <<latest, codes, pending, ended, published>>
lvars == <<exists, removal, open, issued, live, shown, held, hand, task>>

Refresh == scenario = "refresh"
Consent == scenario = "consent"
Lifecycle == scenario = "lifecycle"

TypeOK ==
  /\ epoch \in Epochs /\ fence \in Epochs
  /\ row.gen \in Gens /\ row.state \in {"ready", "consent"}
  /\ Cardinality(posts) <= MaxPosts
  /\ removal \in {"none", "committed", "done"} /\ task \in {"idle", "confirm", "revoke"}
  /\ live \subseteq 1..2 /\ {shown, held, hand} \subseteq 0..2

Init ==
  /\ scenario \in Scenarios
  /\ epoch = 1 /\ fence = 1
  /\ row = [gen |-> 0, rev |-> 0, claim |-> None, state |-> "ready"]
  /\ prov = [cur |-> 0, revoked |-> FALSE]
  /\ pc = [e \in Epochs |-> "idle"]
  /\ lg = [e \in Epochs |-> 0] /\ lrev = [e \in Epochs |-> 0]
  /\ resp = [e \in Epochs |-> [k |-> "none", g |-> 0]]
  /\ posts = {}
  /\ latest = [d \in Deps |-> 0]
  /\ codes = {}
  /\ pending = {}
  /\ ended = {}
  /\ published = {}
  /\ exists = TRUE /\ removal = "none" /\ open = FALSE
  /\ issued = 0 /\ live = {} /\ shown = 0 /\ held = 0 /\ hand = 0 /\ task = "idle"

Active(e) == e = 1 \/ epoch = 2
Fenced(e) == StoreFence => e >= fence

\* ---- refresh ----

\* A flight reads the row. With a persisted claim it starts only on a row no
\* flight has claimed.
Read(e) ==
  /\ Refresh /\ Active(e) /\ pc[e] = "idle" /\ row.state = "ready"
  /\ Cardinality(posts) < MaxPosts
  /\ ClaimBeforePost => row.claim = None
  /\ lg' = [lg EXCEPT ![e] = row.gen] /\ lrev' = [lrev EXCEPT ![e] = row.rev]
  /\ pc' = [pc EXCEPT ![e] = "read"]
  /\ UNCHANGED <<epoch, fence, row, prov, resp, posts>>

\* The flight persists "refresh dispatched for generation g" before the POST.
Claim(e) ==
  /\ Refresh /\ pc[e] = "read"
  /\ IF ~ClaimBeforePost
       THEN /\ pc' = [pc EXCEPT ![e] = "claimed"] /\ UNCHANGED row
       ELSE IF Fenced(e) /\ (CasClaim => (row.rev = lrev[e] /\ row.claim = None))
         THEN /\ row' = [row EXCEPT !.claim = <<e, lg[e]>>, !.rev = @ + 1]
              /\ pc' = [pc EXCEPT ![e] = "claimed"]
         ELSE /\ pc' = [pc EXCEPT ![e] = "idle"] /\ UNCHANGED row
  /\ UNCHANGED <<epoch, fence, prov, lg, lrev, resp, posts>>

\* The new leader finds a claim a lower epoch made. Its flight may still be
\* running: the store-side claim deadline cannot tell a paused zombie from a
\* dead one.
Takeover(e) ==
  /\ Refresh /\ e = epoch /\ pc[e] = "idle" /\ row.state = "ready"
  /\ row.claim # None /\ row.claim[1] < e /\ Fenced(e)
  /\ IF StaleClaimToConsent
       THEN /\ row' = [row EXCEPT !.claim = None, !.state = "consent", !.rev = @ + 1]
            /\ UNCHANGED <<pc, lg>>
       ELSE /\ row' = [row EXCEPT !.claim = <<e, row.claim[2]>>, !.rev = @ + 1]
            /\ lg' = [lg EXCEPT ![e] = row.claim[2]]
            /\ pc' = [pc EXCEPT ![e] = "claimed"]
  /\ Cardinality(posts) < MaxPosts
  /\ UNCHANGED <<epoch, fence, prov, lrev, resp, posts>>

\* The POST of refresh token lg[e]. The server rotates on the current token
\* and revokes the family on a used one. The answer may be lost.
Post(e) ==
  /\ Refresh /\ pc[e] = "claimed" /\ Cardinality(posts) < MaxPosts
  /\ posts' = posts \cup {<<lg[e], e, Cardinality(posts) + 1>>}
  /\ IF lg[e] = prov.cur /\ ~prov.revoked
       THEN /\ prov' = [prov EXCEPT !.cur = @ + 1]
            /\ \E lost \in BOOLEAN :
                 resp' = [resp EXCEPT ![e] = [k |-> IF lost THEN "lost" ELSE "gen", g |-> prov.cur + 1]]
       ELSE /\ prov' = [prov EXCEPT !.revoked = TRUE]
            /\ resp' = [resp EXCEPT ![e] = [k |-> "refused", g |-> 0]]
  /\ pc' = [pc EXCEPT ![e] = "posted"]
  /\ UNCHANGED <<epoch, fence, row, lg, lrev>>

Mine(e) == IF ClaimBeforePost THEN row.claim = <<e, lg[e]>> ELSE row.gen = lg[e]

\* The flight stores the new pair, or marks the connector for consent, in one
\* fenced compare-and-set. A refused write leaves the row as it was.
Publish(e) ==
  /\ Refresh /\ pc[e] = "posted"
  /\ IF Fenced(e) /\ Mine(e)
       THEN row' = IF resp[e].k = "gen"
                     THEN [row EXCEPT !.gen = resp[e].g, !.claim = None, !.rev = @ + 1]
                     ELSE [row EXCEPT !.claim = None, !.state = "consent", !.rev = @ + 1]
       ELSE UNCHANGED row
  /\ pc' = [pc EXCEPT ![e] = "idle"]
  /\ resp' = [resp EXCEPT ![e] = [k |-> "none", g |-> 0]]
  /\ UNCHANGED <<epoch, fence, prov, lg, lrev, posts>>

\* A new leader takes the lease and raises the fence before it reads.
Acquire ==
  /\ Refresh /\ epoch = 1
  /\ epoch' = 2 /\ fence' = 2
  /\ UNCHANGED <<row, prov, pc, lg, lrev, resp, posts>>

\* ---- consent ----

\* The admin of d starts an attempt: a new verifier on the leader, a state
\* naming (d, attempt), and a consent URL. The admin consents at once; the
\* code reaches the adversary too (everything in a URL leaks).
Start(d) ==
  /\ Consent /\ latest[d] < 2
  /\ latest' = [latest EXCEPT ![d] = @ + 1]
  /\ codes' = codes \cup {[acct |-> Admin(d), chal |-> <<d, latest[d] + 1>>]}
  /\ UNCHANGED <<pending, ended, published>>

\* Account injection: the adversary opens d's leaked consent URL and consents
\* with its own account. The code carries d's challenge for that attempt.
Inject(d) ==
  /\ Consent /\ latest[d] >= 1 /\ Admin(d) # "a2"
  /\ codes' = codes \cup {[acct |-> "a2", chal |-> <<d, latest[d]>>]}
  /\ UNCHANGED <<latest, pending, ended, published>>

\* d's leader knows attempt s and no callback has ended it.
Live(s) == s[2] >= 1 /\ s[2] <= latest[s[1]] /\ s \notin ended

\* What d's leader does with a callback for its live attempt s carrying code
\* c from the browser session of `sess`. Under OneDelivery the callback ends
\* the attempt whether or not it is accepted; an accepted one becomes a
\* pending result (or, with no confirm step, a stored token).
Arrive(c, s, sess) ==
  /\ ended' = IF OneDelivery THEN ended \cup {s} ELSE ended
  /\ LET r == [d |-> s[1], acct |-> c.acct, attempt |-> s[2], latestThen |-> latest[s[1]]]
         accepted ==
           /\ LatestOnly => s[2] = latest[s[1]]
           /\ SessionBound => sess = Admin(s[1])
           /\ Pkce => c.chal = s IN
       IF ~accepted THEN UNCHANGED <<pending, published>>
       ELSE IF ConfirmStep
         THEN /\ pending' = pending \cup {r @@ [sess |-> sess]}
              /\ UNCHANGED published
         ELSE /\ published' = published \cup {r}
              /\ UNCHANGED pending

\* A callback reaches the central host with state s = <<d, attempt>> and
\* code c, from the browser session of `sess`, which may be any person's
\* (login CSRF delivers any leaked code to any browser). The host routes to
\* d; d's leader knows only its own live attempts.
Callback(c, s, sess) ==
  /\ Consent /\ Live(s) /\ Cardinality(published) + Cardinality(pending) < 1
  /\ Arrive(c, s, sess)
  /\ UNCHANGED <<latest, codes>>

\* Consent lure: the adversary makes the victim admin a1's browser load the
\* adversary deployment's consent URL. The provider issues a code for a1's
\* account on that attempt's challenge without a prompt, and a1's browser
\* delivers it to the callback host in a1's session. The code leaks after
\* that delivery.
Lure(d) ==
  /\ Consent /\ Admin(d) = "a2" /\ latest[d] >= 1
  /\ Cardinality(published) + Cardinality(pending) < 1
  /\ LET s == <<d, latest[d]>>
         c == [acct |-> "a1", chal |-> s] IN
       /\ c \notin codes
       /\ codes' = codes \cup {c}
       /\ IF Live(s) THEN Arrive(c, s, "a1") ELSE UNCHANGED <<ended, pending, published>>
  /\ UNCHANGED latest

\* The completion page shows p.acct to the person of the session that holds
\* the pending result. An honest admin confirms only an account they
\* control; the adversary a2 confirms whatever its own session holds (a
\* stolen code of a1 redeemed into d2 is code theft, which PKCE stops).
Confirm(p) ==
  /\ Consent /\ p \in pending /\ (p.acct = p.sess \/ p.sess = "a2")
  /\ pending' = pending \ {p}
  /\ published' = published \cup
       {[d |-> p.d, acct |-> p.acct, attempt |-> p.attempt, latestThen |-> p.latestThen]}
  /\ UNCHANGED <<latest, codes, ended>>

\* ---- lifecycle ----

\* authorize starts an attempt only on a connector the registry holds and no
\* removal has retired (the retire ticket).
Begin ==
  /\ Lifecycle /\ exists /\ ~open
  /\ open' = TRUE
  /\ UNCHANGED <<exists, removal, issued, live, shown, held, hand, task>>

\* The code exchange: the provider issues a live token into the attempt.
Issue ==
  /\ Lifecycle /\ open /\ shown = 0 /\ issued < 2
  /\ issued' = issued + 1 /\ shown' = issued + 1 /\ live' = live \cup {issued + 1}
  /\ open' = FALSE
  /\ UNCHANGED <<exists, removal, held, hand, task>>

\* Confirm takes the attempt's token under the connector's lock.
ConfirmTake ==
  /\ Lifecycle /\ task = "idle" /\ shown # 0
  /\ hand' = shown /\ shown' = 0 /\ task' = "confirm"
  /\ UNCHANGED <<exists, removal, open, issued, live, held>>

\* Confirm stores the token, revoking the one it replaces, or revokes its own
\* token when the store refuses.
ConfirmStore ==
  /\ Lifecycle /\ task = "confirm"
  /\ \/ /\ held' = hand /\ live' = live \ {held}
     \/ /\ UNCHANGED held /\ live' = live \ {hand}
  /\ hand' = 0 /\ task' = "idle"
  /\ UNCHANGED <<exists, removal, open, issued, shown>>

\* Revoke retires the row under the lock, then tells the provider.
Retire ==
  /\ Lifecycle /\ task = "idle" /\ held # 0
  /\ hand' = held /\ held' = 0 /\ task' = "revoke"
  /\ UNCHANGED <<exists, removal, open, issued, live, shown>>

RevokeRemote ==
  /\ Lifecycle /\ task = "revoke"
  /\ live' = live \ {hand} /\ hand' = 0 /\ task' = "idle"
  /\ UNCHANGED <<exists, removal, open, issued, shown, held>>

\* Without owned steps the caller can go away mid-step and the token in hand
\* is lost while the provider still honours it.
Abort ==
  /\ Lifecycle /\ ~OwnedSteps /\ task # "idle"
  /\ hand' = 0 /\ task' = "idle"
  /\ UNCHANGED <<exists, removal, open, issued, live, shown, held>>

\* The registry removes the connector. Retiring forgets the open attempt and
\* revokes a shown token; the row is retired after the commit, under the lock.
RemoveCommit ==
  /\ Lifecycle /\ removal = "none"
  /\ exists' = FALSE
  /\ IF RetireOnRemove
       THEN /\ removal' = "committed" /\ open' = FALSE /\ shown' = 0
            /\ live' = live \ {shown}
       ELSE /\ removal' = "done" /\ UNCHANGED <<open, shown, live>>
  /\ UNCHANGED <<issued, held, hand, task>>

RetireAfterRemove ==
  /\ Lifecycle /\ removal = "committed" /\ task = "idle"
  /\ IF held # 0
       THEN /\ hand' = held /\ held' = 0 /\ task' = "revoke" /\ UNCHANGED removal
       ELSE /\ removal' = "done" /\ UNCHANGED <<hand, held, task>>
  /\ UNCHANGED <<exists, open, issued, live, shown>>

LifecycleStep ==
  \/ Begin \/ Issue \/ ConfirmTake \/ ConfirmStore \/ Retire \/ RevokeRemote \/ Abort
  \/ RemoveCommit \/ RetireAfterRemove

RefreshStep ==
  \/ \E e \in Epochs : Read(e) \/ Claim(e) \/ Takeover(e) \/ Post(e) \/ Publish(e)
  \/ Acquire

ConsentStep ==
  \/ \E d \in Deps : Start(d) \/ Inject(d) \/ Lure(d)
  \/ \E c \in codes, d \in Deps, n \in Attempts, w \in {"a1", "a2"} :
       Callback(c, <<d, n>>, w)
  \/ \E p \in pending : Confirm(p)

NextStep ==
  \/ (RefreshStep /\ UNCHANGED <<cvars, lvars>>)
  \/ (ConsentStep /\ UNCHANGED <<rvars, lvars>>)
  \/ (LifecycleStep /\ UNCHANGED <<rvars, cvars>>)

Next == NextStep /\ UNCHANGED scenario
Spec == Init /\ [][Next]_vars

\* ---- invariants over the effect logs ----

\* No refresh token reaches the authorization server twice, so reuse
\* detection never revokes the family.
NoRefreshReuse == \A p, q \in posts : p[1] = q[1] => p = q

\* A row that says ready and has no flight in it holds the token the server
\* considers current.
ReadyRowIsLive ==
  (row.state = "ready" /\ row.claim = None) => (row.gen = prov.cur /\ ~prov.revoked)

\* Every token a deployment stored was consented to by that deployment's admin.
ConsentByOwnAdmin == \A p \in published : p.acct = Admin(p.d)

\* Every stored token comes from the latest attempt at the moment it completed.
LatestAttemptOnly == \A p \in published : p.attempt = p.latestThen

\* Every token the provider still honours is held by the row, an attempt, or
\* the step that holds the connector's lock: nothing dropped stays live.
NothingDroppedStaysLive == \A t \in live : t = held \/ t = hand \/ t = shown

\* Once a removal is done, the connector holds no token and none is live.
RemovedHoldsNothing == removal = "done" => (held = 0 /\ shown = 0 /\ live = {})

\* Witnesses (must be breakable by a probe).
NoRefreshAtEpoch2 == \A p \in posts : p[2] = 1
NoConsentFallback == row.state = "ready"
NoSecondRotation == row.gen <= 1
NoPublished == published = {}
NoInjectedCode == \A c \in codes : c.acct = Admin(c.chal[1])
NoForeignPending == \A p \in pending : p.sess = "a1" => p.acct = "a1"
NoLuredCode == \A c \in codes : c.acct = "a1" => c.chal[1] = "d1"
NoReplacedToken == issued <= 1
NoRemovalDone == removal # "done"

Witness == TRUE
ControlScope == TRUE
=============================================================================
