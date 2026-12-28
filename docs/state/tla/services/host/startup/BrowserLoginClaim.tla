---- MODULE BrowserLoginClaim ----
\* One login code, minted by gateway A for `nessa host open`. The code
\* carries no credential: the browser credential is minted only when a
\* claim consumes the code, so a code nobody claims leaves nothing live.
\* Browser requests post the code to /browser/claim. The handler checks
\* the request's headers, consumes the code in one store step that also
\* reads the clock, mints the credential, then inserts a session in A's
\* store. Each is its own step, so several claims, the clock and a
\* revocation can interleave. The browser reaches A through a loopback
\* port, and the port can later be reused by another gateway, B: the
\* browser then sends A's cookie to B.
\* Pages are the ground truth here. A browser sets Origin from the page
\* that sends a request and Host from where the request goes; the gateway
\* sees only those two headers, and the rule depends on how the request
\* is authenticated. A static GET needs a loopback Host. A request the
\* cookie authenticates (a mutating route, the cookie upgrade, and the
\* claim that sets the cookie) needs Origin to be exactly scheme://Host,
\* with Host loopback when the scheme is http. A bearer request keeps
\* today's rule: no Origin, tauri://localhost, or any loopback origin; the
\* page cannot read the token, so the browser cannot ride it.
EXTENDS Naturals, Sequences, FiniteSets
CONSTANTS Claims, Expiry, MaxTime

\* The pages that can send a request to the gateway's port:
\*   ours       the web app, served by the gateway at 127.0.0.1:1
\*   otherPort  another local page, at 127.0.0.1:2
\*   rebound    a remote page at evil:1, whose name was rebound to 127.0.0.1
\*   remote     a remote https page that sends to 127.0.0.1:1 directly
Pages == {"ours", "otherPort", "rebound", "remote"}
OriginOf(pg) == CASE pg = "ours" -> "http://127.0.0.1:1"
                  [] pg = "otherPort" -> "http://127.0.0.1:2"
                  [] pg = "rebound" -> "http://evil:1"
                  [] pg = "remote" -> "https://evil"
HostOf(pg) == IF pg = "rebound" THEN "evil:1" ELSE "127.0.0.1:1"

\* The clients that use a bearer token today: the CLI (no Origin), the
\* desktop app (tauri://localhost), and a page served from loopback, such
\* as a dev server.
BearerClients == {"none", "tauri://localhost", "http://127.0.0.1:2"}

\* The gateway's check, from the request's headers only. "none" is a
\* request without an Origin header, as a page's own GET sends.
LoopbackHost(h) == Len(h) >= 10 /\ SubSeq(h, 1, 10) = "127.0.0.1:"
LoopbackOrigin(o) == Len(o) >= 17 /\ SubSeq(o, 1, 17) \in {"http://127.0.0.1:", "http://localhost:"}
Allowed(kind, origin, host) ==
  CASE kind = "static" -> LoopbackHost(host)
    [] kind = "bearer" -> origin \in {"none", "tauri://localhost"} \/ LoopbackOrigin(origin)
    [] kind = "cookie" -> \/ origin = "https://" \o host
                          \/ LoopbackHost(host) /\ origin = "http://" \o host

Steps == {"idle", "admitted", "consumed", "minted", "done", "refused"}

\* now: the clock. code: whether the code was consumed. cred: the browser
\* credential, minted at claim. atPort: the gateway that answers at the
\* browser's port now. req, page: each claim's progress and the page that
\* sent it. sess: the session each claim made, kept in A's store. Ghosts:
\* takenBy and takenAt (the claim that consumed the code, and the clock it
\* read), servedRevoked, servedElsewhere, servedForeign (a mutating
\* request served for another page), pageRefused (the web app's own GET
\* was refused), bearerRefused (a bearer client of today was refused).
VARIABLES now, code, cred, atPort, req, page, sess, takenBy, takenAt,
          servedRevoked, servedElsewhere, servedForeign, pageRefused, bearerRefused
vars == <<now, code, cred, atPort, req, page, sess, takenBy, takenAt,
          servedRevoked, servedElsewhere, servedForeign, pageRefused, bearerRefused>>
ghosts == <<servedRevoked, servedElsewhere, servedForeign, pageRefused, bearerRefused>>

None == "none"

Init == /\ now = 0 /\ code = "unused" /\ cred = "none" /\ atPort = "A"
        /\ req = [c \in Claims |-> "idle"] /\ page = [c \in Claims |-> None]
        /\ sess = [c \in Claims |-> "none"]
        /\ takenBy = None /\ takenAt = 0
        /\ servedRevoked = FALSE /\ servedElsewhere = FALSE /\ servedForeign = FALSE
        /\ pageRefused = FALSE /\ bearerRefused = FALSE

\* A page posts the code. Its headers are checked as the request arrives,
\* before the code is read, by the cookie rule: the reply sets the cookie.
Send(c) == \E pg \in Pages:
  /\ req[c] = "idle" /\ page' = [page EXCEPT ![c] = pg]
  /\ req' = [req EXCEPT ![c] = IF Allowed("cookie", OriginOf(pg), HostOf(pg))
                                THEN "admitted" ELSE "refused"]
  /\ UNCHANGED <<now, code, cred, atPort, sess, takenBy, takenAt, ghosts>>

\* One store step: the code is taken only while unused and unexpired, by
\* the clock read in that same step, and only by gateway A, which minted
\* it. A gateway now at the port does not know A's code.
Consume(c) ==
  /\ req[c] = "admitted"
  /\ IF code = "unused" /\ now < Expiry /\ atPort = "A"
     THEN /\ code' = "consumed" /\ req' = [req EXCEPT ![c] = "consumed"]
          /\ takenBy' = c /\ takenAt' = now
     ELSE /\ req' = [req EXCEPT ![c] = "refused"] /\ UNCHANGED <<code, takenBy, takenAt>>
  /\ UNCHANGED <<now, cred, atPort, page, sess, ghosts>>

\* The claim that consumed the code mints the browser credential.
Mint(c) ==
  /\ req[c] = "consumed" /\ req' = [req EXCEPT ![c] = "minted"] /\ cred' = "live"
  /\ UNCHANGED <<now, code, atPort, page, sess, takenBy, takenAt, ghosts>>

\* The session is inserted in A's store and the cookie set, named for the
\* port. If the reply cannot be sent, the login is abandoned and the
\* session removed, as today.
Insert(c) ==
  /\ req[c] = "minted" /\ req' = [req EXCEPT ![c] = "done"]
  /\ \E kept \in BOOLEAN: sess' = [sess EXCEPT ![c] = IF kept THEN "active" ELSE "ended"]
  /\ UNCHANGED <<now, code, cred, atPort, page, takenBy, takenAt, ghosts>>

\* The gateway at the port finds the cookie's session in its own store.
\* Sessions live in the store of the gateway that made them.
InStore == atPort = "A"

\* A use of the session verifies the credential again (ResumeSession on
\* /browser/check and on the /browser/session and /connection upgrades), not
\* only that the session row exists.
VerifiesCredential == TRUE

\* A page sends a request that carries the cookie to a mutating route or
\* an upgrade. The browser attaches the cookie whatever page sends it; the
\* headers, the store and the credential are checked on every one.
Use(c) == \E pg \in Pages:
  /\ sess[c] = "active"
  /\ IF ~Allowed("cookie", OriginOf(pg), HostOf(pg)) \/ ~InStore
     THEN UNCHANGED <<sess, ghosts>>
     ELSE IF cred = "revoked" /\ VerifiesCredential
     THEN sess' = [sess EXCEPT ![c] = "ended"] /\ UNCHANGED ghosts
     ELSE /\ servedRevoked' = (servedRevoked \/ cred = "revoked")
          /\ servedElsewhere' = (servedElsewhere \/ atPort # "A")
          /\ servedForeign' = (servedForeign \/ pg # "ours")
          /\ UNCHANGED <<sess, pageRefused, bearerRefused>>
  /\ UNCHANGED <<now, code, cred, atPort, req, page, takenBy, takenAt>>

\* The browser loads the web app: a GET for the page or an asset, which
\* carries no Origin header.
LoadPage ==
  /\ ~pageRefused /\ ~Allowed("static", None, HostOf("ours")) /\ pageRefused' = TRUE
  /\ UNCHANGED <<now, code, cred, atPort, req, page, sess, takenBy, takenAt,
                 servedRevoked, servedElsewhere, servedForeign, bearerRefused>>

\* A client of today opens /connection with its bearer token.
BearerConnect == \E o \in BearerClients:
  /\ ~bearerRefused /\ ~Allowed("bearer", o, "127.0.0.1:1") /\ bearerRefused' = TRUE
  /\ UNCHANGED <<now, code, cred, atPort, req, page, sess, takenBy, takenAt,
                 servedRevoked, servedElsewhere, servedForeign, pageRefused>>

\* A's forward moves, and another gateway's forward gets the port.
PortReused == atPort = "A" /\ atPort' = "B"
  /\ UNCHANGED <<now, code, cred, req, page, sess, takenBy, takenAt, ghosts>>

Revoke == cred = "live" /\ cred' = "revoked"
  /\ UNCHANGED <<now, code, atPort, req, page, sess, takenBy, takenAt, ghosts>>

Tick == now < MaxTime /\ now' = now + 1
  /\ UNCHANGED <<code, cred, atPort, req, page, sess, takenBy, takenAt, ghosts>>

Next == Revoke \/ Tick \/ PortReused \/ LoadPage \/ BearerConnect
        \/ \E c \in Claims: Send(c) \/ Consume(c) \/ Mint(c) \/ Insert(c) \/ Use(c)

Spec == Init /\ [][Next]_vars

----------------------------------------------------------------------------
TypeOK == /\ now \in 0..MaxTime /\ code \in {"unused", "consumed"}
          /\ cred \in {"none", "live", "revoked"} /\ atPort \in {"A", "B"}
          /\ req \in [Claims -> Steps] /\ page \in [Claims -> Pages \cup {None}]
          /\ sess \in [Claims -> {"none", "active", "ended"}]
          /\ takenBy \in Claims \cup {None} /\ takenAt \in 0..MaxTime
          /\ servedRevoked \in BOOLEAN /\ servedElsewhere \in BOOLEAN
          /\ servedForeign \in BOOLEAN /\ pageRefused \in BOOLEAN
          /\ bearerRefused \in BOOLEAN

\* At most one session is ever made from the code, and only by the claim
\* that consumed it.
OneSessionPerCode ==
  /\ Cardinality({c \in Claims: sess[c] # "none"}) <= 1
  /\ \A c \in Claims: sess[c] # "none" => takenBy = c

\* No session comes from a code taken at or after its expiry.
ExpiredYieldsNothing == \A c \in Claims: sess[c] # "none" => takenAt < Expiry

\* A code nobody claimed leaves no live credential behind.
UnclaimedLeavesNoCredential == cred # "none" => takenBy # None

\* A session is never used while its credential is revoked.
RevokedNeverServes == ~servedRevoked

\* A session made by gateway A is never served by another gateway that
\* reused A's port.
SessionStaysWithGateway == ~servedElsewhere

\* Only the web app's own page can spend the code.
RefusedOriginKeepsCode == takenBy # None => page[takenBy] = "ours"

\* No mutating route or upgrade is served for a request another page sent,
\* although the browser attaches the cookie to it.
OriginExactEverywhere == ~servedForeign

\* The web app loads: its own GET, which carries no Origin, is admitted.
PageLoads == ~pageRefused

\* The clients that connect with a bearer token today still connect.
ClientsConnect == ~bearerRefused
====
