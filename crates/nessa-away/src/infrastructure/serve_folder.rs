use std::{io, path::Path};
use tokio::io::{stdin, stdout, BufReader};
use workspace_sdk::moving::{serve, Folder};

pub async fn serve_folder(root: &Path) -> io::Result<()> {
    let folder = Folder::open(root).map_err(io::Error::other)?;
    serve(&folder, BufReader::new(stdin()), stdout()).await
}
