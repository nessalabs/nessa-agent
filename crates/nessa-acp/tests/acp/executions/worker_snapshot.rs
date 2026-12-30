use super::admitted_before_deadline;
use tokio::sync::mpsc;

#[test]
fn a_command_admitted_after_the_deadline_is_not_in_its_snapshot() {
    let (sender, mut queue) = mpsc::channel(4);
    sender.try_send("before").unwrap();
    sender.try_send("also before").unwrap();
    let admitted = queue.len();
    sender.try_send("after").unwrap();
    assert_eq!(
        admitted_before_deadline(&mut queue, admitted),
        vec!["before", "also before"]
    );
    assert_eq!(queue.try_recv().unwrap(), "after");
}
