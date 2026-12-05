---------------- MODULE OrgOfferKeeper ----------------
\* Finite safety abstraction of a person's windows keeping the organization's
\* share offers in step with what their linked Mac shares (track G, G-L
\* desktop).
\*
\* Authorities, each read where it is used and never copied:
\* - the Mac P: which org people and teams hold a live share on it, and
\*   whether it is linked (`shared`, `linked`); what P wants offered is
\*   `Wanted`;
\* - the organization gateway O: the person's live offers from P (`offers`),
\*   each with an id in posting order.
\* Each window runs one keeper at a time: read P, read O, then post or
\* withdraw one offer per step from what those two reads said. A change of
\* either authority asks some window to run (the window that made it, or
\* the next periodic run). A run that changed O asks its window to run once
\* more, so the last change anyone made from an old read is checked against
\* fresh reads.
\* A window renews the link from a read of it (`gen` names each link the
\* Mac took); the Mac takes the renewal only while that same link is held,
\* so a renewal on its way never brings back a link the person removed.

EXTENDS Naturals, FiniteSets

Subjects == {"kai"}
Windows == {"w1", "w2"}
MaxId == 3
MaxChanges == 1

VARIABLES shared, linked, offers, nextId, pc, seenWanted, seenOffers,
          asked, changes, gen, wantsLink, renewing, renewals

vars == <<shared, linked, offers, nextId, pc, seenWanted, seenOffers,
          asked, changes, gen, wantsLink, renewing, renewals>>

MaxGen == 2
NoRenewal == MaxGen + 1

Offer == [id: 1..MaxId, s: Subjects]

Wanted == IF linked THEN shared ELSE {}

TypeOK ==
  /\ shared \subseteq Subjects /\ linked \in BOOLEAN
  /\ offers \subseteq Offer /\ nextId \in 1..(MaxId + 1)
  /\ pc \in [Windows -> {"idle", "renew", "readO", "act"}]
  /\ seenWanted \in [Windows -> SUBSET Subjects]
  /\ seenOffers \in [Windows -> SUBSET Offer]
  /\ asked \in [Windows -> BOOLEAN]
  /\ changes \in 0..MaxChanges
  /\ gen \in 0..MaxGen /\ wantsLink \in BOOLEAN
  /\ renewing \in [Windows -> {NoRenewal} \cup 0..MaxGen]
  /\ renewals \in 0..1

Of(set, s) == {o \in set : o.s = s}

\* What a window's two reads say to post: a subject wanted and not offered.
PostsFor(want, seen) == {s \in want : Of(seen, s) = {}}
ToPost(w) == PostsFor(seenWanted[w], seenOffers[w])

\* What they say to withdraw: an offer for a subject not wanted, or any but
\* the oldest offer for one that is.
Kept(set, o) == \A p \in Of(set, o.s) : p.id >= o.id
WithdrawalsFor(want, seen) == {o \in seen : o.s \notin want \/ ~Kept(seen, o)}
ToWithdraw(w) == WithdrawalsFor(seenWanted[w], seenOffers[w])

\* Where a window goes once it saw `seen`: on to act, or idle with nothing to do.
After(w, seen) ==
  IF PostsFor(seenWanted[w], seen) = {} /\ WithdrawalsFor(seenWanted[w], seen) = {}
  THEN "idle" ELSE "act"

Init ==
  /\ shared = Subjects /\ linked = TRUE /\ offers = {} /\ nextId = 1
  /\ pc = [w \in Windows |-> "idle"]
  /\ seenWanted = [w \in Windows |-> {}]
  /\ seenOffers = [w \in Windows |-> {}]
  /\ asked = [w \in Windows |-> w = "w1"]
  /\ changes = 0
  /\ gen = 0 /\ wantsLink = TRUE
  /\ renewing = [w \in Windows |-> NoRenewal]
  /\ renewals = 0

\* The person shares with a subject or stops, or links or unlinks the Mac,
\* from any window or client; some window is asked to run.
Change ==
  /\ changes < MaxChanges
  /\ \/ /\ \E s \in Subjects :
             shared' = (IF s \in shared THEN shared \ {s} ELSE shared \cup {s})
        /\ UNCHANGED <<linked, wantsLink, gen>>
     \/ /\ linked' = ~linked /\ wantsLink' = ~linked
        /\ gen' = gen + 1
        /\ UNCHANGED shared
  /\ \E w \in Windows : asked' = [asked EXCEPT ![w] = TRUE]
  /\ changes' = changes + 1
  /\ UNCHANGED <<offers, nextId, pc, seenWanted, seenOffers, renewing, renewals>>

\* The run's renewal reaches the Mac, which takes it only over the link it
\* named; the run then reads the Mac again.
RenewWrite(w) ==
  /\ pc[w] = "renew"
  /\ IF linked /\ gen = renewing[w]
       THEN gen' = gen + 1 /\ linked' = TRUE
       ELSE UNCHANGED <<gen, linked>>
  /\ renewing' = [renewing EXCEPT ![w] = NoRenewal]
  /\ seenWanted' = [seenWanted EXCEPT ![w] = IF linked' THEN shared ELSE {}]
  /\ pc' = [pc EXCEPT ![w] = "readO"]
  /\ UNCHANGED <<shared, offers, nextId, seenOffers, asked, changes,
                 wantsLink, renewals>>

\* The window's periodic run.
Tick(w) ==
  /\ pc[w] = "idle" /\ ~asked[w]
  /\ asked' = [asked EXCEPT ![w] = TRUE]
  /\ UNCHANGED <<shared, linked, offers, nextId, pc, seenWanted, seenOffers, changes>>
  /\ UNCHANGED <<gen, wantsLink, renewing, renewals>>

\* A run starts by reading P. The first run of w1 finds the link due for
\* renewal and renews it, naming the link it read; the person's change may
\* come between that read and the renewal reaching the Mac.
Start(w) ==
  /\ pc[w] = "idle" /\ asked[w]
  /\ seenWanted' = [seenWanted EXCEPT ![w] = Wanted]
  /\ asked' = [asked EXCEPT ![w] = FALSE]
  /\ IF w = "w1" /\ linked /\ renewals = 0
       THEN /\ renewing' = [renewing EXCEPT ![w] = gen]
            /\ renewals' = 1
            /\ pc' = [pc EXCEPT ![w] = "renew"]
       ELSE /\ pc' = [pc EXCEPT ![w] = "readO"]
            /\ UNCHANGED <<renewing, renewals>>
  /\ UNCHANGED <<shared, linked, offers, nextId, seenOffers, changes>>
  /\ UNCHANGED <<gen, wantsLink>>

ReadO(w) ==
  /\ pc[w] = "readO"
  /\ seenOffers' = [seenOffers EXCEPT ![w] = offers]
  /\ pc' = [pc EXCEPT ![w] = After(w, offers)]
  /\ UNCHANGED <<shared, linked, offers, nextId, seenWanted, asked, changes>>
  /\ UNCHANGED <<gen, wantsLink, renewing, renewals>>

\* One post: O keeps a new offer; the window marks it done in what it saw.
Post(w) ==
  /\ pc[w] = "act"
  /\ \E s \in ToPost(w) :
       /\ nextId <= MaxId
       /\ offers' = offers \cup {[id |-> nextId, s |-> s]}
       /\ seenOffers' = [seenOffers EXCEPT ![w] = @ \cup {[id |-> nextId, s |-> s]}]
       /\ nextId' = nextId + 1
       /\ pc' = [pc EXCEPT ![w] = After(w, seenOffers[w] \cup {[id |-> nextId, s |-> s]})]
  /\ asked' = [asked EXCEPT ![w] = TRUE]
  /\ UNCHANGED <<shared, linked, seenWanted, changes>>
  /\ UNCHANGED <<gen, wantsLink, renewing, renewals>>

\* One withdrawal: O drops the offer if it still keeps it.
Withdraw(w) ==
  /\ pc[w] = "act"
  /\ \E o \in ToWithdraw(w) :
       /\ offers' = offers \ {o}
       /\ seenOffers' = [seenOffers EXCEPT ![w] = @ \ {o}]
       /\ pc' = [pc EXCEPT ![w] = After(w, seenOffers[w] \ {o})]
  /\ asked' = [asked EXCEPT ![w] = TRUE]
  /\ UNCHANGED <<shared, linked, nextId, seenWanted, changes>>
  /\ UNCHANGED <<gen, wantsLink, renewing, renewals>>

Next ==
  \/ Change
  \/ \E w \in Windows :
       Tick(w) \/ Start(w) \/ ReadO(w) \/ Post(w) \/ Withdraw(w)
       \/ RenewWrite(w)

Spec == Init /\ [][Next]_vars

Quiet == \A w \in Windows : pc[w] = "idle" /\ ~asked[w]

\* O never keeps more offers for one subject than there are windows.
Bounded == \A s \in Subjects : Cardinality(Of(offers, s)) <= Cardinality(Windows)

\* Once no window runs or is asked to, O offers exactly what P wants, once.
Settled ==
  Quiet => \A s \in Subjects :
             Cardinality(Of(offers, s)) = IF s \in Wanted THEN 1 ELSE 0

\* Unlinked and quiet: nothing from P is offered.
UnlinkedOffersNothing == (Quiet /\ ~linked) => offers = {}

\* The Mac is linked only while the person last chose it: no renewal undoes an unlink.
LinkedOnlyByPerson == linked => wantsLink
====
