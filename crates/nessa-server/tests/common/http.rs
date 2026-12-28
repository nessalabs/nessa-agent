use crate::product::ProductRouteState;
use std::net::SocketAddr;
use tokio::task::JoinHandle;

pub struct ServedProduct {
    address: SocketAddr,
    task: JoinHandle<()>,
}

impl ServedProduct {
    pub async fn start(state: ProductRouteState) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            axum::serve(listener, crate::server::entrypoint::http::router(state))
                .await
                .unwrap();
        });
        Self { address, task }
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub async fn shutdown(self) {
        self.task.abort();
        let _ = self.task.await;
    }
}
