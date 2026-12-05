use std::{io, net::SocketAddr, os::fd::AsRawFd};

use tokio::net::{TcpSocket, TcpStream};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Dialer {
    pub mark: Option<u32>,
}

impl Dialer {
    pub async fn connect(self, address: SocketAddr) -> io::Result<TcpStream> {
        let socket = if address.is_ipv4() {
            TcpSocket::new_v4()?
        } else {
            TcpSocket::new_v6()?
        };
        if let Some(mark) = self.mark {
            let value = mark as libc::c_int;
            let result = unsafe {
                libc::setsockopt(
                    socket.as_raw_fd(),
                    libc::SOL_SOCKET,
                    libc::SO_MARK,
                    (&value as *const libc::c_int).cast(),
                    std::mem::size_of::<libc::c_int>() as libc::socklen_t,
                )
            };
            if result != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        socket.connect(address).await
    }
}
