---- MODULE CallerProof ---------------------------------------------------------
\* Enterprise layer, E1 (ENT-1c-ii-b): when the served authority accepts a call.
\*
\* Two organizations A and B, each with its own statement key, hosted on one
\* deployment, so both reach the authority over the same gateway channel (the
\* client leaf of that deployment's TLS connection); and a member workload M
\* with its own channel and a key of its own making, but no key the store
\* holds for any organization. A is honest. B and M are one hostile party: it
\* sees every frame A sends, can send any frame it builds on the shared
\* channel or M's, can sign with B's key or M's key, and can name any
\* organization. A frame A meant for the other authority can also reach this
\* one (a shared front door or a misdirected dial). The rules are stated over
\* what A sent and what A's admin asked for, never over the check's inputs.
\* A new leader starts with an empty seen set, so a frame accepted under the
\* old leader may be accepted again: the stores answer such a repeat
\* Unchanged, or refuse it by expected revision or a taken organization,
\* which this model assumes and does not check.
\* A's gateway relays its admin's ID token and may relay it for another change
\* than the one the token was asked for. The store holds each organization's
\* keys (for a join, those of the joining organization's enterprise of one);
\* EnterpriseOrgSet owns which keys a row holds, so here they are fixed.
\* A third organization N is honest and unknown to the store. It brings an
\* invite the authority issued and joins with the keys in its own acceptance.
\* The hostile party holds an issued invite as well, may name an invite nobody
\* issued, and may name N or A in a join it signs itself. A run follows A or N,
\* never both: the check shares nothing between two organizations.
\* Proving who calls is this model's; whether that caller may act is Cedar's.
EXTENDS Naturals, FiniteSets, TLC

\* Design choices; a negative control is one edit.
CheckChannel == TRUE            \* FALSE: the proof's channel is not compared with the connection's
CheckAudience == TRUE           \* FALSE: the proof's audience is not compared with this authority
KeyFromClaimedOrg == TRUE       \* FALSE: the signer is looked up among every organization's keys
CheckIntent == TRUE             \* FALSE: the ID token's nonce is not compared with the change's intent
CheckVia == TRUE                \* FALSE: the admin need not be a member of the relaying organization
JoinKeysFromAcceptance == FALSE \* TRUE: a known organization's join is checked against the keys its acceptance brings
NewcomerNeedsInvite == TRUE     \* FALSE: an unknown organization joins without an issued invite
NewcomerSignsAsItself == TRUE   \* FALSE: an unknown organization's signer is not compared with its acceptance's keys
NonceCache == TRUE              \* FALSE: no seen set of (organization, nonce)
ClaimMatches == TRUE            \* FALSE: the frame's request, nonce and change are not compared with the claim

Orgs == {"A", "B", "N"}
Known == {"A", "B"}
Issued == {"iN", "iM"}
NoInvite == "none"
Here == "auth1"
Auds == {"auth1", "auth2"}
Reqs == {"r1"}
Nonces == {"n1", "n2"}
Changes == {"c1", "c2"}
NoChange == "none"
NoToken == [person |-> "none", aud |-> "none", change |-> "none"]
Terms == 0..1

ChanOf == [k \in {"kA", "kB", "kM", "kN"} |->
             IF k = "kM" THEN "cM" ELSE IF k = "kN" THEN "cN" ELSE "cA"]
StoreKeys == [o \in Orgs |-> IF o = "A" THEN {"kA"} ELSE IF o = "B" THEN {"kB"} ELSE {}]
AllStoreKeys == {"kA", "kB"}
Members == [o \in Orgs |-> IF o = "A" THEN {"pA"} ELSE {}]
HostileKeys == {"kB", "kM"}

Proof(signer, org, chan, aud, req, n, intent) ==
  [signer |-> signer, org |-> org, chan |-> chan, aud |-> aud,
   req |-> req, nonce |-> n, intent |-> intent]
JoinFrame(p, chan, n, akeys, invite) ==
  [kind |-> "join", proof |-> p, chan |-> chan, req |-> "rj", n |-> n,
   change |-> NoChange, tok |-> NoToken, akeys |-> akeys, invite |-> invite]
Frame(kind, p, chan, req, n, change, tok, akeys) ==
  [kind |-> kind, proof |-> p, chan |-> chan, req |-> req, n |-> n,
   change |-> change, tok |-> tok, akeys |-> akeys, invite |-> NoInvite]
Token(person, aud, change) == [person |-> person, aud |-> aud, change |-> change]

VARIABLES
  sent,      \* frames A has sent, to either authority; the hostile party sees them
  used,      \* nonces A has drawn                            owner: A's gateway
  seen,      \* (organization, nonce) accepted this term      owner: the authority replica
  term,      \* the replica's term; a new leader starts empty owner: the lease
  accepted,  \* ghost: frames the authority accepted
  count,     \* ghost: acceptances per (organization, nonce, term)
  asked,     \* ghost: changes A's admin asked for
  honest     \* the organization this run follows, "A" or "N"

vars == <<sent, used, seen, term, accepted, count, asked, honest>>

NewcomerFrame ==
  JoinFrame(Proof("kN", "N", "cN", Here, "rj", "n1", NoChange), "cN", "n1",
            {"kN"}, "iN")

Tokens == {f.tok : f \in {g \in sent : g.kind = "admin"}}

\* Frames the hostile party can send: A's frames unchanged, over the shared
\* channel or M's, A's proofs with another request over the shared channel (a
\* changed nonce or change is refused by the seen set and the ID token as
\* well, so another request is the one the claim alone stops), and
\* calls it signs itself naming A (B acting as itself is B's own business),
\* joins M signs as A listing M's key in the acceptance, joins M signs as N
\* with its own key or N's, under its own invite or one nobody issued,
\* and admin frames carrying any token it saw, relayed by B for either
\* organization.
Replayed ==
  sent \cup
  {[f EXCEPT !.chan = "cM"] : f \in sent} \cup
  {[f EXCEPT !.req = "r2"] : f \in sent} \cup
  (IF honest = "N"
   THEN {NewcomerFrame, [NewcomerFrame EXCEPT !.chan = "cM"]}
   ELSE {})
ForgedNewcomer ==
  {JoinFrame(Proof("kM", "N", "cM", Here, "rj", "n2", NoChange), "cM", "n2", k,
             i) : k \in {{"kM"}, {"kN"}}, i \in {"iM", "iX"}}
ForgedKnown ==
  {Frame("call", Proof(k, o, ChanOf[k], Here, r, n, NoChange), ChanOf[k], r, n,
         NoChange, NoToken, {}) :
     k \in HostileKeys, o \in {"A"}, r \in {"r1"}, n \in Nonces} \cup
  {JoinFrame(Proof("kM", "A", "cM", Here, "rj", n, NoChange), "cM", n, {"kM"},
             "iM") : n \in Nonces} \cup
  {Frame("admin", Proof("kB", o, "cA", Here, "r1", n, t.change), "cA", "r1", n,
         t.change, t, {}) :
     o \in Orgs, n \in Nonces, t \in Tokens}
Forged == IF honest = "N" THEN ForgedNewcomer ELSE ForgedKnown
Arriving == Replayed \cup Forged

ChannelOK(f) == ~CheckChannel \/ f.proof.chan = f.chan
AudienceOK(f) == ~CheckAudience \/ f.proof.aud = Here
KeyOK(f) ==
  IF f.kind # "join"
  THEN IF KeyFromClaimedOrg
       THEN f.proof.signer \in StoreKeys[f.proof.org]
       ELSE f.proof.signer \in AllStoreKeys
  ELSE IF f.proof.org \in Known
       THEN IF JoinKeysFromAcceptance
            THEN f.proof.signer \in f.akeys
            ELSE f.proof.signer \in StoreKeys[f.proof.org]
       ELSE /\ (~NewcomerNeedsInvite \/ f.invite \in Issued)
            /\ (~NewcomerSignsAsItself \/ f.proof.signer \in f.akeys)
ClaimOK(f) ==
  ~ClaimMatches \/
  /\ f.proof.req = f.req
  /\ f.proof.nonce = f.n
  /\ f.proof.intent = f.change
NonceOK(f) == ~NonceCache \/ <<f.proof.org, f.n>> \notin seen
SessionOK(f) ==
  f.kind # "admin" \/
  /\ f.tok # NoToken
  /\ f.tok.aud = Here
  /\ (~CheckIntent \/ f.tok.change = f.change)
  /\ (~CheckVia \/ f.tok.person \in Members[f.proof.org])

Init ==
  /\ sent = {}
  /\ used = {}
  /\ seen = {}
  /\ term = 0
  /\ accepted = {}
  /\ count = [k \in Orgs \X Nonces \X Terms |-> 0]
  /\ asked = {}
  /\ honest \in {"A", "N"}

\* A draws its nonces in a fixed order; which one it draws first changes nothing.
NextNonce == IF "n1" \in used THEN "n2" ELSE "n1"

Draw(f, n) ==
  /\ honest = "A"
  /\ n = NextNonce
  /\ n \notin used
  /\ sent' = sent \cup {f}
  /\ used' = used \cup {n}
  /\ UNCHANGED <<seen, term, accepted, count, honest>>

Send(f, n) == Draw(f, n) /\ UNCHANGED asked

MakeCall(aud, r, n) ==
  Send(Frame("call", Proof("kA", "A", "cA", aud, r, n, NoChange), "cA", r, n,
             NoChange, NoToken, {}), n)

MakeAdminCall(aud, c, n) ==
  /\ Draw(Frame("admin", Proof("kA", "A", "cA", aud, "r1", n, c), "cA", "r1", n,
                c, Token("pA", aud, c), {}), n)
  /\ asked' = asked \cup {<<"pA", c>>}

Join(aud, n) ==
  Send(JoinFrame(Proof("kA", "A", "cA", aud, "rj", n, NoChange), "cA", n,
                 {"kA"}, "iN"), n)

RelayForOtherChange(f, c, n) ==
  /\ f.kind = "admin"
  /\ c # f.tok.change
  /\ Send(Frame("admin", Proof("kA", "A", "cA", f.proof.aud, "r1", n, c), "cA",
                "r1", n, c, f.tok, {}), n)

Accept(f) ==
  /\ ChannelOK(f)
  /\ AudienceOK(f)
  /\ KeyOK(f)
  /\ ClaimOK(f)
  /\ NonceOK(f)
  /\ SessionOK(f)
  /\ count[<<f.proof.org, f.n, term>>] < 2
  /\ seen' = seen \cup {<<f.proof.org, f.n>>}
  /\ accepted' = accepted \cup {f}
  /\ count' = [count EXCEPT ![<<f.proof.org, f.n, term>>] = @ + 1]
  /\ UNCHANGED <<sent, used, term, asked, honest>>

NewTerm ==
  /\ term < 1
  /\ term' = term + 1
  /\ seen' = {}
  /\ UNCHANGED <<sent, used, accepted, count, asked, honest>>

Next ==
  \/ \E aud \in Auds, n \in Nonces : MakeCall(aud, "r1", n)
  \/ \E n \in Nonces : MakeAdminCall(Here, "c1", n)
  \/ \E n \in Nonces : Join(Here, n)
  \/ \E f \in sent, c \in Changes, n \in Nonces : RelayForOtherChange(f, c, n)
  \/ \E f \in Arriving : Accept(f)
  \/ NewTerm

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ honest \in {"A", "N"}
  /\ used \subseteq Nonces
  /\ term \in Terms
  /\ seen \subseteq Orgs \X Nonces
  /\ \A k \in DOMAIN count : count[k] \in 0..2
  /\ asked \subseteq {"pA"} \X Changes

\* Every accepted call came over the connection of whoever signed it.
ChannelBound == \A f \in accepted : f.chan = ChanOf[f.proof.signer]
\* Every accepted frame acting for A is one A sent to this authority, with the
\* request and change A sent it with.
OrganizationBound ==
  \A f \in accepted : f.proof.org = "A" =>
    \E g \in sent : /\ g.proof = f.proof /\ g.req = f.req /\ g.change = f.change
                   /\ g.kind = f.kind /\ g.proof.aud = Here
\* Every accepted admin change is one the admin named in its ID token asked for.
AdminIntentBound ==
  \A f \in accepted : f.kind = "admin" => <<f.tok.person, f.change>> \in asked
\* Every accepted admin change was relayed by an organization the admin is a
\* member of.
AdminRelayedByOwnOrg ==
  \A f \in accepted : f.kind = "admin" => f.tok.person \in Members[f.proof.org]
\* An organization the store does not hold is let in only to join, and only
\* under an invite the authority issued.
NewcomerInvited ==
  \A f \in accepted : f.proof.org \notin Known =>
    f.kind = "join" /\ f.invite \in Issued
\* Whoever joins as an unknown organization installs only a key it holds, so
\* nobody joins an organization's keys on its behalf.
NewcomerKeysProven ==
  \A f \in accepted : f.proof.org \notin Known => f.proof.signer \in f.akeys
\* No (organization, nonce) is accepted twice in one term.
OnceWithinTerm == \A k \in DOMAIN count : count[k] <= 1

WitnessCall == ~\E f \in accepted : f.kind = "call"
WitnessJoin == ~\E f \in accepted : f.kind = "join" /\ f.proof.org = "A"
WitnessNewcomer == NewcomerFrame \notin accepted
WitnessAdmin == ~\E f \in accepted : f.kind = "admin"
WitnessReplayNewTerm == ~(\E k \in DOMAIN count : k[1] = "A" /\ k[3] = 1 /\ count[k] = 1 /\ count[<<k[1], k[2], 0>>] = 1)
Witness == TRUE
================================================================================
