---- MODULE AuthorityKeyRotation -----------------------------------------------
\* Enterprise layer, E1: which key an organization trusts for its views.
\*
\* Two authority replicas R1 and R2 share one keyring in the deployment secret
\* store. Either can rotate: it reads the keyring, makes the next key, signs a
\* rotation from the key it read to the new one, and writes the keyring back,
\* keeping only the newest MaxKept rotations. A newer replica can take the
\* store's fence. Every view the authority signs carries the kept rotations,
\* oldest first; every view it ever signed can reach organization X again,
\* late and in any order. X pinned the first key when it joined. An attacker
\* holds every key X dropped and two keys of its own, and sends views and
\* rotations signed with them. A rotation's signature checks only under the
\* key it names as `from`. The order of revisions and the view's age are the
\* EnterpriseView model's; this model owns the key.
EXTENDS Integers, Sequences, FiniteSets, TLC

\* Design choices; a negative control is one edit.
KeyringCas == TRUE      \* FALSE: a replica writes the keyring without checking it moved
FenceChecked == TRUE    \* FALSE: a deposed replica's keyring write still lands
CheckSigner == TRUE     \* FALSE: a rotation is followed whatever key signed it
RememberDropped == TRUE \* FALSE: X forgets the keys it dropped when it judges "behind"
GapReported == TRUE     \* FALSE: a view past the kept chain reads as an unknown key

Replicas == {"R1", "R2"}
MaxGen == 3
MaxKept == 1
First == <<"R0", 1>>
E == <<"E", 0>>
F == <<"F", 0>>
Evil == {E, F}

VARIABLES
  key,          \* the keyring's current key                    owner: the secret store
  chain,        \* rotations the keyring keeps, oldest first    owner: the secret store
  fence,        \* the store's fence epoch                      owner: the secret store
  made,         \* ghost: every key the authority wrote
  signed,       \* ghost: every view the authority signed, as [key, chain]
  pc,           \* each replica's step                          owner: the replica
  readKey,      \* key each replica read                        owner: the replica
  epoch,        \* epoch each replica holds                     owner: the replica
  pinned,       \* X's pinned key                               owner: X's view cache
  dropped,      \* keys X followed a rotation away from         owner: X's view cache
  last,         \* X's last delivery: [kind, result]
  deposedWrote  \* ghost: a write landed under an epoch behind the fence

vars == <<key, chain, fence, made, signed, pc, readKey, epoch, pinned, dropped,
          last, deposedWrote>>

Gen(k) == k[2]
View(k, s) == [key |-> k, chain |-> s]
Rot(f, t, by) == [from |-> f, to |-> t, by |-> by]

Init ==
  /\ key = First
  /\ chain = <<>>
  /\ fence = 1
  /\ made = {First}
  /\ signed = {View(First, <<>>)}
  /\ pc = [r \in Replicas |-> "idle"]
  /\ readKey = [r \in Replicas |-> First]
  /\ epoch = [r \in Replicas |-> 1]
  /\ pinned = First
  /\ dropped = {}
  /\ last = [kind |-> "none", result |-> "none"]
  /\ deposedWrote = FALSE

Kept(s) == IF Len(s) > MaxKept THEN SubSeq(s, Len(s) - MaxKept + 1, Len(s)) ELSE s

Org == <<pinned, dropped, last>>
Authority == <<key, chain, fence, made, signed, pc, readKey, epoch, deposedWrote>>

Read(r) ==
  /\ pc[r] = "idle"
  /\ Gen(key) < MaxGen
  /\ pc' = [pc EXCEPT ![r] = "read"]
  /\ readKey' = [readKey EXCEPT ![r] = key]
  /\ UNCHANGED <<key, chain, fence, made, signed, epoch, deposedWrote>>
  /\ UNCHANGED Org

\* The replica makes the next key, signs a rotation from the key it read, and
\* writes the keyring back if nobody rotated since and its epoch still holds.
\* At most MaxGen keys are ever made, so a run without the check stays small.
\* The view it signs from then on carries the kept rotations.
Rotate(r) ==
  LET next == <<r, Gen(readKey[r]) + 1>>
      kept == Kept(Append(chain, Rot(readKey[r], next, readKey[r])))
  IN
  /\ pc[r] = "read"
  /\ KeyringCas => key = readKey[r]
  /\ FenceChecked => epoch[r] = fence
  /\ next \notin made
  /\ Cardinality(made) < MaxGen
  /\ key' = next
  /\ chain' = kept
  /\ made' = made \cup {next}
  /\ signed' = signed \cup {View(next, kept)}
  /\ deposedWrote' = (deposedWrote \/ epoch[r] < fence)
  /\ pc' = [pc EXCEPT ![r] = "idle"]
  /\ UNCHANGED <<fence, readKey, epoch>>
  /\ UNCHANGED Org

Moved(r) ==
  /\ pc[r] = "read"
  /\ (key # readKey[r] \/ epoch[r] < fence)
  /\ pc' = [pc EXCEPT ![r] = "idle"]
  /\ UNCHANGED <<key, chain, fence, made, signed, readKey, epoch, deposedWrote>>
  /\ UNCHANGED Org

Lead(r) ==
  /\ fence < 2
  /\ fence' = fence + 1
  /\ epoch' = [epoch EXCEPT ![r] = fence + 1]
  /\ UNCHANGED <<key, chain, made, signed, pc, readKey, deposedWrote>>
  /\ UNCHANGED Org

\* X follows each rotation, in order, that its `from` signed, that starts at
\* the key X pins and that ends at a key X never pinned; the key it leaves is
\* dropped.
Valid(rot) == CheckSigner => rot.by = rot.from

Follow(p, d, s) ==
  LET step[i \in 0..Len(s)] ==
        IF i = 0 THEN [p |-> p, d |-> d]
        ELSE IF Valid(s[i]) /\ s[i].from = step[i - 1].p
                /\ s[i].to \notin step[i - 1].d \cup {step[i - 1].p}
             THEN [p |-> s[i].to, d |-> step[i - 1].d \cup {step[i - 1].p}]
             ELSE step[i - 1]
  IN step[Len(s)]

Linked(v) ==
  /\ Len(v.chain) > 0
  /\ \A i \in 1..Len(v.chain) : v.chain[i].by = v.chain[i].from
  /\ \A i \in 1..Len(v.chain) - 1 : v.chain[i].to = v.chain[i + 1].from
  /\ v.chain[Len(v.chain)].to = v.key

Named(v) == {v.chain[i].from : i \in 1..Len(v.chain)} \cup {v.chain[i].to : i \in 1..Len(v.chain)}

\* X has fallen behind only when the view's chain is signed and linked to the
\* view's key and names no key X pins or ever dropped.
Behind(v, p, d) ==
  /\ Linked(v)
  /\ p \notin Named(v)
  /\ RememberDropped => d \cap Named(v) = {}

Receive(v, kind) ==
  LET s == Follow(pinned, dropped, v.chain)
  IN
  /\ pinned' = s.p
  /\ dropped' = s.d
  /\ last' = [kind |-> kind,
              result |-> IF v.key = s.p THEN "applied"
                         ELSE IF Behind(v, s.p, s.d)
                              THEN IF GapReported THEN "gap" ELSE "unknown"
                         ELSE "dropped"]
  /\ UNCHANGED Authority

DeliverCurrent == Receive(View(key, chain), "current")

DeliverOld == \E v \in signed : v # View(key, chain) /\ Receive(v, "old")

\* The attacker signs with a key X dropped or one of its own: a view with no
\* chain, a view of its key E with one rotation to E signed by any key it
\* holds, or a chain of its own keys, E to F signed by E, under a view F signed. It stops once X pins a
\* key the authority never made, which already breaks PinnedOnlyHonest.
Attacker == dropped \cup Evil

DeliverForged ==
  /\ pinned \in made
  /\ \/ \E by \in Attacker : Receive(View(by, <<>>), "forged")
     \/ \E by \in Attacker, f \in made \cup {F} :
          Receive(View(E, <<Rot(f, E, by)>>), "forged")
     \/ Receive(View(F, <<Rot(E, F, E)>>), "forged")

Next ==
  \/ \E r \in Replicas : Read(r) \/ Rotate(r) \/ Moved(r) \/ Lead(r)
  \/ DeliverCurrent \/ DeliverOld \/ DeliverForged

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ key \in made
  /\ pinned \in made \cup Evil
  /\ dropped \subseteq made \cup Evil
  /\ Len(chain) <= MaxKept

\* X only ever pins a key the authority made, and never one it dropped.
PinnedOnlyHonest == pinned \in made /\ pinned \notin dropped

\* The keyring never holds two keys for one generation.
OneKeyPerGeneration == \A a, b \in made : Gen(a) = Gen(b) => a = b

\* A replica that lost the fence never changes the keyring.
DeposedNeverRotates == ~deposedWrote

\* The kept rotations are one unbroken chain ending at the current key.
ChainLinked ==
  /\ Len(chain) > 0 => chain[Len(chain)].to = key
  /\ \A i \in 1..Len(chain) - 1 : chain[i].to = chain[i + 1].from

\* The authority's current view is never mistaken for a forgery.
CurrentViewNeverUnknown == last.kind = "current" => last.result # "unknown"

\* An honest view says "behind" only when X is further behind than the chain
\* reaches; an older view reaching X late never does.
GapOnlyPastTheChain ==
  (last.kind \in {"current", "old"} /\ last.result = "gap") =>
    \A k \in made : k \in {pinned} => Gen(key) - Gen(k) > MaxKept

OldViewNeverBehind == last.kind = "old" => last.result # "gap"

WitnessFollows == ~(last.result = "applied" /\ Gen(pinned) = MaxGen)
WitnessGap == ~(last.kind = "current" /\ last.result = "gap")
WitnessForgedDropped == ~(last.kind = "forged" /\ last.result = "dropped" /\ dropped # {})
WitnessForgedGap == ~(last.kind = "forged" /\ last.result = "gap")
WitnessOldDropped == ~(last.kind = "old" /\ last.result = "dropped" /\ dropped # {})
Witness == TRUE

====
