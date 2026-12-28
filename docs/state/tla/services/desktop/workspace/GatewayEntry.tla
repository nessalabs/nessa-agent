---- MODULE GatewayEntry ----
\* The connection half of one remote gateway entry in the Desktop
\* registry. The entry's version names its current mount: the connection
\* source it made last. Inside a mount the source retries on its own
\* clock, and each client it makes is unsubscribed when the next one is
\* bound, so a mount speaks with one voice. Every mount the entry made
\* before can still speak at any time: open again, reconnect, close, or be
\* refused. The reducer applies a connection event only when it carries
\* the current version, and no event moves a refused entry. The cloud's
\* lookups, wakes and sleeps are CloudBoxFind's; here they appear only as
\* the steps that end in a new mount or park the entry.
EXTENDS Naturals, Sequences
CONSTANTS MaxGen

Phases == {"Connecting", "Connected", "Lost", "Busy", "Parked", "Refused",
           "WrongGateway"}
\* Lost: the mount cannot connect (CloudBoxFind's Lost, Silent and
\* WakeFailed, which keep trying). Busy: a wake or sleep is carried out
\* (Waking, Stopping). Parked: asleep or ended (Asleep, Gone); its mount
\* is closed.
Trying == {"Connecting", "Connected", "Lost"}
Events == {"connected", "reconnecting", "lost", "authRefused", "wrong_gateway"}

\* mounts: the version each mount made so far carries, oldest first; the
\* last is the current mount. linked: the current mount's last word was
\* that it is connected, which the reducer keeps while a stop is carried
\* out. fresh, refusal: ghosts for the rules below.
VARIABLES phase, gen, mounts, linked, fresh, refusal
vars == <<phase, gen, mounts, linked, fresh, refusal>>

\* A gateway restored without its credential starts refused.
Init == /\ phase \in {"Connecting", "Refused"} /\ gen = 0 /\ mounts = <<0>>
        /\ linked = FALSE /\ fresh = FALSE /\ refusal = IF phase = "Refused" THEN "auth" ELSE "none"

\* A new mount, and with it a new version.
Remount == /\ gen < MaxGen /\ gen' = gen + 1 /\ phase' = "Connecting"
           /\ mounts' = Append(mounts, gen + 1)

\* What connection event a does. byNewest: it came from the current mount.
Apply(a, byNewest) ==
  CASE a = "connected" /\ phase \in Trying ->
         /\ phase' = "Connected" /\ linked' = TRUE /\ fresh' = byNewest
         /\ UNCHANGED <<gen, mounts, refusal>>
    [] a = "reconnecting" /\ phase = "Connected" ->
         phase' = "Connecting" /\ linked' = FALSE /\ UNCHANGED <<gen, mounts, fresh, refusal>>
    [] a = "lost" /\ phase \in {"Connecting", "Connected"} ->
         phase' = "Lost" /\ linked' = FALSE /\ UNCHANGED <<gen, mounts, fresh, refusal>>
    [] a = "authRefused" /\ phase \in Trying ->
         /\ phase' = "Refused" /\ refusal' = "auth" /\ linked' = FALSE
         /\ UNCHANGED <<gen, mounts, fresh>>
    [] a = "wrong_gateway" /\ phase \in Trying ->
         /\ phase' = "WrongGateway" /\ refusal' = "identity" /\ linked' = FALSE
         /\ UNCHANGED <<gen, mounts, fresh>>
    \* While a wake or sleep is carried out, refused credentials stop the
    \* mount and wait for the cloud's answer; any other word is only kept.
    [] a = "authRefused" /\ phase = "Busy" ->
         refusal' = "auth" /\ linked' = FALSE /\ UNCHANGED <<phase, gen, mounts, fresh>>
    [] phase = "Busy" ->
         /\ linked' = (a = "connected")
         /\ fresh' = IF a = "connected" THEN byNewest ELSE fresh
         /\ UNCHANGED <<phase, gen, mounts, refusal>>
    [] OTHER -> UNCHANGED vars

Current(g) == g = gen

\* A mount reports its connection; only the current one may change the row.
MountSays ==
  \E m \in 1..Len(mounts), a \in Events:
    IF Current(mounts[m]) THEN Apply(a, m = Len(mounts)) ELSE UNCHANGED vars

\* The cloud half: a lost mount starts a wake or sleep, or parks.
CloudStarts ==
  /\ phase = "Lost" /\ \E p \in {"Busy", "Parked"}: phase' = p
  /\ UNCHANGED <<gen, mounts, linked, fresh, refusal>>

\* The wake or sleep answers: woken, or a failed sleep whose mount
\* dropped, opens a new mount; a failed sleep whose mount stayed connected
\* keeps it; a failed wake keeps trying the current one; a sleep parks.
\* Credentials refused meanwhile end every answer in Refused.
CloudAnswers ==
  \/ Remount /\ linked' = FALSE /\ fresh' = FALSE /\ UNCHANGED refusal
  \/ linked /\ phase' = "Connected" /\ UNCHANGED <<gen, mounts, linked, fresh, refusal>>
  \/ phase' \in {"Lost", "Parked"} /\ UNCHANGED <<gen, mounts, linked, fresh, refusal>>

CloudEnds ==
  /\ phase = "Busy"
  /\ IF refusal = "auth"
     THEN phase' = "Refused" /\ UNCHANGED <<gen, mounts, linked, fresh, refusal>>
     ELSE CloudAnswers

\* The person. Wake and Reconnect clear a wrong gateway; refused
\* credentials only end with pairing again, which is a new entry.
PressWake ==
  /\ phase \in Phases \ {"Busy", "Refused"}
  /\ phase' = "Busy" /\ refusal' = IF refusal = "identity" THEN "none" ELSE refusal
  /\ UNCHANGED <<gen, mounts, linked, fresh>>

PressSleep ==
  /\ phase \in Trying /\ phase' = "Busy"
  /\ UNCHANGED <<gen, mounts, linked, fresh, refusal>>

\* Reconnect, or a new address saved: a new mount.
PressReconnect ==
  /\ phase \notin {"Refused", "Busy"}
  /\ Remount /\ refusal' = IF refusal = "identity" THEN "none" ELSE refusal
  /\ linked' = FALSE /\ fresh' = FALSE

Next == MountSays \/ CloudStarts \/ CloudEnds \/ PressWake \/ PressSleep \/ PressReconnect

Spec == Init /\ [][Next]_vars

----------------------------------------------------------------------------
TypeOK == /\ phase \in Phases /\ gen \in 0..MaxGen /\ mounts \in Seq(0..MaxGen)
          /\ linked \in BOOLEAN /\ fresh \in BOOLEAN /\ refusal \in {"none", "auth", "identity"}

\* No event moves a refused entry: refused credentials stay refused until
\* the gateway is paired again, and a wrong gateway until the person
\* presses Wake or Reconnect.
RefusalHolds == /\ refusal = "auth" => phase \in {"Refused", "Busy"}
                /\ refusal = "identity" => phase = "WrongGateway"

\* The row says Connected only for the current mount's connection, never
\* for an older one that opened again on its own.
ShowsNewest == phase = "Connected" => fresh
====
