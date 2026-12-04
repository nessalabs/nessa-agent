pub async fn connect(url: &str) {
    let _ = sqlx::postgres::PgPoolOptions::new().connect(url).await;
}
