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
\*
\* "lifecycle": one connector's tokens from the code exchange to the
\* provider's revocation. The provider may refuse a revocation any number of
\* times, and the process may crash at any moment, losing what it held in
\* memory (open attempts, the token a step holds, anything not written). The
\* registry, the credential row and the revocation queue are durable. A
\* crash between a provider answer and the single write that records it is
\* not modelled: the exchange parks its tokens and a rotation publishes in
\* one step.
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
DurableQueue == TRUE         \* FALSE: a dropped token is revoked by a POST the process holds in memory
ParkIssued == TRUE           \* FALSE: exchanged tokens wait for confirm only in the attempt's memory
SweepChecksRow == TRUE       \* FALSE: the sweep revokes a queued token even when the row holds it
RetireOnRemove == TRUE       \* FALSE: removing a connector leaves its row and its open attempt
ParkKeepsClaim == TRUE       \* FALSE: parking a token again clears the claim of a revocation already in flight
RetryDeduped == TRUE         \* FALSE: a retried revoke whose answer was lost retires whatever the row holds now
NoopRemembered == TRUE       \* FALSE: a revoke that found nothing to retire leaves no record of its request

Epochs == {1, 2}
Gens == 0..MaxPosts
Deps == {"d1", "d2"}
Attempts == {1, 2}
Wrong == 3
Empty == 4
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
  hand,     \* token held by the confirm step, or 0
  task,     \* "idle" | "confirm": the step holding the connector's lock
  parked,   \* exchanged tokens waiting for confirm, not yet due for revocation
  queue,    \* tokens due for revocation at the provider
  flight,   \* tokens the sweep has claimed: their revocation POST may already be on its way
  retry     \* 0; the token (1..2) a committed revoke retired when its answer was lost
            \* and its caller will send it again; Empty when that revoke found nothing
            \* to retire; Wrong once a repeat retired a later sign-in

vars == <<scenario, epoch, fence, row, prov, pc, lg, lrev, resp, posts, latest, codes, pending, ended, published,
          exists, removal, open, issued, live, shown, held, hand, task, parked, queue,
          flight, retry>>
rvars == <<epoch, fence, row, prov, pc, lg, lrev, resp, posts>>
cvars == <<latest, codes, pending, ended, published>>
lvars == <<exists, removal, open, issued, live, shown, held, hand, task, parked, queue,
           flight, retry>>
svars == <<flight, retry>>

Refresh == scenario = "refresh"
Consent == scenario = "consent"
Lifecycle == scenario = "lifecycle"
Claims == scenario = "claims"
Tokens == Lifecycle \/ Claims

TypeOK ==
  /\ epoch \in Epochs /\ fence \in Epochs
  /\ row.gen \in Gens /\ row.state \in {"ready", "consent"}
  /\ Cardinality(posts) <= MaxPosts
  /\ removal \in {"none", "committed", "done"} /\ task \in {"idle", "confirm"}
  /\ live \subseteq 1..2 /\ {shown, held, hand} \subseteq 0..2
  /\ parked \subseteq 1..2 /\ queue \subseteq 1..2 /\ flight \subseteq 1..2
  /\ retry \in 0..Empty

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
  /\ parked = {} /\ queue = {}
  /\ flight = {} /\ retry = 0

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

\* The connector answers 403 insufficient_scope to the row's token while no
\* flight holds the row: the row needs consent again, by a fenced
\* compare-and-set. A row a flight has claimed is left to that flight.
ScopeRefused(e) ==
  /\ Refresh /\ Active(e) /\ pc[e] = "idle" /\ row.state = "ready"
  /\ row.claim = None /\ Fenced(e)
  /\ row' = [row EXCEPT !.state = "consent", !.rev = @ + 1]
  /\ UNCHANGED <<epoch, fence, prov, pc, lg, lrev, resp, posts>>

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

\* A token leaves the row or an attempt: it is queued for revocation in the
\* same write.
Queue(q, t) == IF t = 0 THEN q ELSE q \cup {t}

\* authorize starts an attempt only on a connector the registry holds and no
\* removal has retired (the retire ticket).
Begin ==
  /\ Tokens /\ exists /\ ~open /\ shown = 0
  /\ open' = TRUE
  /\ UNCHANGED <<exists, removal, issued, live, shown, held, hand, task, parked, queue, svars>>

\* The code exchange: the provider issues a token, which is parked (durable,
\* due at the attempt's deadline) before the attempt shows it. A provider may
\* hand back a token it already issued, even one whose revocation is in
\* flight; parking it again keeps that claim, so no confirm can release it.
Issue ==
  /\ Tokens /\ open
  /\ \E t \in (IF issued < 2 THEN {issued + 1} ELSE {}) \cup (IF Claims THEN flight ELSE {}) :
       /\ issued' = IF t > issued THEN t ELSE issued
       /\ shown' = t /\ live' = live \cup {t}
       /\ parked' = IF ParkKeepsClaim /\ t \in flight THEN parked ELSE parked \cup {t}
  /\ open' = FALSE
  /\ UNCHANGED <<exists, removal, held, hand, task, queue, svars>>

\* Confirm takes the attempt's token under the connector's lock.
ConfirmTake ==
  /\ Tokens /\ task = "idle" /\ shown # 0
  /\ hand' = shown /\ shown' = 0 /\ task' = "confirm"
  /\ UNCHANGED <<exists, removal, open, issued, live, held, parked, queue, svars>>

\* One write stores the token, releases it from the parked set only if it is
\* still there (not yet due), and queues the token it replaces. A token that
\* came due first is not stored; a refused write leaves it parked.
ConfirmStore ==
  /\ Tokens /\ task = "confirm"
  /\ \/ /\ (ParkIssued => hand \in parked)
        /\ held' = hand /\ parked' = parked \ {hand} /\ queue' = Queue(queue \ {hand}, held)
     \/ UNCHANGED <<held, parked, queue>>
  /\ hand' = 0 /\ task' = "idle"
  /\ UNCHANGED <<exists, removal, open, issued, live, shown, svars>>

\* The store wrote the token but its answer was lost, and the step queued the
\* tokens it believed were not stored.
ConfirmLost ==
  /\ Tokens /\ task = "confirm" /\ (ParkIssued => hand \in parked)
  /\ held' = hand /\ parked' = parked \ {hand} /\ queue' = Queue(queue, held) \cup {hand}
  /\ hand' = 0 /\ task' = "idle"
  /\ UNCHANGED <<exists, removal, open, issued, live, shown, svars>>

\* An attempt ends (cancel, another browser, expiry, supersession) or its
\* deadline passes: its parked token comes due.
Expire ==
  /\ Tokens /\ parked # {}
  /\ \E t \in parked :
       /\ parked' = parked \ {t} /\ queue' = queue \cup {t}
       /\ shown' = IF shown = t THEN 0 ELSE shown
  /\ UNCHANGED <<exists, removal, open, issued, live, held, hand, task, svars>>

\* Revoke retires the row and queues its token in one write, under the lock.
\* Its answer may be lost, and the caller then sends the same request again.
Retire ==
  /\ Tokens /\ task = "idle" /\ held # 0 /\ retry \notin {1, 2, Empty}
  /\ held' = 0 /\ queue' = queue \cup {held}
  /\ retry' \in IF Claims THEN {retry, IF retry = 0 THEN held ELSE retry} ELSE {retry}
  /\ UNCHANGED <<exists, removal, open, issued, live, shown, hand, task, parked, flight>>

\* A revoke that finds no sign-in still records its request, and its answer
\* may be lost too.
RetireEmpty ==
  /\ Claims /\ task = "idle" /\ held = 0 /\ retry = 0
  /\ retry' = Empty
  /\ UNCHANGED <<exists, removal, open, issued, live, shown, held, hand, task, parked, queue, flight>>

\* The caller repeats a revoke whose answer was lost. The store remembers the
\* request and the answer it gave, whether or not it retired anything;
\* without that, the repeat retires whatever the row holds by now.
RetryRevoke ==
  /\ Claims /\ task = "idle" /\ retry \in {1, 2, Empty}
  /\ IF (IF retry = Empty THEN NoopRemembered ELSE RetryDeduped) \/ held = 0
       THEN /\ retry' = 0 /\ UNCHANGED <<held, queue>>
       ELSE /\ held' = 0 /\ queue' = queue \cup {held}
            /\ retry' = IF held # retry THEN Wrong ELSE 0
  /\ UNCHANGED <<exists, removal, open, issued, live, shown, hand, task, parked, flight>>

\* The sweep revokes a queued token in one step; the provider may also refuse,
\* which leaves it queued (a stutter). The claims scenario splits this step.
RevokeRemote ==
  /\ Lifecycle /\ queue # {}
  /\ \E t \in queue :
       /\ queue' = queue \ {t}
       /\ live' = IF SweepChecksRow /\ t = held THEN live ELSE live \ {t}
  /\ UNCHANGED <<exists, removal, open, issued, shown, held, hand, task, parked, svars>>

\* The sweep claims a queued token. It checks the row first: a token the row
\* holds is dropped from the queue, not revoked.
SweepTake ==
  /\ Claims /\ queue # {}
  /\ \E t \in queue :
       /\ queue' = queue \ {t} /\ parked' = parked \ {t}
       /\ flight' = IF SweepChecksRow /\ t = held THEN flight ELSE flight \cup {t}
  /\ UNCHANGED <<exists, removal, open, issued, live, shown, held, hand, task, retry>>

\* The revocation POST of a claimed token lands at the provider.
SweepPost ==
  /\ Claims /\ flight # {}
  /\ \E t \in flight : flight' = flight \ {t} /\ live' = live \ {t}
  /\ UNCHANGED <<exists, removal, open, issued, shown, held, hand, task, parked, queue, retry>>

\* The process crashes: memory is lost. What survives is what the design
\* writes down.
Crash ==
  /\ Lifecycle
  /\ open' = FALSE /\ shown' = 0 /\ hand' = 0 /\ task' = "idle"
  /\ queue' = IF DurableQueue THEN queue \cup flight ELSE {}
  /\ flight' = {}
  /\ parked' = IF ParkIssued THEN parked ELSE {}
  /\ UNCHANGED <<exists, removal, issued, live, held, retry>>

\* The registry removes the connector first. Retiring forgets the open attempt
\* (its parked token comes due through Expire); the row is retired after the
\* commit by the removal or, after a crash, by the sweep.
RemoveCommit ==
  /\ Lifecycle /\ removal = "none"
  /\ exists' = FALSE
  /\ IF RetireOnRemove
       THEN /\ removal' = "committed" /\ open' = FALSE /\ shown' = 0
       ELSE /\ removal' = "done" /\ UNCHANGED <<open, shown>>
  /\ UNCHANGED <<issued, live, held, hand, task, parked, queue, svars>>

SweepRemoved ==
  /\ Lifecycle /\ RetireOnRemove /\ ~exists /\ task = "idle" /\ held # 0
  /\ held' = 0 /\ queue' = queue \cup {held}
  /\ UNCHANGED <<exists, removal, open, issued, live, shown, hand, task, parked, svars>>

RemovalDone ==
  /\ Lifecycle /\ removal = "committed" /\ task = "idle" /\ held = 0 /\ shown = 0
  /\ removal' = "done"
  /\ UNCHANGED <<exists, open, issued, live, shown, held, hand, task, parked, queue, svars>>

LifecycleStep ==
  \/ Begin \/ Issue \/ ConfirmTake \/ ConfirmStore \/ ConfirmLost \/ Expire \/ Retire \/ RevokeRemote
  \/ RetireEmpty \/ RetryRevoke \/ SweepTake \/ SweepPost
  \/ Crash \/ RemoveCommit \/ SweepRemoved \/ RemovalDone

RefreshStep ==
  \/ \E e \in Epochs : Read(e) \/ Claim(e) \/ Takeover(e) \/ Post(e) \/ Publish(e) \/ ScopeRefused(e)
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

\* Every token the provider still honours is written down: in the row,
\* parked for a confirm, or queued for revocation. A crash loses nothing that
\* would stay live.
NothingDroppedStaysLive == \A t \in live : t = held \/ t \in parked \/ t \in queue \/ t \in flight

\* The row never holds a token the provider no longer honours.
HeldIsLive == held # 0 => held \in live

\* Once a removal is done, the connector holds no token and nothing can store
\* one: what is still live is queued or parked (NothingDroppedStaysLive).
RemovedHoldsNothing == removal = "done" => (held = 0 /\ shown = 0 /\ hand = 0 /\ ~open)

\* A repeated revoke never retires a sign-in stored after the one it repeats.
RetryKeepsLaterSignIn == retry # Wrong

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
NoProviderRevocation == \A t \in 1..issued : t \in live

Witness == TRUE
ControlScope == TRUE
=============================================================================
