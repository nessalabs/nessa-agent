---------------- MODULE OrgAttest ----------------
\* Finite safety abstraction of the org gateway O deciding whom to sign a
\* guest-session statement for, and of the org relay admitting a gateway
\* and a reader for Saurav's own gateway P, whose key is K.
\*
\* Authorities, each read where it is used and never copied:
\* - O's registry: whether Kai is in the org (`kaiActive`) and in team T
\*   (`kaiInT`); the live registration of K (`reg`, who it names); the
\*   offers (`offers`), pointers a registered owner posted;
\* - P's native key: only P can sign as K; P signs a possession proof only
\*   for its owner, Saurav, stamped with the time it signs; a proof it made
\*   long ago for Eve, when K was hers, is still a valid signature;
\* - each guest key: only its holder can sign as it (Kai holds gK, Eve gE);
\* - the relay's live table: who serves K (`served`) and which readers are
\*   joined to K (`joined`).
\* Eve is an org member who is offered nothing for K and is in no team.
\* She may ask O for anything, present any statement she holds (Kai's
\* stolen one included) and try to serve K from her own machine.

EXTENDS Naturals

People == {"kai", "eve"}
Owners == {"saurav", "eve"}
Subjects == {"kai", "T", "eve"}
OfferSet == {[from |-> "saurav", to |-> "kai"],
             [from |-> "saurav", to |-> "T"],
             [from |-> "eve", to |-> "eve"]}
GuestKey(p) == IF p = "kai" THEN "gK" ELSE "gE"

VARIABLES kaiActive, kaiInT, reg, regAt, now, offers, signed, served, joined, bad

vars == <<kaiActive, kaiInT, reg, regAt, now, offers, signed, served, joined, bad>>

Active(p) == IF p = "kai" THEN kaiActive ELSE TRUE
Reaches(to, p) == to = p \/ (to = "T" /\ p = "kai" /\ kaiInT)

\* What Saurav, who holds K, means: Kai, or team T, may reach P.
OwnerMeant(p) == Active(p) /\ \E o \in offers : o.from = "saurav" /\ Reaches(o.to, p)

\* The proofs of K that exist: P's old one for Eve, made at 0, and one for
\* Saurav at each moment since.
Proved(p, at) == (p = "eve" /\ at = 0) \/ (p = "saurav" /\ at \in 1..now)

\* O takes a proof only while it is fresh.
Fresh(at) == at = now

\* A proof must be newer than the one K is registered with, or the same.
Newer(p, at) == reg = "none" \/ at > regAt \/ (at = regAt /\ p = reg)

TypeOK ==
  /\ kaiActive \in BOOLEAN /\ kaiInT \in BOOLEAN
  /\ reg \in {"none"} \cup Owners
  /\ regAt \in 0..2 /\ now \in 1..2
  /\ offers \subseteq OfferSet
  /\ signed \subseteq People
  /\ served \in {"none", "P", "fake"}
  /\ joined \subseteq People
  /\ bad \subseteq {"sign", "serve", "join"}

Init ==
  /\ kaiActive = TRUE /\ kaiInT = TRUE
  /\ reg = "none" /\ regAt = 0 /\ now = 1 /\ offers = {}
  /\ signed = {} /\ served = "none" /\ joined = {}
  /\ bad = {}

\* organization.attestGateway: O registers K to the caller once the caller shows a
\* fresh proof of K for them, newer than the one K is registered with.
AttestGateway(p, at) ==
  /\ Proved(p, at)
  /\ Fresh(at)
  /\ Newer(p, at)
  /\ reg' = p /\ regAt' = at
  /\ UNCHANGED <<kaiActive, kaiInT, now, offers, signed, served, joined, bad>>

\* Time moves on; earlier proofs age out.
Tick ==
  /\ now < 2 /\ now' = now + 1
  /\ UNCHANGED <<kaiActive, kaiInT, reg, regAt, offers, signed, served, joined, bad>>

\* The registration's thirty days pass without a renewal.
Lapse ==
  /\ reg # "none" /\ reg' = "none" /\ regAt' = 0
  /\ UNCHANGED <<kaiActive, kaiInT, now, offers, signed, served, joined, bad>>

\* shareOffers.create: O keeps a pointer only from K's registered owner.
Offer(o) ==
  /\ o \notin offers
  /\ reg = o.from
  /\ offers' = offers \cup {o}
  /\ UNCHANGED <<kaiActive, kaiInT, reg, regAt, now, signed, served, joined, bad>>

Withdraw(o) ==
  /\ o \in offers /\ offers' = offers \ {o}
  /\ UNCHANGED <<kaiActive, kaiInT, reg, regAt, now, signed, served, joined, bad>>

SetKaiActive(b) ==
  /\ kaiActive # b /\ kaiActive' = b
  /\ UNCHANGED <<kaiInT, reg, regAt, now, offers, signed, served, joined, bad>>

SetKaiInT(b) ==
  /\ kaiInT # b /\ kaiInT' = b
  /\ UNCHANGED <<kaiActive, reg, regAt, now, offers, signed, served, joined, bad>>

\* organization.attestGuest: O signs a statement naming p, p's guest key and K
\* only for an active member some live offer by K's registered owner
\* reaches.
SignFor(p) ==
  /\ Active(p)
  /\ \E o \in offers : o.from = reg /\ Reaches(o.to, p)
  /\ signed' = signed \cup {p}
  /\ bad' = IF OwnerMeant(p) THEN bad ELSE bad \cup {"sign"}
  /\ UNCHANGED <<kaiActive, kaiInT, reg, regAt, now, offers, served, joined>>

\* A statement's five minutes pass.
Expire(p) ==
  /\ p \in signed /\ signed' = signed \ {p}
  /\ UNCHANGED <<kaiActive, kaiInT, reg, regAt, now, offers, served, joined, bad>>

\* Serve{K} on the org relay: a proof by K over the relay's challenge, and
\* a registration for K that O signed and that has not lapsed. `who` is P,
\* or Eve's machine, which cannot sign as K but can present a copy of P's
\* registration.
CanSignK(who) == who = "P"

Serve(who) ==
  /\ served = "none"
  /\ CanSignK(who)
  /\ reg # "none"
  /\ served' = who
  /\ bad' = IF who = "P" /\ reg # "none" THEN bad ELSE bad \cup {"serve"}
  /\ UNCHANGED <<kaiActive, kaiInT, reg, regAt, now, offers, signed, joined>>

Unserve ==
  /\ served # "none" /\ served' = "none" /\ joined' = {}
  /\ UNCHANGED <<kaiActive, kaiInT, reg, regAt, now, offers, signed, bad>>

\* Connect{K} on the org relay: reader r presents any statement it holds
\* (a statement O signed for s, perhaps stolen) and a proof by its own
\* guest key; the relay joins it only when the statement names that key.
Connect(r, s) ==
  /\ served # "none" /\ r \notin joined
  /\ s \in signed
  /\ GuestKey(s) = GuestKey(r)
  /\ joined' = joined \cup {r}
  /\ bad' = IF r \in signed THEN bad ELSE bad \cup {"join"}
  /\ UNCHANGED <<kaiActive, kaiInT, reg, regAt, now, offers, signed, served>>

SignsOnlyWhereOwnerOffered == "sign" \notin bad
RelayServesOnlyRegisteredKey == "serve" \notin bad /\ served # "fake"
JoinsOnlyWithOwnStatement == "join" \notin bad
EveNeverReachesP == "eve" \notin joined

Healthy ==
  SignsOnlyWhereOwnerOffered /\ RelayServesOnlyRegisteredKey
  /\ JoinsOnlyWithOwnStatement /\ EveNeverReachesP

Next ==
  /\ Healthy
  /\ \/ \E p \in Owners, at \in 0..2 : AttestGateway(p, at)
     \/ Tick
     \/ Lapse
     \/ \E o \in OfferSet : Offer(o) \/ Withdraw(o)
     \/ SetKaiActive(~kaiActive) \/ SetKaiInT(~kaiInT)
     \/ \E p \in People : SignFor(p) \/ Expire(p)
     \/ \E who \in {"P", "fake"} : Serve(who)
     \/ Unserve
     \/ \E r \in People, s \in People : Connect(r, s)

Spec == Init /\ [][Next]_vars
====
