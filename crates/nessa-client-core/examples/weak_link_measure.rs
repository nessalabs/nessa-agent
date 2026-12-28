#[path = "../tests/support/weak_link_records.rs"]
mod weak_link_records;

fn main() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("measurement runtime");
    let directory = tempfile::tempdir().expect("measurement directory");
    let report = runtime.block_on(async {
        let records = weak_link_records::weak_link_records(directory.path()).await;
        nessa_client_core::retained::weak_link_report(records).await
    });
    println!("{}", serde_json::to_string_pretty(&report).expect("report"));
}
