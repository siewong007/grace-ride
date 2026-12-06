---- MODULE DraftLeaseAndApproval ----
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS Editors, Leads, Rides, Drivers, Cap

ASSUME Editors \cap Leads = {} \/ TRUE
ASSUME Cap \in Nat /\ Cap >= 1

VARIABLES
  draftStatus,    \* "none" | "draft" | "pending_approval" | "approved" | "returned"
  lockHolder,     \* "none" \cup Editors
  leaseActive,    \* BOOLEAN
  draftAssigned,  \* [Rides -> {"none"} \cup Drivers]
  liveAssigned,   \* [Rides -> {"none"} \cup Drivers]
  driverSeatsUsed \* [Drivers -> 0..Cap]

vars == <<draftStatus, lockHolder, leaseActive, draftAssigned, liveAssigned, driverSeatsUsed>>

TypeOK ==
  /\ draftStatus \in {"none", "draft", "pending_approval", "approved", "returned"}
  /\ lockHolder \in ({"none"} \cup Editors)
  /\ leaseActive \in BOOLEAN
  /\ draftAssigned \in [Rides -> ({"none"} \cup Drivers)]
  /\ liveAssigned \in [Rides -> ({"none"} \cup Drivers)]
  /\ driverSeatsUsed \in [Drivers -> 0..Cap]

Init ==
  /\ draftStatus = "none"
  /\ lockHolder = "none"
  /\ leaseActive = FALSE
  /\ draftAssigned = [r \in Rides |-> "none"]
  /\ liveAssigned = [r \in Rides |-> "none"]
  /\ driverSeatsUsed = [d \in Drivers |-> 0]

CreateOrLock(e) ==
  /\ e \in Editors
  /\ (~leaseActive \/ lockHolder = e)
  /\ draftStatus \in {"none", "draft", "returned"}
  /\ draftStatus' = "draft"
  /\ lockHolder' = e
  /\ leaseActive' = TRUE
  /\ UNCHANGED <<draftAssigned, liveAssigned, driverSeatsUsed>>

EditDraft(e, r, d) ==
  /\ e \in Editors
  /\ draftStatus \in {"draft", "returned"}
  /\ leaseActive /\ lockHolder = e
  /\ d \in ({"none"} \cup Drivers)
  /\ (IF d = "none" THEN TRUE ELSE driverSeatsUsed[d] < Cap)
  /\ draftAssigned' = [draftAssigned EXCEPT ![r] = d]
  /\ UNCHANGED <<draftStatus, lockHolder, leaseActive, liveAssigned, driverSeatsUsed>>

ExpireLease ==
  /\ leaseActive
  /\ leaseActive' = FALSE
  /\ lockHolder' = "none"
  /\ UNCHANGED <<draftStatus, draftAssigned, liveAssigned, driverSeatsUsed>>

RequestApproval(e) ==
  /\ e \in Editors
  /\ draftStatus \in {"draft", "returned"}
  /\ (~leaseActive \/ lockHolder = e)
  /\ draftStatus' = "pending_approval"
  /\ leaseActive' = FALSE
  /\ lockHolder' = "none"
  /\ UNCHANGED <<draftAssigned, liveAssigned, driverSeatsUsed>>

Approve(l) ==
  /\ l \in Leads
  /\ draftStatus = "pending_approval"
  /\ ~leaseActive
  /\ \A d \in Drivers :
       LET cnt == Cardinality({r \in Rides : draftAssigned[r] = d})
       IN cnt <= Cap
  /\ liveAssigned' = draftAssigned
  /\ driverSeatsUsed' = [d \in Drivers |-> Cardinality({r \in Rides : draftAssigned[r] = d})]
  /\ draftStatus' = "approved"
  /\ lockHolder' = "none"
  /\ leaseActive' = FALSE
  /\ UNCHANGED <<draftAssigned>>

ReturnDraft(l) ==
  /\ l \in Leads
  /\ draftStatus = "pending_approval"
  /\ draftStatus' = "returned"
  /\ UNCHANGED <<lockHolder, leaseActive, draftAssigned, liveAssigned, driverSeatsUsed>>

Next ==
  \/ \E e \in Editors : CreateOrLock(e)
  \/ \E e \in Editors, r \in Rides, d \in ({"none"} \cup Drivers) : EditDraft(e, r, d)
  \/ ExpireLease
  \/ \E e \in Editors : RequestApproval(e)
  \/ \E l \in Leads : Approve(l)
  \/ \E l \in Leads : ReturnDraft(l)

AtMostOneActiveLease == leaseActive => lockHolder \in Editors
ApprovedNeverHeldLocked == (draftStatus = "approved") => (~leaseActive /\ lockHolder = "none")
NoOverbookOnApply == \A d \in Drivers : driverSeatsUsed[d] <= Cap

Spec == Init /\ [][Next]_vars
====
