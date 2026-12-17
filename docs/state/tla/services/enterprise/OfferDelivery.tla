---- MODULE OfferDelivery -----------------------------------------------------
\* Enterprise layer, E0b: an organization's offers reach the enterprise late,
\* out of order or twice, and the enterprise must never bring a withdrawn
\* offer back.
\*
\* Org X shares with one person and ends the share again, each time with the
\* next share revision of its own, and sends `offer r` or `withdraw r`. Every
\* message stays in flight forever, so any of them can be delivered again at
\* any time. The enterprise keeps the live offer revision and a withdrawal
\* mark. X may leave the enterprise and join again; a finished leave ends the
\* offers X holds.
EXTENDS Integers, FiniteSets, TLC

MaxRev == 3

\* Design choices; a negative control is one edit.
KeepMark == TRUE     \* FALSE: a withdrawal forgets its revision once the offer is gone
MarkEarly == TRUE    \* FALSE: a withdrawal that arrives before its offer is dropped
MarkOnLeave == TRUE  \* FALSE: a finished leave forgets the offers it ends

VARIABLES
  orev,    \* X's last share revision             owner: X
  shares,  \* X shares now                         owner: X
  sent,    \* every message X sent, all in flight  owner: the network
  live,    \* live offer revision, 0 for none      owner: the enterprise
  mark,    \* withdrawal mark, 0 for none          owner: the enterprise
  joined,  \* X is Joined                          owner: the enterprise
  ended    \* ghost: revisions whose end has reached the enterprise

vars == <<orev, shares, sent, live, mark, joined, ended>>

Max(a, b) == IF a > b THEN a ELSE b
Msg(k, r) == [kind |-> k, rev |-> r]
Messages == {Msg(k, r) : k \in {"offer", "withdraw"}, r \in 1..MaxRev}

Init ==
  /\ orev = 0 /\ shares = FALSE /\ sent = {}
  /\ live = 0 /\ mark = 0 /\ joined = TRUE /\ ended = {}

\* X shares again with the next revision and sends the offer.
Share ==
  /\ ~shares /\ orev < MaxRev
  /\ orev' = orev + 1 /\ shares' = TRUE
  /\ sent' = sent \cup {Msg("offer", orev + 1)}
  /\ UNCHANGED <<live, mark, joined, ended>>

\* X ends the share and sends the withdrawal at the same revision.
Unshare ==
  /\ shares
  /\ shares' = FALSE
  /\ sent' = sent \cup {Msg("withdraw", orev)}
  /\ UNCHANGED <<orev, live, mark, joined, ended>>

\* An offer is kept only when it is newer than the live offer and the mark.
DeliverOffer(r) ==
  /\ joined /\ Msg("offer", r) \in sent
  /\ live' = IF r > Max(live, mark) THEN r ELSE live
  /\ UNCHANGED <<orev, shares, sent, mark, joined, ended>>

\* A withdrawal ends a live offer at or below its revision and records it,
\* even when it arrives first.
DeliverWithdraw(r) ==
  /\ joined /\ Msg("withdraw", r) \in sent
  /\ IF Max(live, mark) > r \/ mark = r \/ (live = 0 /\ ~MarkEarly)
       THEN UNCHANGED <<live, mark>>
       ELSE /\ live' = 0
            /\ mark' = IF KeepMark THEN r ELSE mark
  /\ ended' = ended \cup {r}
  /\ UNCHANGED <<orev, shares, sent, joined>>

\* A finished leave ends the offer the enterprise holds.
Leave ==
  /\ joined
  /\ joined' = FALSE /\ live' = 0
  /\ mark' = IF MarkOnLeave THEN Max(mark, live) ELSE mark
  /\ ended' = IF live > 0 THEN ended \cup {live} ELSE ended
  /\ UNCHANGED <<orev, shares, sent>>

Rejoin ==
  /\ ~joined /\ joined' = TRUE
  /\ UNCHANGED <<orev, shares, sent, live, mark, ended>>

Next ==
  \/ Share \/ Unshare \/ Leave \/ Rejoin
  \/ \E r \in 1..MaxRev : DeliverOffer(r) \/ DeliverWithdraw(r)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ orev \in 0..MaxRev /\ shares \in BOOLEAN /\ sent \subseteq Messages
  /\ live \in 0..MaxRev /\ mark \in 0..MaxRev /\ joined \in BOOLEAN
  /\ ended \subseteq 1..MaxRev

\* Once the enterprise has ended an offer, no replay brings it, or an older
\* one, back.
NoWithdrawnOfferLive == \A r \in ended : live = 0 \/ live > r

\* The enterprise never holds an offer X has not made.
OnlySentOffers == live = 0 \/ Msg("offer", live) \in sent

\* Reachability witnesses: each is broken on purpose by a probe.
NoNewerOfferAfterEnd == ~(\E r \in ended : live > r)
NoRejoinAfterLeaveEnded == ~(joined /\ shares /\ orev > 0 /\ mark = orev /\ live = 0)

Witness == TRUE
==============================================================================
