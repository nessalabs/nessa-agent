---- MODULE AccountKeyKeeping ----
\* The one account key record a service keeps for a person, and what two of
\* the person's devices save about it. A device decides on the newest record
\* it accepted, saves the change on its own disk, and only then sends it.
\* The service takes a change only for the revision it was decided on. An
\* answer can be lost, so a device sends the same change again until it knows.
\* A device trusts only secrets it made, was let in with, or reached through
\* the signed chain from one it trusts. Any read can be old: a service can
\* hide newer records, and a device never goes back.
\* Each computer's vault is locked to a recovery code. A new code is made on
\* one computer. Its vault keeps a mark until the service holds the lock for
\* the new code and no longer the old one.
EXTENDS Naturals, Sequences

CONSTANTS MaxRevision, MaxCode

Devices == {"one", "two"}
Other(d) == IF d = "one" THEN "two" ELSE "one"

SaveBeforeSending == TRUE
NameTheRevision == TRUE
NeverGoBack == TRUE
ClearOnlyWhenStored == TRUE
KeepNewCodeOverStored == TRUE
RemovalMakesANewKey == TRUE

VARIABLES
  record,   \* every record the service ever held, the last one current
  secret,   \* the newest account secret each device holds and trusts, 0 none
  seen,     \* the highest revision each device accepted
  view,     \* the revision a device decides on
  pending,  \* a change saved on the device and not yet known to be stored
  code,     \* the recovery code each vault is locked to
  mark,     \* the vault's "needs locking again"
  codes,    \* how many codes were ever made
  made,     \* the last code made on each computer, only to state a rule
  part,     \* what this run looks at, chosen once so each part stays small:
            \* "devices" being let in and shut out, or "codes" being replaced
  removed   \* for each device, the version that shut it out, 0 while it is in
vars == <<record, secret, seen, view, pending, code, mark, codes, made, part, removed>>

Nothing == [version |-> 0, first |-> "nobody", maker |-> "nobody", locks |-> {}, recovery |-> 0]
NoChange == [on |-> FALSE, base |-> 0, to |-> Nothing]
Current == IF record = <<>> THEN Nothing ELSE record[Len(record)]
At(revision) == IF revision = 0 THEN Nothing ELSE record[revision]

TypeOK ==
  /\ Len(record) \in 0..MaxRevision
  /\ \A i \in 1..Len(record):
       /\ record[i].version \in 1..MaxRevision
       /\ record[i].locks \subseteq Devices
       /\ record[i].recovery \in 1..MaxCode
  /\ secret \in [Devices -> 0..MaxRevision]
  /\ seen \in [Devices -> 0..MaxRevision]
  /\ view \in [Devices -> 0..MaxRevision]
  /\ code \in [Devices -> 0..MaxCode]
  /\ mark \in [Devices -> BOOLEAN]
  /\ codes \in 0..MaxCode
  /\ made \in [Devices -> 0..MaxCode]
  /\ part \in {"devices", "codes"}
  /\ removed \in [Devices -> 0..MaxRevision]

Init ==
  /\ record = <<>>
  /\ secret = [d \in Devices |-> 0]
  /\ seen = [d \in Devices |-> 0]
  /\ view = [d \in Devices |-> 0]
  /\ pending = [d \in Devices |-> NoChange]
  /\ part \in {"devices", "codes"}
  /\ code = [d \in Devices |-> IF part = "devices" THEN 1 ELSE 0]
  /\ mark = [d \in Devices |-> FALSE]
  /\ made = [d \in Devices |-> 0]
  /\ codes = IF part = "devices" THEN MaxCode ELSE 0
  /\ removed = [d \in Devices |-> 0]

Idle(d) == ~pending[d].on
In(d) == secret[d] > 0 /\ view[d] > 0 /\ secret[d] = At(view[d]).version
Change(d, to) == [on |-> TRUE, base |-> view[d], to |-> to]

\* A new recovery code, made on this computer. The old one opens this vault
\* no longer.
NewCode(d) ==
  /\ codes < MaxCode
  /\ codes' = codes + 1
  /\ code' = [code EXCEPT ![d] = codes + 1]
  /\ mark' = [mark EXCEPT ![d] = TRUE]
  /\ made' = [made EXCEPT ![d] = codes + 1]
  /\ UNCHANGED <<record, secret, seen, view, pending, part, removed>>

MakeFirst(d) ==
  /\ Idle(d)
  /\ secret[d] = 0
  /\ view[d] = 0
  /\ code[d] > 0
  /\ pending' = [pending EXCEPT ![d] = Change(d,
       [version |-> 1, first |-> d, maker |-> d, locks |-> {d}, recovery |-> code[d]])]
  /\ secret' = [secret EXCEPT ![d] = 1]
  /\ UNCHANGED <<record, seen, view, code, mark, codes, made, part, removed>>

\* The device that lets another in, after the approval said yes.
LetIn(d) ==
  /\ Idle(d)
  /\ In(d)
  /\ Other(d) \notin At(view[d]).locks
  /\ pending' = [pending EXCEPT ![d] = Change(d,
       [At(view[d]) EXCEPT !.maker = d, !.locks = @ \cup {Other(d)}])]
  /\ UNCHANGED <<record, secret, seen, view, code, mark, codes, made, part, removed>>

\* Shutting a lost device out makes a new account secret.
Remove(d) ==
  /\ part = "devices"
  /\ Idle(d)
  /\ In(d)
  /\ Other(d) \in At(view[d]).locks
  /\ LET next == IF RemovalMakesANewKey THEN secret[d] + 1 ELSE secret[d] IN
       /\ next <= MaxRevision
       /\ pending' = [pending EXCEPT ![d] = Change(d,
            [At(view[d]) EXCEPT !.version = next, !.maker = d, !.locks = {d}])]
  /\ UNCHANGED <<record, secret, seen, view, code, mark, codes, made, part, removed>>

LockForNewCode(d) ==
  /\ Idle(d)
  /\ In(d)
  /\ mark[d]
  /\ At(view[d]).recovery # code[d]
  /\ pending' = [pending EXCEPT ![d] = Change(d,
       [At(view[d]) EXCEPT !.maker = d, !.recovery = code[d]])]
  /\ mark' = [mark EXCEPT ![d] = ClearOnlyWhenStored]
  /\ UNCHANGED <<record, secret, seen, view, code, codes, made, part, removed>>

\* The service stores the change, or refuses it. The same change twice is
\* stored once. The answer is not part of this step, because it can be lost.
Arrives(d) ==
  /\ pending[d].on
  /\ LET change == pending[d]
         gone == Other(d) \in Current.locks /\ Other(d) \notin change.to.locks IN
       /\ \/ change.base = Len(record)
          \/ ~NameTheRevision /\ change.base < Len(record)
       /\ change.base > 0 => secret[d] = Current.version
       /\ Len(record) < MaxRevision
       /\ \A i \in 1..Len(record): record[i] # change.to
       /\ record' = Append(record, change.to)
       /\ removed' = [other \in Devices |->
            IF other \in change.to.locks /\ other \notin At(change.base).locks
            THEN 0
            ELSE IF gone /\ other = Other(d) THEN Len(record) + 1
            ELSE removed[other]]
  /\ UNCHANGED <<secret, seen, view, pending, code, mark, codes, made, part>>

\* The device learns what became of its change by reading past the revision
\* it was decided on. A change that lost is dropped and decided again.
Learns(d) ==
  /\ pending[d].on
  /\ LET next == pending[d].base + 1 IN
       /\ next <= Len(record)
       /\ next >= seen[d]
       /\ LET mine == record[next] = pending[d].to IN
            /\ pending' = [pending EXCEPT ![d] = NoChange]
            /\ IF mine
               THEN /\ secret' = [secret EXCEPT ![d] = pending[d].to.version]
                    /\ seen' = [seen EXCEPT ![d] = next]
                    /\ view' = [view EXCEPT ![d] = next]
               ELSE /\ secret' = [secret EXCEPT ![d] =
                         IF pending[d].base = 0 THEN 0 ELSE @]
                    /\ UNCHANGED <<seen, view>>
  /\ UNCHANGED <<record, code, mark, codes, made, part, removed>>

\* A read of any record the service cares to show. Only a device named in it
\* that trusts the key it continues from can follow it.
Reads(d, revision) ==
  /\ Idle(d)
  /\ revision \in 1..Len(record)
  /\ revision # view[d]
  /\ revision > seen[d] \/ (~NeverGoBack /\ revision = seen[d] - 1)
  /\ secret[d] > 0
  /\ secret[d] <= record[revision].version \/ ~NeverGoBack
  /\ IF d \in record[revision].locks
     THEN secret' = [secret EXCEPT ![d] = record[revision].version]
     ELSE secret' = [secret EXCEPT ![d] = 0]
  /\ seen' = [seen EXCEPT ![d] = IF revision > @ THEN revision ELSE @]
  /\ view' = [view EXCEPT ![d] = revision]
  /\ UNCHANGED <<record, pending, code, mark, codes, made, part, removed>>

\* A device that was let in, after both screens were confirmed. The approval
\* is its own model; what it gives is a trusted secret.
Joins(d) ==
  /\ Idle(d)
  /\ secret[d] = 0
  /\ record # <<>>
  /\ d \in Current.locks
  /\ Current.maker # d
  /\ Len(record) > seen[d]
  /\ secret' = [secret EXCEPT ![d] = Current.version]
  /\ seen' = [seen EXCEPT ![d] = Len(record)]
  /\ view' = [view EXCEPT ![d] = Len(record)]
  /\ UNCHANGED <<record, pending, code, mark, codes, made, part, removed>>

\* Reading back a record that has the lock for this vault's code and only it.
ClearMark(d) ==
  /\ mark[d]
  /\ Idle(d)
  /\ In(d)
  /\ At(view[d]).recovery = code[d]
  /\ mark' = [mark EXCEPT ![d] = FALSE]
  /\ UNCHANGED <<record, secret, seen, view, pending, code, codes, made, part, removed>>

\* The person's one code changed on another computer.
TakePersonsCode(d) ==
  /\ KeepNewCodeOverStored => ~mark[d]
  /\ In(d)
  /\ At(view[d]).recovery # code[d]
  /\ code' = [code EXCEPT ![d] = At(view[d]).recovery]
  /\ UNCHANGED <<record, secret, seen, view, pending, mark, codes, made, part, removed>>

\* What was not saved before sending is gone.
Crash(d) ==
  /\ ~SaveBeforeSending
  /\ pending[d].on
  /\ pending' = [pending EXCEPT ![d] = NoChange]
  /\ secret' = [secret EXCEPT ![d] = IF pending[d].base = 0 THEN 0 ELSE @]
  /\ UNCHANGED <<record, seen, view, code, mark, codes, made, part, removed>>

Next == \E d \in Devices:
  \/ NewCode(d)
  \/ MakeFirst(d)
  \/ LetIn(d)
  \/ Remove(d)
  \/ LockForNewCode(d)
  \/ Arrives(d)
  \/ Learns(d)
  \/ \E revision \in 1..MaxRevision: Reads(d, revision)
  \/ Joins(d)
  \/ ClearMark(d)
  \/ TakePersonsCode(d)
  \/ Crash(d)

Spec == Init /\ [][Next]_vars

\* Must be reachable: each is checked by a probe that expects it to break.
NeverRemoved == \A d \in Devices: removed[d] = 0
NeverSettled == ~(\A d \in Devices: In(d) /\ ~mark[d] /\ code[d] = 2)

\* Two devices making the first key at once end with one key.
OneFirstKey == \A i, j \in 1..Len(record): record[i].first = record[j].first

\* While a key is stored, a device named in it holds a secret it trusts and
\* can go on from. So nobody is shut out of their own account by a crash.
SomebodyCanGoOn ==
  record # <<>> => \E d \in Current.locks:
    \/ secret[d] = Current.version
    \/ secret[d] > 0 /\ secret[d] < Current.version
       /\ (pending[d].on /\ pending[d].to = Current)

\* A device that was shut out is named in no later record, unless it was let
\* in again, and does not know a later secret.
ShutOutStaysOut == \A d \in Devices:
  removed[d] > 0 => /\ d \notin Current.locks
                    /\ secret[d] < Current.version

\* The device decides on nothing older than what it has accepted.
NeverDecidesOnOlder == \A d \in Devices: view[d] = seen[d]

\* A vault without the mark is locked to a code the service has held.
UnmarkedMeansStored == \A d \in Devices:
  part = "codes" /\ code[d] > 0 /\ ~mark[d] =>
    \E i \in 1..Len(record): record[i].recovery = code[d]

\* A marked vault keeps the code the person was just shown.
NewCodeIsKept == \A d \in Devices: mark[d] => code[d] = made[d]
====
