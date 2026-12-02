---------------------------- MODULE AppLocalCode ----------------------------
(* An installed app's own program runs on this computer only while this
   computer granted it, for the exact bytes that run. Nessa writes the grant
   (grants.json, pinned to the package digest); the app host reads it before
   it starts the program and watches it while the program runs. *)
EXTENDS Naturals

CONSTANTS Digests

None == "none"

VARIABLES
  installed,   \* the gateway lists the app
  digest,      \* the bytes the launcher holds
  grantedFor,  \* the digest grants.json grants local code for, or None
  revoking,    \* Nessa took the grant back and has not yet seen the app stop
  host,        \* "off" | "page" | "server": the app host and its program
  ran,         \* the digest the running host verified at its start
  credFile,    \* credential.json in the launcher
  keyLive      \* the gateway still accepts a credential issued to the app

vars == <<installed, digest, grantedFor, revoking, host, ran, credFile, keyLive>>

TypeOK ==
  /\ installed \in BOOLEAN
  /\ digest \in Digests
  /\ grantedFor \in Digests \cup {None}
  /\ revoking \in BOOLEAN
  /\ host \in {"off", "page", "server"}
  /\ ran \in Digests
  /\ credFile \in BOOLEAN
  /\ keyLive \in BOOLEAN

Init ==
  /\ installed = FALSE
  /\ digest \in Digests
  /\ grantedFor = None
  /\ revoking = FALSE
  /\ host = "off"
  /\ ran = digest
  /\ credFile = FALSE
  /\ keyLive = FALSE

(* The person pressed Install in this computer's dialog, which names the
   program: the bytes it named are granted. A running app is stopped
   before its new bytes are placed. *)
InstallHere(d) ==
  /\ ~revoking
  /\ host = "off"
  /\ installed' = TRUE
  /\ digest' = d
  /\ grantedFor' = d
  /\ UNCHANGED <<revoking, host, ran, credFile, keyLive>>

(* Installed or updated from another client: no dialog here, so whatever
   was granted stays pinned to the bytes it was granted for. *)
InstallElsewhere(d) ==
  /\ installed' = TRUE
  /\ digest' = d
  /\ UNCHANGED <<grantedFor, revoking, host, ran, credFile, keyLive>>

(* Settings switch on, then Yes in the same dialog. A running app is
   stopped first, so it starts again under the new grant. *)
Grant ==
  /\ installed
  /\ ~revoking
  /\ host = "off"
  /\ grantedFor' = digest
  /\ UNCHANGED <<installed, digest, revoking, host, ran, credFile, keyLive>>

(* Settings switch off: the grant goes first, then the app is stopped, its
   credential removed and revoked. *)
Revoke ==
  /\ installed
  /\ grantedFor /= None
  /\ grantedFor' = None
  /\ revoking' = TRUE
  /\ UNCHANGED <<installed, digest, host, ran, credFile, keyLive>>

(* The window may be opened again from the Dock meanwhile; with no grant it
   runs no program, so the credential can go whatever the window does. *)
FinishRevoke ==
  /\ revoking
  /\ host /= "server"
  /\ revoking' = FALSE
  /\ credFile' = FALSE
  /\ keyLive' = FALSE
  /\ UNCHANGED <<installed, digest, grantedFor, host, ran>>

(* A credential is handed only for bytes granted local code. *)
HandCredential ==
  /\ installed
  /\ ~revoking
  /\ grantedFor = digest
  /\ host = "off"
  /\ credFile' = TRUE
  /\ keyLive' = TRUE
  /\ UNCHANGED <<installed, digest, grantedFor, revoking, host, ran>>

Open ==
  /\ installed
  /\ host = "off"
  /\ host' = "page"
  /\ ran' = digest
  /\ UNCHANGED <<installed, digest, grantedFor, revoking, credFile, keyLive>>

(* The host starts the program only when the grant names the bytes it
   verified, and the credential is there. *)
StartProgram ==
  /\ host = "page"
  /\ grantedFor = ran
  /\ credFile
  /\ host' = "server"
  /\ UNCHANGED <<installed, digest, grantedFor, revoking, ran, credFile, keyLive>>

(* The host's watch sees the grant gone and ends the program and itself. *)
HostSeesRevoke ==
  /\ host = "server"
  /\ grantedFor /= ran
  /\ host' = "off"
  /\ UNCHANGED <<installed, digest, grantedFor, revoking, ran, credFile, keyLive>>

(* Turning the switch off stops the app, as Stop does. *)
StopForRevoke ==
  /\ revoking
  /\ host /= "off"
  /\ host' = "off"
  /\ UNCHANGED <<installed, digest, grantedFor, revoking, ran, credFile, keyLive>>

Stop ==
  /\ host /= "off"
  /\ host' = "off"
  /\ UNCHANGED <<installed, digest, grantedFor, revoking, ran, credFile, keyLive>>

(* Uninstall stops the app first, then removes the launcher and revokes. *)
Uninstall ==
  /\ installed
  /\ host = "off"
  /\ installed' = FALSE
  /\ grantedFor' = None
  /\ revoking' = FALSE
  /\ credFile' = FALSE
  /\ keyLive' = FALSE
  /\ UNCHANGED <<digest, host, ran>>

Next ==
  \/ \E d \in Digests : InstallHere(d) \/ InstallElsewhere(d)
  \/ Grant \/ Revoke \/ FinishRevoke \/ HandCredential
  \/ Open \/ StartProgram \/ HostSeesRevoke \/ StopForRevoke \/ Stop \/ Uninstall

Spec == Init /\ [][Next]_vars /\ WF_vars(HostSeesRevoke) /\ WF_vars(StopForRevoke) /\ WF_vars(FinishRevoke)

(* The program runs only for bytes that were granted, or in the short window
   after a revoke, before the host has seen it. *)
ProgramOnlyWhenGranted == host = "server" => (grantedFor = ran \/ revoking)

(* No credential sits on disk, and none is live, for code nobody granted. *)
CredentialOnlyWhenGranted ==
  (credFile \/ keyLive) => (grantedFor /= None \/ revoking)

UninstallLeavesNothing ==
  ~installed => /\ host = "off" /\ ~credFile /\ ~keyLive /\ grantedFor = None

RevokeTakesEffect == revoking ~> (host /= "server" /\ ~keyLive)
=============================================================================
