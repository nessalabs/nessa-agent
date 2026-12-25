use super::{Accepted, EnrollmentAccept, TcpEnrollmentAccept};
use socket2::SockRef;
use tokio::net::{TcpListener, TcpStream};

#[tokio::test]
async fn an_accepted_connection_asks_whether_a_silent_phone_is_still_there() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut accept = TcpEnrollmentAccept::new(listener);
    let address = accept.local_address().unwrap();
    let phone = TcpStream::connect(address).await.unwrap();
    let Accepted::Connection(stream) = accept.accept().await else {
        panic!("the phone was not accepted");
    };
    let socket = SockRef::from(&stream);
    assert!(socket.keepalive().unwrap());
    #[cfg(target_os = "linux")]
    {
        use std::time::Duration;
        assert_eq!(
            socket.tcp_keepalive_time().unwrap(),
            Duration::from_secs(60)
        );
        assert_eq!(
            socket.tcp_user_timeout().unwrap(),
            Some(Duration::from_secs(180))
        );
    }
    drop(phone);
}
