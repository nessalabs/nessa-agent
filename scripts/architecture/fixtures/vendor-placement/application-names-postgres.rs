pub async fn connect(url: &str) {
    let _ = tokio_postgres::connect(url, tokio_postgres::NoTls).await;
}
