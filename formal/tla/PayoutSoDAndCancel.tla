---- MODULE PayoutSoDAndCancel ----
EXTENDS Naturals

CONSTANTS Actors, Claims, EventIds, TotalCents

VARIABLES
  eventCancelled, \* [EventIds -> BOOLEAN]
  claimCreator,   \* [Claims -> Actors]
  claimReviewer,  \* [Claims -> {"none"} \cup Actors]
  claimPayer,     \* [Claims -> {"none"} \cup Actors]
  claimStatus,    \* [Claims -> {"pending", "approved", "paid"}]
  claimEvent,     \* [Claims -> EventIds]
  payCount,       \* [Claims -> Nat]
  paidDuringCancel,\* BOOLEAN
  sharesSum       \* Nat

vars == <<eventCancelled, claimCreator, claimReviewer, claimPayer, claimStatus, claimEvent, payCount, paidDuringCancel, sharesSum>>

TypeOK ==
  /\ eventCancelled \in [EventIds -> BOOLEAN]
  /\ claimCreator \in [Claims -> Actors]
  /\ claimReviewer \in [Claims -> ({"none"} \cup Actors)]
  /\ claimPayer \in [Claims -> ({"none"} \cup Actors)]
  /\ claimStatus \in [Claims -> {"pending", "approved", "paid"}]
  /\ claimEvent \in [Claims -> EventIds]
  /\ payCount \in [Claims -> 0..1]
  /\ paidDuringCancel \in BOOLEAN
  /\ sharesSum \in Nat

Init ==
  /\ eventCancelled = [e \in EventIds |-> FALSE]
  /\ \E f \in [Claims -> Actors] : claimCreator = f
  /\ claimReviewer = [c \in Claims |-> "none"]
  /\ claimPayer = [c \in Claims |-> "none"]
  /\ claimStatus = [c \in Claims |-> "pending"]
  /\ \E g \in [Claims -> EventIds] : claimEvent = g
  /\ payCount = [c \in Claims |-> 0]
  /\ paidDuringCancel = FALSE
  /\ sharesSum = TotalCents

ApproveClaim(c, actor) ==
  /\ actor \in Actors
  /\ claimStatus[c] = "pending"
  /\ actor # claimCreator[c]
  /\ claimStatus' = [claimStatus EXCEPT ![c] = "approved"]
  /\ claimReviewer' = [claimReviewer EXCEPT ![c] = actor]
  /\ UNCHANGED <<eventCancelled, claimCreator, claimPayer, claimEvent, payCount, paidDuringCancel, sharesSum>>

PayClaim(c, payer) ==
  /\ payer \in Actors
  /\ claimStatus[c] = "approved"
  /\ ~eventCancelled[claimEvent[c]]
  /\ payer # claimCreator[c]
  /\ payer # claimReviewer[c]
  /\ claimStatus' = [claimStatus EXCEPT ![c] = "paid"]
  /\ claimPayer' = [claimPayer EXCEPT ![c] = payer]
  /\ payCount' = [payCount EXCEPT ![c] = @ + 1]
  /\ UNCHANGED <<eventCancelled, claimCreator, claimReviewer, claimEvent, paidDuringCancel, sharesSum>>

CancelEvent(e) ==
  /\ ~eventCancelled[e]
  /\ eventCancelled' = [eventCancelled EXCEPT ![e] = TRUE]
  /\ UNCHANGED <<claimCreator, claimReviewer, claimPayer, claimStatus, claimEvent, payCount, paidDuringCancel, sharesSum>>

Next ==
  \/ \E c \in Claims, a \in Actors : ApproveClaim(c, a)
  \/ \E c \in Claims, a \in Actors : PayClaim(c, a)
  \/ \E e \in EventIds : CancelEvent(e)

SoDEnforced ==
  \A c \in Claims :
    claimStatus[c] = "paid" =>
      (claimPayer[c] # claimCreator[c] /\ claimPayer[c] # claimReviewer[c] /\ claimReviewer[c] # claimCreator[c])

NoDoublePay ==
  \A c \in Claims : payCount[c] <= 1

NoPayOnCancelledEvent ==
  ~paidDuringCancel

ExactSenConservation ==
  sharesSum = TotalCents

Spec == Init /\ [][Next]_vars
====
