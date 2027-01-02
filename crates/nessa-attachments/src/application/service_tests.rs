use super::DeliveryTally;

#[test]
fn an_accept_while_the_caller_is_waiting_is_counted() {
    let mut tally = DeliveryTally::new();
    tally.acknowledge();
    assert_eq!(tally.stop(), 1);
}

#[test]
fn a_late_accept_after_the_caller_stops_does_not_change_the_count() {
    let mut tally = DeliveryTally::new();
    assert_eq!(tally.stop(), 0);
    tally.acknowledge();
    assert_eq!(tally.stop(), 0);
}
