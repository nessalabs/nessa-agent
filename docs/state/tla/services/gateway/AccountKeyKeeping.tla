---- MODULE AccountKeyKeeping ----
\* The one account key record a service keeps for a person, and what the
\* person's devices save about it. A device decides on the newest record it
\* accepted and names its revision, and the service takes a change only for the
\* revision it was decided on. A change is not saved on the device: after a
\* crash or a lost answer the device reads the record again. It finds its own
\* change there or decides anew. Only the first secret is saved before it is
\* sent, because no earlier key can lead to it.
\* The service can keep every change it was sent, stored or not, and show it to
\* anyone. So a device can know the secret of every change that names it.
\* A device trusts only secrets it made, was let in with, or reached through
\* the signed chain from one it trusts. Any read can be old: a service can
\* hide newer records, and a device never goes back, also after it was shut out.
\* Each computer's vault is locked to a recovery code. A new code is made on
\* one computer. Its vault keeps a mark until the service holds the lock for
\* the new code and no longer the old one.
\* After any change the artifact keys are locked again. A device remembers for
\* which revision it finished that.
EXTENDS Naturals, Sequences

CONSTANTS MaxRevision, MaxCode, MaxSecret

Devices == {"one", "two", "three"}

SaveTheFirstSecret == TRUE
NewSecretForEachRemoval == TRUE
NameTheRevision == TRUE
NeverGoBack == TRUE
RememberWhenShutOut == TRUE
JoinOnce == TRUE
ClearOnlyWhenStored == TRUE
KeepNewCodeOverStored == TRUE
RemovalMakesANewKey == TRUE
FinishWhatWasStarted == TRUE
NewDeviceChecksKeys == TRUE

VARIABLES
  record,   \* every record the service ever held, the last one current
  sent,     \* every change a device sent
  secrets,  \* how many secrets were ever made
  first,    \* the secret a device made for the first key and saved
  secret,   \* the newest account secret each device holds and trusts, 0 none
  seen,     \* the highest revision each device accepted
  top,      \* the highest revision it ever accepted, only to state a rule
  view,     \* the revision a device decides on, 0 while it is not in
  code,     \* the recovery code each vault is locked to
  mark,     \* the vault's "needs locking again"
  codes,    \* how many codes were ever made
  made,     \* the last code made on each computer, only to state a rule
  run,      \* the revision a device is locking artifact keys for
  settled,  \* the revision it finished that for
  keysFor,  \* the revision the artifact keys are locked for
  part      \* what this run looks at, chosen once so each part stays small
vars == <<record, sent, secrets, first, secret, seen, top, view, code, mark,
          codes, made, run, settled, keysFor, part>>

Parts == {"devices", "codes", "removals", "keys"}
Nothing == [version |-> 0, secret |-> 0, locks |-> {}, recovery |-> 0]
Current == IF record = <<>> THEN Nothing ELSE record[Len(record)]
At(revision) == IF revision = 0 THEN Nothing ELSE record[revision]

\* Who does something in each part. The others only hold what they are given.
Acting ==
  CASE part = "removals" -> {"one"}
    [] OTHER -> {"one", "two"}

TypeOK ==
  /\ Len(record) \in 0..MaxRevision
  /\ \A i \in 1..Len(record):
       /\ record[i].version \in 1..MaxRevision
       /\ record[i].secret \in 1..MaxSecret
       /\ record[i].locks \subseteq Devices
       /\ record[i].recovery \in 1..MaxCode
  /\ secrets \in 0..MaxSecret
  /\ first \in [Devices -> 0..MaxSecret]
  /\ secret \in [Devices -> 0..MaxSecret]
  /\ seen \in [Devices -> 0..MaxRevision]
  /\ top \in [Devices -> 0..MaxRevision]
  /\ view \in [Devices -> 0..MaxRevision]
  /\ code \in [Devices -> 0..MaxCode]
  /\ mark \in [Devices -> BOOLEAN]
  /\ codes \in 0..MaxCode
  /\ made \in [Devices -> 0..MaxCode]
  /\ run \in [Devices -> 0..MaxRevision]
  /\ settled \in [Devices -> 0..MaxRevision]
  /\ keysFor \in 0..MaxRevision
  /\ part \in Parts

Started == [version |-> 1, secret |-> 1, locks |-> Devices, recovery |-> 1]
StartsIn == IF part = "removals" THEN Devices
            ELSE IF part = "keys" THEN {"one"} ELSE {}

Init ==
  /\ part \in Parts
  /\ record = IF StartsIn = {} THEN <<>> ELSE <<[Started EXCEPT !.locks = StartsIn]>>
  /\ sent = {}
  /\ secrets = IF StartsIn = {} THEN 0 ELSE 1
  /\ first = [d \in Devices |-> 0]
  /\ secret = [d \in Devices |-> IF d \in StartsIn THEN 1 ELSE 0]
  /\ seen = [d \in Devices |-> IF d \in StartsIn THEN 1 ELSE 0]
  /\ top = seen
  /\ view = seen
  /\ code = [d \in Devices |-> IF part = "codes" THEN 0 ELSE 1]
  /\ mark = [d \in Devices |-> FALSE]
  /\ made = [d \in Devices |-> 0]
  /\ codes = IF part = "codes" THEN 0 ELSE MaxCode
  /\ run = [d \in Devices |-> 0]
  /\ settled = seen
  /\ keysFor = IF StartsIn = {} THEN 0 ELSE 1

In(d) == secret[d] > 0 /\ view[d] > 0
Send(base, to) == sent' = sent \cup {[base |-> base, to |-> to]}
\* The secrets a device was handed because it was still in, by any change the
\* service was sent. Letting it in is a choice of the person, so it is not here.
Handed(d) == {change.to.secret : change \in
  {one \in sent : one.base > 0 /\ d \in At(one.base).locks /\ d \in one.to.locks}}

keep_device == <<first, secret, seen, top, view>>
keep_codes == <<code, mark, codes, made>>
keep_keys == <<run, settled, keysFor>>

\* A new recovery code, made on this computer. The old one opens this vault
\* no longer.
NewCode(d) ==
  /\ codes < MaxCode
  /\ codes' = codes + 1
  /\ code' = [code EXCEPT ![d] = codes + 1]
  /\ mark' = [mark EXCEPT ![d] = TRUE]
  /\ made' = [made EXCEPT ![d] = codes + 1]
  /\ UNCHANGED <<record, sent, secrets, keep_device, keep_keys, part>>

\* The first key of the account. Trying again uses the secret that was saved.
MakeFirst(d) ==
  /\ secret[d] = 0
  /\ seen[d] = 0
  /\ code[d] > 0
  /\ part = "codes" => d = "one"
  /\ LET new == IF first[d] > 0 THEN first[d] ELSE secrets + 1 IN
       /\ new <= MaxSecret
       /\ secrets' = IF new > secrets THEN new ELSE secrets
       /\ first' = [first EXCEPT ![d] = new]
       /\ Send(0, [version |-> 1, secret |-> new, locks |-> {d}, recovery |-> code[d]])
  /\ UNCHANGED <<record, secret, seen, top, view, keep_codes, keep_keys, part>>

\* The device reads the first record and finds the key it made, or another's.
FindsFirst(d) ==
  /\ first[d] > 0
  /\ record # <<>>
  /\ first' = [first EXCEPT ![d] = 0]
  /\ IF record[1].secret = first[d]
     THEN /\ secret' = [secret EXCEPT ![d] = first[d]]
          /\ seen' = [seen EXCEPT ![d] = 1]
          /\ top' = [top EXCEPT ![d] = 1]
          /\ view' = [view EXCEPT ![d] = 1]
     ELSE UNCHANGED <<secret, seen, top, view>>
  /\ UNCHANGED <<record, sent, secrets, keep_codes, keep_keys, part>>

\* The device that lets another in, after the approval said yes.
LetIn(d) ==
  /\ part \in {"devices", "codes"}
  /\ In(d)
  /\ \E other \in Acting \ At(view[d]).locks:
       Send(view[d], [At(view[d]) EXCEPT !.locks = @ \cup {other}])
  /\ UNCHANGED <<record, secrets, keep_device, keep_codes, keep_keys, part>>

\* Shutting a lost device out makes a new account secret.
Remove(d) ==
  /\ part \in {"devices", "removals"}
  /\ In(d)
  /\ At(view[d]).version < MaxRevision
  /\ \E other \in At(view[d]).locks \ {d}:
       LET before == {change \in sent : change.to.version = At(view[d]).version + 1}
           again == ~NewSecretForEachRemoval /\ before # {}
           new == IF ~RemovalMakesANewKey THEN secret[d]
                  ELSE IF again THEN (CHOOSE change \in before : TRUE).to.secret
                  ELSE secrets + 1 IN
         /\ new <= MaxSecret
         /\ secrets' = IF new > secrets THEN new ELSE secrets
         /\ Send(view[d], [At(view[d]) EXCEPT !.version = @ + 1, !.secret = new,
                                              !.locks = @ \ {other}])
  /\ UNCHANGED <<record, keep_device, keep_codes, keep_keys, part>>

LockForNewCode(d) ==
  /\ In(d)
  /\ mark[d]
  /\ At(view[d]).recovery # code[d]
  /\ Send(view[d], [At(view[d]) EXCEPT !.recovery = code[d]])
  /\ mark' = [mark EXCEPT ![d] = ClearOnlyWhenStored]
  /\ UNCHANGED <<record, secrets, keep_device, code, codes, made, keep_keys, part>>

\* The service stores a change it was sent, now or much later, or never.
Arrives(change) ==
  /\ change.base = Len(record) \/ (~NameTheRevision /\ change.base < Len(record))
  /\ Len(record) < MaxRevision
  /\ \A i \in 1..Len(record): record[i] # change.to
  /\ record' = Append(record, change.to)
  /\ UNCHANGED <<sent, secrets, keep_device, keep_codes, keep_keys, part>>

\* A read of any record the service cares to show. A device that is in follows
\* it when it is named there. Otherwise it was shut out, drops the secret, and
\* remembers how far it had come.
Reads(d, revision) ==
  /\ In(d)
  /\ revision > seen[d] \/ (~NeverGoBack /\ revision < seen[d])
  /\ LET named == d \in record[revision].locks IN
       /\ secret' = [secret EXCEPT ![d] = IF named THEN record[revision].secret ELSE 0]
       /\ view' = [view EXCEPT ![d] = IF named THEN revision ELSE 0]
       /\ seen' = [seen EXCEPT ![d] =
            IF named \/ RememberWhenShutOut
            THEN (IF revision > @ THEN revision ELSE @) ELSE 0]
       /\ top' = [top EXCEPT ![d] = IF revision > @ THEN revision ELSE @]
       /\ settled' = [settled EXCEPT ![d] = IF named THEN @ ELSE 0]
  /\ UNCHANGED <<record, sent, secrets, first, keep_codes, run, keysFor, part>>

\* A device that was let in, after both screens were confirmed. The approval
\* is its own model; what it gives is a trusted secret. It counts once.
Joins(d, revision) ==
  /\ part # "removals"
  /\ first[d] = 0
  /\ d \in record[revision].locks
  /\ d \notin record[1].locks
  /\ \/ ~In(d) /\ revision > seen[d]
     \/ ~JoinOnce /\ In(d) /\ revision < seen[d]
  /\ secret' = [secret EXCEPT ![d] = record[revision].secret]
  /\ seen' = [seen EXCEPT ![d] = IF revision > @ THEN revision ELSE @]
  /\ top' = [top EXCEPT ![d] = IF revision > @ THEN revision ELSE @]
  /\ view' = [view EXCEPT ![d] = revision]
  /\ settled' = [settled EXCEPT ![d] = IF NewDeviceChecksKeys THEN 0 ELSE revision]
  /\ UNCHANGED <<record, sent, secrets, first, keep_codes, run, keysFor, part>>

\* A device that has the recovery code, and nothing else, starts from a record
\* no older than what it saw before.
Recovers(d, revision) ==
  /\ part = "devices"
  /\ ~In(d)
  /\ first[d] = 0
  /\ revision >= seen[d]
  /\ LET to == [record[revision] EXCEPT !.locks = @ \cup {d}] IN
       /\ d \notin record[revision].locks
       /\ Send(revision, to)
  /\ UNCHANGED <<record, secrets, keep_device, keep_codes, keep_keys, part>>

\* Reading back a record that has the lock for this vault's code and only it.
ClearMark(d) ==
  /\ mark[d]
  /\ In(d)
  /\ At(view[d]).recovery = code[d]
  /\ mark' = [mark EXCEPT ![d] = FALSE]
  /\ UNCHANGED <<record, sent, secrets, keep_device, code, codes, made, keep_keys, part>>

\* The person's one code changed on another computer.
TakePersonsCode(d) ==
  /\ part = "codes"
  /\ KeepNewCodeOverStored => ~mark[d]
  /\ In(d)
  /\ At(view[d]).recovery # code[d]
  /\ code' = [code EXCEPT ![d] = At(view[d]).recovery]
  /\ UNCHANGED <<record, sent, secrets, keep_device, mark, codes, made, keep_keys, part>>

\* Any change to the record made elsewhere, for the part about artifact keys.
OtherChange ==
  /\ part = "keys"
  /\ Len(record) < MaxRevision
  /\ secrets < MaxSecret
  /\ secrets' = secrets + 1
  /\ record' = Append(record, [Current EXCEPT !.version = @ + 1, !.secret = secrets + 1,
                                             !.locks = {"one", "two"}])
  /\ UNCHANGED <<sent, keep_device, keep_codes, keep_keys, part>>

StartsLockingKeys(d) ==
  /\ part = "keys"
  /\ In(d)
  /\ settled[d] # view[d]
  /\ run[d] = 0
  /\ run' = [run EXCEPT ![d] = view[d]]
  /\ UNCHANGED <<record, sent, secrets, keep_device, keep_codes, settled, keysFor, part>>

FinishesLockingKeys(d) ==
  /\ run[d] > 0
  /\ keysFor' = IF run[d] > keysFor THEN run[d] ELSE keysFor
  /\ settled' = [settled EXCEPT ![d] =
       IF ~In(d) THEN @ ELSE IF FinishWhatWasStarted THEN run[d] ELSE view[d]]
  /\ run' = [run EXCEPT ![d] = 0]
  /\ UNCHANGED <<record, sent, secrets, keep_device, keep_codes, part>>

\* What was not saved is gone.
Crash(d) ==
  /\ ~SaveTheFirstSecret
  /\ first[d] > 0
  /\ first' = [first EXCEPT ![d] = 0]
  /\ UNCHANGED <<record, sent, secrets, secret, seen, top, view, keep_codes, keep_keys, part>>

Next ==
  \/ OtherChange
  \/ \E change \in sent: Arrives(change)
  \/ \E d \in Acting:
       \/ NewCode(d)
       \/ MakeFirst(d)
       \/ FindsFirst(d)
       \/ LetIn(d)
       \/ Remove(d)
       \/ LockForNewCode(d)
       \/ ClearMark(d)
       \/ TakePersonsCode(d)
       \/ StartsLockingKeys(d)
       \/ FinishesLockingKeys(d)
       \/ Crash(d)
       \/ \E revision \in 1..Len(record):
            Reads(d, revision) \/ Joins(d, revision) \/ Recovers(d, revision)

Spec == Init /\ [][Next]_vars

\* Must be reachable: each is checked by a probe that expects it to break.
NeverRemoved == part = "devices" => \A i \in 1..Len(record): record[i].version = 1
NeverSettled == ~(part = "codes" /\ \A d \in Acting: In(d) /\ ~mark[d] /\ code[d] = 2)
NeverRecovered == ~(part = "devices" /\ \E change \in sent: change.base > 0
                    /\ \E d \in Devices: d \in change.to.locks /\ ~In(d) /\ seen[d] > 0)

\* Two devices making the first key at once end with one key.
OneFirstKey == \A i, j \in 1..Len(record):
  record[i].version = record[j].version => record[i].secret = record[j].secret

\* While a key is stored, a device named in it can open it: it trusts a secret
\* the signed chain leads on from, or finds the first one it saved.
SomebodyCanGoOn ==
  record # <<>> /\ part \in {"devices", "removals"} =>
    \E d \in Current.locks: In(d) \/ first[d] = record[1].secret

\* A device the newest record does not name never got its secret, not even
\* from a change the service kept and never stored.
ShutOutStaysOut == \A d \in Devices \ Current.locks: 
  (\E i \in 1..Len(record): d \in record[i].locks) => Current.secret \notin Handed(d)

\* A device decides on nothing older than what it has accepted.
NeverDecidesOnOlder == \A d \in Devices: In(d) => view[d] = seen[d]

\* Being shut out does not make a device forget how far it had come.
NeverForgetsHowFar == \A d \in Devices: seen[d] = top[d]

\* A vault without the mark is locked to a code the service has held.
UnmarkedMeansStored == \A d \in Devices:
  part = "codes" /\ code[d] > 0 /\ ~mark[d] =>
    \E i \in 1..Len(record): record[i].recovery = code[d]

\* A marked vault keeps the code the person was just shown.
NewCodeIsKept == \A d \in Devices: mark[d] => code[d] = made[d]

\* A device that says it finished has seen the keys locked for that record.
SettledMeansLocked == \A d \in Devices: part = "keys" => settled[d] <= keysFor
====
