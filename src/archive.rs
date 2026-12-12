use super::*;
use axum::{
    extract::{Path as Param, State},
    http::{header, StatusCode},
    response::Html,
    routing::get,
    Json, Router,
};

fn files(root: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(root)? {
        let dir = entry?;
        if !dir.file_type()?.is_dir() {
            continue;
        }
        for item in fs::read_dir(dir.path())? {
            let file = item?;
            let path = file.path();
            if file.file_type()?.is_file()
                && path.extension().is_some_and(|e| e == "json")
                && path.with_extension("sigmf-meta").is_file()
            {
                if let Some(name) = path.strip_prefix(root)?.to_str() {
                    names.push(name.to_owned());
                }
            }
        }
    }
    names.sort_unstable_by(|a, b| b.cmp(a));
    Ok(names)
}
async fn index(State(root): State<PathBuf>) -> Result<Json<Vec<String>>, StatusCode> {
    tokio::task::spawn_blocking(move || files(&root))
        .await
        .ok()
        .and_then(Result::ok)
        .map(Json)
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)
}
async fn report(
    State(root): State<PathBuf>,
    Param((dir, file)): Param<(String, String)>,
) -> Result<([(header::HeaderName, &'static str); 1], Vec<u8>), StatusCode> {
    tokio::task::spawn_blocking(move || {
        let name = format!("{dir}/{file}");
        if !files(&root)?.contains(&name) {
            anyhow::bail!("Unknown recording")
        }
        Ok(fs::read(root.join(name))?)
    })
    .await
    .ok()
    .and_then(Result::ok)
    .map(|data| ([(header::CONTENT_TYPE, "application/json")], data))
    .ok_or(StatusCode::NOT_FOUND)
}
pub fn serve(root: PathBuf, port: u16, dashboard: PathBuf) -> Result<()> {
    let page = fs::read_to_string(dashboard).context("Run aubr build in web first")?;
    fs::create_dir_all(&root)?;
    let app = Router::new()
        .route("/", get(move || async move { Html(page) }))
        .route("/api/observations", get(index))
        .route("/api/observations/{dir}/{file}", get(report))
        .with_state(root);
    tokio::runtime::Runtime::new()?.block_on(async {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
        eprintln!("RangeRate http://{}", listener.local_addr()?);
        axum::serve(listener, app).await?;
        Ok(())
    })
}
