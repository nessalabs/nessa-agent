---------------------------- MODULE LiveDocCap ----------------------------
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Letters, Cap

VARIABLES typed, text, inAVersion, versioned, owed, store, known

vars == <<typed, text, inAVersion, versioned, owed, store, known>>

Outside == {}
Settled == owed = <<>> /\ versioned = typed
Newest == store[Len(store)]

Init ==
  /\ typed = 0
  /\ text = {}
  /\ inAVersion = 0
  /\ versioned = 0
  /\ owed = <<>>
  /\ store = <<Outside>>
  /\ known = 1

Type ==
  /\ typed < Letters
  /\ Settled => known = Len(store)
  /\ typed' = typed + 1
  /\ text' = text \cup {typed + 1}
  /\ UNCHANGED <<inAVersion, versioned, owed, store, known>>

TakeNewest ==
  /\ Settled
  /\ known < Len(store)
  /\ text' = Newest
  /\ known' = Len(store)
  /\ UNCHANGED <<typed, inAVersion, versioned, owed, store>>

Owe ==
  /\ versioned < typed
  /\ Len(owed) < 2
  /\ Len(store) + Len(owed) < Cap
  /\ owed' = Append(owed, [at |-> typed, text |-> text])
  /\ versioned' = typed
  /\ UNCHANGED <<typed, text, inAVersion, store, known>>

Make ==
  /\ owed # <<>>
  /\ Len(store) < Cap
  /\ store' = Append(store, Head(owed).text)
  /\ known' = Len(store) + 1
  /\ inAVersion' = Head(owed).at
  /\ owed' = Tail(owed)
  /\ UNCHANGED <<typed, text, versioned>>

Capped ==
  /\ owed # <<>>
  /\ Len(store) = Cap
  /\ owed' = <<>>
  /\ versioned' = inAVersion
  /\ UNCHANGED <<typed, text, inAVersion, store, known>>

PublishOutside ==
  /\ Len(store) < Cap
  /\ store' = Append(store, Outside)
  /\ UNCHANGED <<typed, text, inAVersion, versioned, owed, known>>

Next == Type \/ TakeNewest \/ Owe \/ Make \/ Capped \/ PublishOutside

Spec == Init /\ [][Next]_vars

Versions == {store[number] : number \in 1..Len(store)}

TypingIsKept ==
  \A letter \in 1..typed : letter \in text \/ \E one \in Versions : letter \in one

DoneIsAVersion ==
  \A letter \in 1..inAVersion : \E one \in Versions : letter \in one

=============================================================================
