@id("guest_call.methods")
permit (
    principal is NessaGuest::Guest,
    action == NessaGuest::Action::"call",
    resource is NessaGuest::Method
)
when {
    principal.active &&
    [
        "conversation.read",
        "conversation.readEarlier",
        "conversation.peek",
        "conversation.observe",
        "conversation.subscribe",
        "conversation.subscribeEvents",
        "conversation.unsubscribe",
        "conversation.receipt",
        "conversation.messageStatus",
        "conversation.message",
        "conversation.send",
        "conversation.steer",
        "conversation.stop",
        "conversation.answer",
        "conversation.answerQuestion",
        "conversation.permissionReview",
        "conversation.questionReview",
        "conversation.decisions",
        "artifact.read",
        "share.received",
        "guest.refresh"
    ].contains(resource.name)
};
