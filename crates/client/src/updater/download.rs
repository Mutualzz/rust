use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use reqwest::StatusCode;
use reqwest::header::{CONTENT_RANGE, HeaderMap, RANGE};
use sha2::{Digest, Sha256};
use tokio::fs::{self, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use url::Url;

use super::DownloadTarget;
use crate::rest::USER_AGENT;

const ALLOWED_HOSTS: [&str; 1] = ["proxy.mutualzz.com"];
const MAX_REDIRECTS: usize = 5;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
const READ_TIMEOUT: Duration = Duration::from_secs(60);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);
const PACKAGE_PREFIX: &str = "MutualzzRust-";
const MAX_VERSION_LENGTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DownloadProgress {
    pub percent: f64,
    pub downloaded: u64,
    pub total: u64,
    pub bytes_per_second: f64,
}

fn is_debug_local_url(url: &Url) -> bool {
    cfg!(debug_assertions)
        && url.scheme() == "http"
        && matches!(url.host_str(), Some("localhost" | "127.0.0.1"))
}

pub fn check_allowed_url(url: &Url) -> Result<()> {
    if is_debug_local_url(url) {
        return Ok(());
    }
    if url.scheme() != "https" {
        bail!("Update downloads must use HTTPS");
    }
    let host = url.host_str().unwrap_or_default();
    if !ALLOWED_HOSTS.contains(&host) {
        bail!("Update host not allowed: {host}");
    }
    Ok(())
}

fn is_safe_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= MAX_VERSION_LENGTH
        && !version.starts_with('.')
        && version.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '+')
        })
}

pub fn package_path(packages_dir: &Path, version: &str) -> Result<PathBuf> {
    if !is_safe_version(version) {
        bail!("Invalid update version: {version}");
    }
    Ok(packages_dir.join(format!("{PACKAGE_PREFIX}{version}.zip")))
}

fn partial_path(save_path: &Path) -> PathBuf {
    let mut partial: OsString = save_path.as_os_str().to_owned();
    partial.push(".partial");
    PathBuf::from(partial)
}

fn expected_sha256(sha256: &str) -> Result<String> {
    let expected = sha256.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!("Invalid sha256 for update download");
    }
    Ok(expected)
}

fn http_client() -> Result<reqwest::Client> {
    let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() > MAX_REDIRECTS {
            return attempt.error("Too many redirects");
        }
        match check_allowed_url(attempt.url()) {
            Ok(()) => attempt.follow(),
            Err(error) => attempt.error(error.to_string()),
        }
    });
    Ok(reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .redirect(redirect_policy)
        .no_proxy()
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .build()?)
}

async fn hash_existing(path: &Path, hasher: &mut Sha256) -> Result<u64> {
    let mut file = fs::File::open(path).await?;
    let mut buffer = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let read = file.read(&mut buffer).await?;
        if read == 0 {
            return Ok(total);
        }
        hasher.update(&buffer[..read]);
        total += read as u64;
    }
}

fn content_range_starts_at(headers: &HeaderMap, start: u64) -> bool {
    headers
        .get(CONTENT_RANGE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("bytes "))
        .and_then(|value| value.split_once('-'))
        .and_then(|(range_start, _)| range_start.trim().parse::<u64>().ok())
        == Some(start)
}

fn progress(
    downloaded: u64,
    total: u64,
    started_bytes: u64,
    started_at: Instant,
) -> DownloadProgress {
    let elapsed = started_at.elapsed().as_secs_f64().max(0.001);
    DownloadProgress {
        percent: if total > 0 {
            downloaded as f64 / total as f64 * 100.0
        } else {
            0.0
        },
        downloaded,
        total,
        bytes_per_second: (downloaded - started_bytes) as f64 / elapsed,
    }
}

async fn cleanup_packages_dir(packages_dir: &Path, keep: &Path) {
    let keep_partial = partial_path(keep);
    let Ok(mut entries) = fs::read_dir(packages_dir).await else {
        return;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        if path == keep || path == keep_partial {
            continue;
        }
        if entry
            .file_type()
            .await
            .is_ok_and(|file_type| file_type.is_file())
        {
            let _ = fs::remove_file(&path).await;
        }
    }
}

async fn finish(partial_path: &Path, save_path: &Path, packages_dir: &Path) -> Result<PathBuf> {
    fs::rename(partial_path, save_path).await?;
    cleanup_packages_dir(packages_dir, save_path).await;
    Ok(save_path.to_path_buf())
}

pub async fn download_package(
    target: &DownloadTarget,
    version: &str,
    packages_dir: &Path,
    mut on_progress: impl FnMut(DownloadProgress) + Send,
) -> Result<PathBuf> {
    let url = Url::parse(&target.url)?;
    check_allowed_url(&url)?;
    let expected = expected_sha256(&target.sha256)?;
    let save_path = package_path(packages_dir, version)?;
    let partial_path = partial_path(&save_path);

    fs::create_dir_all(packages_dir).await?;
    if fs::try_exists(&save_path).await.unwrap_or(false) {
        fs::remove_file(&save_path).await?;
    }

    let mut hasher = Sha256::new();
    let mut downloaded = 0u64;
    if fs::try_exists(&partial_path).await.unwrap_or(false) {
        match hash_existing(&partial_path, &mut hasher).await {
            Ok(existing) if existing > 0 => downloaded = existing,
            _ => {
                let _ = fs::remove_file(&partial_path).await;
                hasher = Sha256::new();
            }
        }
    }

    let mut request = http_client()?.get(url);
    if downloaded > 0 {
        request = request.header(RANGE, format!("bytes={downloaded}-"));
    }
    let mut response = request.send().await?;
    let status = response.status();

    if downloaded > 0 && status == StatusCode::RANGE_NOT_SATISFIABLE {
        let actual = format!("{:x}", hasher.finalize());
        if actual == expected {
            return finish(&partial_path, &save_path, packages_dir).await;
        }
        let _ = fs::remove_file(&partial_path).await;
        bail!("Checksum mismatch: expected {expected}, got {actual}");
    }

    let mut append = downloaded > 0 && status == StatusCode::PARTIAL_CONTENT;
    if downloaded > 0 && status.is_success() && status != StatusCode::PARTIAL_CONTENT {
        let _ = fs::remove_file(&partial_path).await;
        hasher = Sha256::new();
        downloaded = 0;
        append = false;
    } else if !status.is_success() {
        bail!("HTTP {}", status.as_u16());
    }

    if append && !content_range_starts_at(response.headers(), downloaded) {
        let _ = fs::remove_file(&partial_path).await;
        bail!("Update download resumed at the wrong position");
    }

    let content_length = response.content_length().unwrap_or(0);
    let total = if status == StatusCode::PARTIAL_CONTENT && content_length > 0 {
        downloaded + content_length
    } else {
        content_length
    };

    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .append(append)
        .truncate(!append)
        .open(&partial_path)
        .await?;

    let started_at = Instant::now();
    let started_bytes = downloaded;
    let mut last_report: Option<Instant> = None;
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk).await?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;
        let now = Instant::now();
        if last_report
            .is_none_or(|reported_at| now.duration_since(reported_at) >= PROGRESS_INTERVAL)
        {
            last_report = Some(now);
            on_progress(progress(downloaded, total, started_bytes, started_at));
        }
    }
    file.flush().await?;
    file.sync_all().await?;
    drop(file);
    on_progress(progress(downloaded, total, started_bytes, started_at));

    let actual = format!("{:x}", hasher.finalize());
    if actual != expected {
        let _ = fs::remove_file(&partial_path).await;
        bail!("Checksum mismatch: expected {expected}, got {actual}");
    }

    finish(&partial_path, &save_path, packages_dir).await
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use sha2::{Digest, Sha256};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use url::Url;

    use super::{DownloadTarget, check_allowed_url, download_package, package_path, partial_path};

    type SeenRanges = Arc<Mutex<Vec<Option<u64>>>>;

    fn test_body() -> Vec<u8> {
        (0..300_000u32).map(|index| (index % 251) as u8).collect()
    }

    fn sha256_hex(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    fn fresh_dir(name: &str) -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "mutualzz-update-test-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }

    fn range_start(request: &str) -> Option<u64> {
        request
            .lines()
            .find_map(|line| line.strip_prefix("range: bytes="))
            .and_then(|value| value.trim().trim_end_matches('-').parse().ok())
    }

    async fn serve(body: Vec<u8>, honours_range: bool) -> (String, SeenRanges) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen_ranges: SeenRanges = Arc::default();
        let recorded_ranges = seen_ranges.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let body = body.clone();
                let recorded_ranges = recorded_ranges.clone();
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    let mut buffer = [0u8; 1024];
                    while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                        let Ok(read) = stream.read(&mut buffer).await else {
                            return;
                        };
                        if read == 0 {
                            return;
                        }
                        request.extend_from_slice(&buffer[..read]);
                    }
                    let request = String::from_utf8_lossy(&request).to_lowercase();
                    let start = range_start(&request);
                    recorded_ranges.lock().unwrap().push(start);
                    let length = body.len();
                    let response = match start {
                        Some(start) if start as usize >= length => format!(
                            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{length}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        )
                        .into_bytes(),
                        Some(start) if honours_range => {
                            let start = start as usize;
                            let mut response = format!(
                                "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{}/{length}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                length - 1,
                                length - start
                            )
                            .into_bytes();
                            response.extend_from_slice(&body[start..]);
                            response
                        }
                        _ => {
                            let mut response = format!(
                                "HTTP/1.1 200 OK\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
                            )
                            .into_bytes();
                            response.extend_from_slice(&body);
                            response
                        }
                    };
                    let _ = stream.write_all(&response).await;
                    let _ = stream.shutdown().await;
                });
            }
        });
        (format!("http://127.0.0.1:{port}/package.zip"), seen_ranges)
    }

    fn target(url: String, body: &[u8]) -> DownloadTarget {
        DownloadTarget {
            url,
            sha256: sha256_hex(body).to_uppercase(),
        }
    }

    async fn download(target: &DownloadTarget, packages_dir: &Path) -> anyhow::Result<PathBuf> {
        download_package(target, "7.0.1", packages_dir, |_| {}).await
    }

    #[tokio::test]
    async fn downloads_verifies_and_cleans_up_other_files() {
        let body = test_body();
        let packages_dir = fresh_dir("full");
        std::fs::write(packages_dir.join("MutualzzRust-7.0.0.zip"), b"old").unwrap();
        std::fs::create_dir(packages_dir.join("keep-folder")).unwrap();
        let (url, seen_ranges) = serve(body.clone(), true).await;

        let saved = download(&target(url, &body), &packages_dir).await.unwrap();

        assert_eq!(saved, packages_dir.join("MutualzzRust-7.0.1.zip"));
        assert_eq!(std::fs::read(&saved).unwrap(), body);
        assert!(!packages_dir.join("MutualzzRust-7.0.0.zip").exists());
        assert!(packages_dir.join("keep-folder").is_dir());
        assert!(!partial_path(&saved).exists());
        assert_eq!(*seen_ranges.lock().unwrap(), vec![None]);
    }

    #[tokio::test]
    async fn resumes_a_partial_download() {
        let body = test_body();
        let packages_dir = fresh_dir("resume");
        let save_path = package_path(&packages_dir, "7.0.1").unwrap();
        std::fs::write(partial_path(&save_path), &body[..120_000]).unwrap();
        let (url, seen_ranges) = serve(body.clone(), true).await;

        let mut reports = Vec::new();
        let saved = download_package(&target(url, &body), "7.0.1", &packages_dir, |progress| {
            reports.push(progress)
        })
        .await
        .unwrap();

        assert_eq!(std::fs::read(saved).unwrap(), body);
        assert_eq!(*seen_ranges.lock().unwrap(), vec![Some(120_000)]);
        let last = reports.last().unwrap();
        assert_eq!(last.downloaded, body.len() as u64);
        assert_eq!(last.total, body.len() as u64);
        assert!((last.percent - 100.0).abs() < f64::EPSILON);
    }

    #[tokio::test]
    async fn restarts_when_the_server_ignores_the_range() {
        let body = test_body();
        let packages_dir = fresh_dir("restart");
        let save_path = package_path(&packages_dir, "7.0.1").unwrap();
        std::fs::write(partial_path(&save_path), &body[..50_000]).unwrap();
        let (url, seen_ranges) = serve(body.clone(), false).await;

        let saved = download(&target(url, &body), &packages_dir).await.unwrap();

        assert_eq!(std::fs::read(saved).unwrap(), body);
        assert_eq!(*seen_ranges.lock().unwrap(), vec![Some(50_000)]);
    }

    #[tokio::test]
    async fn complete_partial_is_used_when_the_range_is_past_the_end() {
        let body = test_body();
        let packages_dir = fresh_dir("complete");
        let save_path = package_path(&packages_dir, "7.0.1").unwrap();
        std::fs::write(partial_path(&save_path), &body).unwrap();
        let (url, _) = serve(body.clone(), true).await;

        let saved = download(&target(url, &body), &packages_dir).await.unwrap();

        assert_eq!(std::fs::read(saved).unwrap(), body);
    }

    #[tokio::test]
    async fn checksum_mismatch_deletes_the_partial() {
        let body = test_body();
        let packages_dir = fresh_dir("mismatch");
        let (url, _) = serve(body.clone(), true).await;
        let wrong = DownloadTarget {
            url,
            sha256: sha256_hex(b"something else"),
        };

        let error = download(&wrong, &packages_dir).await.unwrap_err();

        assert!(error.to_string().starts_with("Checksum mismatch"));
        let save_path = package_path(&packages_dir, "7.0.1").unwrap();
        assert!(!save_path.exists());
        assert!(!partial_path(&save_path).exists());
    }

    #[test]
    fn only_https_on_the_release_host_is_allowed() {
        let allowed = |url: &str| check_allowed_url(&Url::parse(url).unwrap()).is_ok();
        assert!(allowed(
            "https://proxy.mutualzz.com/releases/rust/package.zip"
        ));
        assert!(!allowed(
            "http://proxy.mutualzz.com/releases/rust/package.zip"
        ));
        assert!(!allowed("https://example.com/package.zip"));
        assert!(!allowed(
            "https://proxy.mutualzz.com.example.com/package.zip"
        ));
        assert!(!allowed("http://192.168.1.10/package.zip"));
        assert!(allowed("http://localhost:8765/package.zip"));
    }

    #[test]
    fn versions_that_could_escape_the_folder_are_rejected() {
        let packages_dir = Path::new("packages");
        assert!(package_path(packages_dir, "7.0.0-beta.1").is_ok());
        assert!(package_path(packages_dir, "../7.0.0").is_err());
        assert!(package_path(packages_dir, "7.0.0/../../x").is_err());
        assert!(package_path(packages_dir, "7.0.0\\x").is_err());
        assert!(package_path(packages_dir, "").is_err());
        assert!(package_path(packages_dir, ".hidden").is_err());
    }
}
