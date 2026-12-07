---- MODULE DraftLeaseAndApproval ----
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS Editors, Leads, Rides, Drivers, Cap

ASSUME Editors \cap Leads = {} \/ TRUE
ASSUME Cap \in Nat /\ Cap >= 1

VARIABLES
  draftStatus,    \* "none" | "draft" | "pending_approval" | "approved" | "returned"
  lockHolder,     \* "none" \cup Editors
  activeLeases,   \* SUBSET Editors (explicitly detects dual-holder bugs!)
  leaseActive,    \* BOOLEAN
  draftAssigned,  \* [Rides -> {"none"} \cup Drivers]
  liveAssigned,   \* [Rides -> {"none"} \cup Drivers]
  driverSeatsUsed \* [Drivers -> 0..Cap]

vars == <<draftStatus, lockHolder, activeLeases, leaseActive, draftAssigned, liveAssigned, driverSeatsUsed>>

TypeOK ==
  /\ draftStatus \in {"none", "draft", "pending_approval", "approved", "returned"}
  /\ lockHolder \in ({"none"} \cup Editors)
  /\ activeLeases \subseteq Editors
  /\ leaseActive \in BOOLEAN
  /\ draftAssigned \in [Rides -> ({"none"} \cup Drivers)]
  /\ liveAssigned \in [Rides -> ({"none"} \cup Drivers)]
  /\ driverSeatsUsed \in [Drivers -> 0..Cap]

Init ==
  /\ draftStatus = "none"
  /\ lockHolder = "none"
  /\ activeLeases = {}
  /\ leaseActive = FALSE
  /\ draftAssigned = [r \in Rides |-> "none"]
  /\ liveAssigned = [r \in Rides |-> "none"]
  /\ driverSeatsUsed = [d \in Drivers |-> 0]

CreateOrLock(e) ==
  /\ e \in Editors
  /\ (~leaseActive \/ lockHolder = e)
  /\ activeLeases \subseteq {e}
  /\ draftStatus \in {"none", "draft", "returned"}
  /\ draftStatus' = "draft"
  /\ lockHolder' = e
  /\ activeLeases' = {e}
  /\ leaseActive' = TRUE
  /\ UNCHANGED <<draftAssigned, liveAssigned, driverSeatsUsed>>

TakeoverAfterExpiry(e) ==
  /\ e \in Editors
  /\ ~leaseActive
  /\ activeLeases = {}
  /\ draftStatus \in {"draft", "returned"}
  /\ lockHolder' = e
  /\ activeLeases' = {e}
  /\ leaseActive' = TRUE
  /\ UNCHANGED <<draftStatus, draftAssigned, liveAssigned, driverSeatsUsed>>

EditDraft(e, r, d) ==
  /\ e \in Editors
  /\ draftStatus \in {"draft", "returned"}
  /\ leaseActive /\ lockHolder = e /\ e \in activeLeases
  /\ d \in ({"none"} \cup Drivers)
  /\ LET nextAssigned == [draftAssigned EXCEPT ![r] = d]
     IN /\ (d # "none" => Cardinality({x \in Rides : nextAssigned[x] = d}) <= Cap)
        /\ draftAssigned' = nextAssigned
  /\ UNCHANGED <<draftStatus, lockHolder, activeLeases, leaseActive, liveAssigned, driverSeatsUsed>>

ExpireLease ==
  /\ leaseActive
  /\ leaseActive' = FALSE
  /\ activeLeases' = {}
  /\ lockHolder' = "none"
  /\ UNCHANGED <<draftStatus, draftAssigned, liveAssigned, driverSeatsUsed>>

RequestApproval(e) ==
  /\ e \in Editors
  /\ draftStatus \in {"draft", "returned"}
  /\ (~leaseActive \/ lockHolder = e)
  /\ draftStatus' = "pending_approval"
  /\ leaseActive' = FALSE
  /\ activeLeases' = {}
  /\ lockHolder' = "none"
  /\ UNCHANGED <<draftAssigned, liveAssigned, driverSeatsUsed>>

Approve(l) ==
  /\ l \in Leads
  /\ draftStatus = "pending_approval"
  /\ ~leaseActive
  /\ activeLeases = {}
  /\ \A d \in Drivers :
       LET cnt == Cardinality({r \in Rides : draftAssigned[r] = d})
       IN cnt <= Cap
  /\ liveAssigned' = draftAssigned
  /\ driverSeatsUsed' = [d \in Drivers |-> Cardinality({r \in Rides : draftAssigned[r] = d})]
  /\ draftStatus' = "approved"
  /\ lockHolder' = "none"
  /\ activeLeases' = {}
  /\ leaseActive' = FALSE
  /\ UNCHANGED <<draftAssigned>>

ReturnDraft(l) ==
  /\ l \in Leads
  /\ draftStatus = "pending_approval"
  /\ draftStatus' = "returned"
  /\ UNCHANGED <<lockHolder, activeLeases, leaseActive, draftAssigned, liveAssigned, driverSeatsUsed>>

Next ==
  \/ \E e \in Editors : CreateOrLock(e)
  \/ \E e \in Editors : TakeoverAfterExpiry(e)
  \/ \E e \in Editors, r \in Rides, d \in ({"none"} \cup Drivers) : EditDraft(e, r, d)
  \/ ExpireLease
  \/ \E e \in Editors : RequestApproval(e)
  \/ \E l \in Leads : Approve(l)
  \/ \E l \in Leads : ReturnDraft(l)

AtMostOneActiveLease ==
  /\ Cardinality(activeLeases) <= 1
  /\ leaseActive => (lockHolder \in Editors /\ activeLeases = {lockHolder})
  /\ (~leaseActive) => activeLeases = {}

ApprovedNeverHeldLocked ==
  (draftStatus = "approved") => (~leaseActive /\ lockHolder = "none" /\ activeLeases = {})

NoOverbookOnApply ==
  \A d \in Drivers : driverSeatsUsed[d] <= Cap

Spec == Init /\ [][Next]_vars
====
