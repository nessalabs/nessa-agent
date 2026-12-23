---------------------------- MODULE ArtifactFollow ---------------------------
EXTENDS Naturals, Sequences

MaxChange == 3
MaxDrops == 1

VARIABLES
  head,      \* the artifact's change number in the store
  allowed,   \* whether the person may still read it
  sub,       \* "none", "registered" or "on": the gateway's side of the follow
  dirty,     \* the store said something changed since the follower's last read
  told,      \* the change number the follower last sent, 0 without a follow
  wire,      \* change numbers on their way to the window
  shown,     \* the change number the window shows
  want,      \* the window has to read again
  reading,   \* the change number a read in flight will bring, 0 for none
  drops,     \* connections lost so far
  revokedAt  \* the store's number when access was taken away, 0 before

vars == <<head, allowed, sub, dirty, told, wire, shown, want, reading, drops, revokedAt>>

Max(a, b) == IF a > b THEN a ELSE b

Watching == sub \in {"registered", "on"}
MayTell == allowed
WorthReading(change) == change > shown

Init ==
  /\ head = 1 /\ allowed = TRUE /\ sub = "none" /\ dirty = FALSE /\ told = 0
  /\ wire = <<>> /\ shown = 0 /\ want = TRUE /\ reading = 0 /\ drops = 0
  /\ revokedAt = 0

Change ==
  /\ head < MaxChange
  /\ head' = head + 1
  /\ dirty' = (dirty \/ Watching)
  /\ UNCHANGED <<allowed, sub, told, wire, shown, want, reading, drops, revokedAt>>

Register ==
  /\ sub = "none" /\ allowed
  /\ sub' = "registered" /\ dirty' = FALSE /\ told' = head
  /\ UNCHANGED <<head, allowed, wire, shown, want, reading, drops, revokedAt>>

Reply ==
  /\ sub = "registered"
  /\ sub' = "on"
  /\ wire' = Append(wire, told)
  /\ UNCHANGED <<head, allowed, dirty, told, shown, want, reading, drops, revokedAt>>

Tell ==
  /\ sub = "on" /\ dirty /\ MayTell
  /\ dirty' = FALSE
  /\ told' = head
  /\ wire' = IF head > told THEN Append(wire, head) ELSE wire
  /\ UNCHANGED <<head, allowed, sub, shown, want, reading, drops, revokedAt>>

End ==
  /\ sub = "on" /\ dirty /\ ~allowed
  /\ sub' = "none" /\ dirty' = FALSE /\ told' = 0
  /\ UNCHANGED <<head, allowed, wire, shown, want, reading, drops, revokedAt>>

Hear ==
  /\ wire # <<>>
  /\ wire' = Tail(wire)
  /\ want' = (want \/ WorthReading(Head(wire)))
  /\ UNCHANGED <<head, allowed, sub, dirty, told, shown, reading, drops, revokedAt>>

StartRead ==
  /\ want /\ reading = 0 /\ allowed
  /\ want' = FALSE /\ reading' = head
  /\ UNCHANGED <<head, allowed, sub, dirty, told, wire, shown, drops, revokedAt>>

FinishRead ==
  /\ reading # 0
  /\ shown' = Max(shown, reading)
  /\ reading' = 0
  /\ UNCHANGED <<head, allowed, sub, dirty, told, wire, want, drops, revokedAt>>

Lose ==
  /\ drops < MaxDrops /\ sub # "none"
  /\ drops' = drops + 1
  /\ sub' = "none" /\ dirty' = FALSE /\ told' = 0 /\ wire' = <<>>
  /\ reading' = 0
  /\ UNCHANGED <<head, allowed, shown, want, revokedAt>>

Revoke ==
  /\ allowed
  /\ allowed' = FALSE /\ revokedAt' = head
  /\ UNCHANGED <<head, sub, dirty, told, wire, shown, want, reading, drops>>

Next ==
  \/ Change \/ Register \/ Reply \/ Tell \/ End \/ Hear
  \/ StartRead \/ FinishRead \/ Lose \/ Revoke

Spec == Init /\ [][Next]_vars

Settled ==
  /\ allowed /\ sub = "on" /\ ~dirty /\ wire = <<>> /\ ~want /\ reading = 0

ShowsTheNewest == Settled => shown = head
NothingToldAfterRevoke == revokedAt # 0 => told <= revokedAt
NeverAhead == shown <= head /\ told <= head
=============================================================================
