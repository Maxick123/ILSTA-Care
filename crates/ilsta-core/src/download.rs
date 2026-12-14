//! Bounded streaming download into an app-owned directory. No arbitrary IPC URL or path is exposed.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use reqwest::header::{CONTENT_RANGE, ETAG, IF_RANGE, LAST_MODIFIED, RANGE};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::sync::{watch, Semaphore};

use crate::connectivity::{ConnectivityEngine, Failure, NetworkError, RetryPolicy};

#[derive(Clone, Debug)]
pub enum ProxyMode {
    Direct,
    System,
    Manual(String),
}

#[derive(Clone, Debug)]
pub struct DownloadRequest {
    /// Must be an endpoint approved by its caller. Only HTTPS or loopback HTTP is accepted.
    pub url: String,
    pub expected_sha256: Option<String>,
    pub max_bytes: u64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    pub received: u64,
    pub total: Option<u64>,
}

#[derive(Debug)]
pub enum DownloadError {
    InvalidInput,
    Network(NetworkError),
    Http(u16),
    Proxy,
    Busy,
    Protocol,
    Io(std::io::Error),
    Integrity,
    TooLarge,
}

impl From<std::io::Error> for DownloadError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    url: String,
    etag: Option<String>,
    modified: Option<String>,
}

pub struct DownloadTransport {
    client: reqwest::Client,
    limiter: Arc<Semaphore>,
    policy: RetryPolicy,
}

impl DownloadTransport {
    pub fn new(
        proxy: ProxyMode,
        policy: RetryPolicy,
        maximum_parallel: usize,
    ) -> Result<Self, DownloadError> {
        if !policy.validate() || !(1..=8).contains(&maximum_parallel) {
            return Err(DownloadError::InvalidInput);
        }
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(8))
            .timeout(policy.timeout);
        builder = match proxy {
            ProxyMode::Direct => builder.no_proxy(),
            ProxyMode::System => builder,
            ProxyMode::Manual(url) => {
                let parsed = reqwest::Url::parse(&url).map_err(|_| DownloadError::InvalidInput)?;
                if parsed.username() != "" || parsed.password().is_some() {
                    return Err(DownloadError::InvalidInput);
                }
                builder.proxy(reqwest::Proxy::all(&url).map_err(|_| DownloadError::InvalidInput)?)
            }
        };
        Ok(Self {
            client: builder.build().map_err(|_| DownloadError::Proxy)?,
            limiter: Arc::new(Semaphore::new(maximum_parallel)),
            policy,
        })
    }

    pub async fn download(
        &self,
        directory: &Path,
        request: DownloadRequest,
        cancel: watch::Receiver<bool>,
        progress: watch::Sender<Progress>,
    ) -> Result<PathBuf, DownloadError> {
        let url = reqwest::Url::parse(&request.url).map_err(|_| DownloadError::InvalidInput)?;
        let loopback = url
            .host_str()
            .is_some_and(|host| host == "localhost" || host == "127.0.0.1" || host == "[::1]");
        if url.scheme() != "https" && !(url.scheme() == "http" && loopback) {
            return Err(DownloadError::InvalidInput);
        }
        if !(1..=4_294_967_296).contains(&request.max_bytes)
            || request.name.len() > 100
            || request.name.is_empty()
            || !request
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
            || request.name.starts_with('.')
            || request.name == ".."
        {
            return Err(DownloadError::InvalidInput);
        }
        if request
            .expected_sha256
            .as_ref()
            .is_some_and(|v| v.len() != 64 || !v.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(DownloadError::InvalidInput);
        }
        let mut cancel_wait = cancel.clone();
        let _permit = tokio::select! {
            _ = wait_cancel(&mut cancel_wait) => return Err(DownloadError::Network(NetworkError::Cancelled)),
            result = self.limiter.acquire() => result.map_err(|_| DownloadError::InvalidInput)?,
        };
        tokio::fs::create_dir_all(directory).await?;
        let target = directory.join(&request.name);
        let part = directory.join(format!("{}.part", request.name));
        let state = directory.join(format!("{}.part.json", request.name));
        // One writer per target, including across processes. The OS releases
        // this lock after a crash while leaving the checkpoint available.
        let lock_path = directory.join(format!("{}.part.lock", request.name));
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        lock.try_lock().map_err(|_| DownloadError::Busy)?;
        let _lock = lock;
        let engine = ConnectivityEngine::new(self.policy).map_err(DownloadError::Network)?;
        let request = Arc::new(request);
        let result = engine
            .run(cancel, || {
                let request = request.clone();
                let part = part.clone();
                let state = state.clone();
                let progress = progress.clone();
                async move { self.attempt(&part, &state, &request, &progress).await }
            })
            .await
            .map_err(DownloadError::Network)?;
        if let Some(expected) = &request.expected_sha256 {
            let mut hash = Sha256::new();
            let mut file = tokio::fs::File::open(&part).await?;
            let mut buffer = [0u8; 65536];
            use tokio::io::AsyncReadExt;
            loop {
                let n = file.read(&mut buffer).await?;
                if n == 0 {
                    break;
                }
                hash.update(&buffer[..n]);
            }
            let digest = hash.finalize();
            let actual: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
            if actual != expected.to_ascii_lowercase() {
                return Err(DownloadError::Integrity);
            }
        }
        if result > request.max_bytes {
            return Err(DownloadError::TooLarge);
        }
        tokio::fs::rename(&part, &target).await?;
        let _ = tokio::fs::remove_file(&state).await;
        Ok(target)
    }

    async fn attempt(
        &self,
        part: &Path,
        state: &Path,
        request: &DownloadRequest,
        progress: &watch::Sender<Progress>,
    ) -> Result<u64, Failure> {
        let checkpoint = match tokio::fs::read(state).await {
            Ok(bytes) => serde_json::from_slice::<Checkpoint>(&bytes)
                .ok()
                .filter(|v| v.url == request.url),
            Err(_) => None,
        };
        let offset = if checkpoint.is_some() {
            tokio::fs::metadata(part)
                .await
                .map(|m| m.len())
                .unwrap_or(0)
        } else {
            0
        };
        let mut outgoing = self.client.get(&request.url);
        if offset > 0 {
            outgoing = outgoing.header(RANGE, format!("bytes={offset}-"));
            if let Some(tag) = checkpoint
                .as_ref()
                .and_then(|v| v.etag.as_ref().or(v.modified.as_ref()))
            {
                outgoing = outgoing.header(IF_RANGE, tag);
            }
        }
        let mut response = outgoing.send().await.map_err(|_| Failure::Retryable)?;
        let status = response.status();
        if status.is_server_error() || status.as_u16() == 429 {
            return Err(Failure::Retryable);
        }
        if !status.is_success() {
            return Err(Failure::Permanent);
        }
        let validator_matches = checkpoint.as_ref().is_some_and(|saved| {
            saved
                .etag
                .as_ref()
                .is_none_or(|v| Some(v.clone()) == header(&response, ETAG))
                && saved
                    .modified
                    .as_ref()
                    .is_none_or(|v| Some(v.clone()) == header(&response, LAST_MODIFIED))
        });
        let resume = offset > 0
            && validator_matches
            && status.as_u16() == 206
            && response
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.starts_with(&format!("bytes {offset}-")));
        if status.as_u16() == 206 && !resume {
            let _ = tokio::fs::remove_file(state).await;
            let _ = tokio::fs::remove_file(part).await;
            return Err(Failure::Retryable);
        }
        let options = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(resume)
            .truncate(!resume)
            .open(part)
            .await;
        let mut file = options.map_err(|_| Failure::Permanent)?;
        let next = Checkpoint {
            url: request.url.clone(),
            etag: header(&response, ETAG),
            modified: header(&response, LAST_MODIFIED),
        };
        let bytes = serde_json::to_vec(&next).map_err(|_| Failure::Permanent)?;
        let temp = state.with_extension("json.tmp");
        tokio::fs::write(&temp, bytes)
            .await
            .map_err(|_| Failure::Permanent)?;
        tokio::fs::rename(temp, state)
            .await
            .map_err(|_| Failure::Permanent)?;
        let mut count = if resume { offset } else { 0 };
        let total = response.content_length().and_then(|n| n.checked_add(count));
        if total.is_some_and(|n| n > request.max_bytes) {
            return Err(Failure::Permanent);
        }
        let _ = progress.send(Progress {
            received: count,
            total,
        });
        while let Some(chunk) = response.chunk().await.map_err(|_| Failure::Retryable)? {
            count = count
                .checked_add(chunk.len() as u64)
                .ok_or(Failure::Permanent)?;
            if count > request.max_bytes {
                return Err(Failure::Permanent);
            }
            file.write_all(&chunk)
                .await
                .map_err(|_| Failure::Permanent)?;
            let _ = progress.send(Progress {
                received: count,
                total,
            });
        }
        file.sync_all().await.map_err(|_| Failure::Permanent)?;
        if total.is_some_and(|n| n != count) {
            return Err(Failure::Retryable);
        }
        Ok(count)
    }
}

fn header(response: &reqwest::Response, name: reqwest::header::HeaderName) -> Option<String> {
    response
        .headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}
async fn wait_cancel(cancel: &mut watch::Receiver<bool>) {
    loop {
        if *cancel.borrow() || cancel.changed().await.is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn fixture() -> PathBuf {
        std::env::temp_dir().join(format!("ilsta-http-test-{}", uuid::Uuid::new_v4()))
    }
    fn request(port: u16) -> DownloadRequest {
        DownloadRequest {
            url: format!("http://127.0.0.1:{port}/file"),
            expected_sha256: None,
            max_bytes: 1024,
            name: "test.bin".into(),
        }
    }
    #[tokio::test]
    async fn streams_real_loopback_response_and_checks_hash() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buffer = [0; 4096];
            let n = socket.read(&mut buffer).unwrap();
            assert!(String::from_utf8_lossy(&buffer[..n]).starts_with("GET /file"));
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nhello world").unwrap();
        });
        let root = fixture();
        let mut req = request(port);
        let digest = Sha256::digest(b"hello world");
        req.expected_sha256 = Some(digest.iter().map(|byte| format!("{byte:02x}")).collect());
        let (sender, receiver) = watch::channel(false);
        let (updates, mut latest) = watch::channel(Progress {
            received: 0,
            total: None,
        });
        let transport =
            DownloadTransport::new(ProxyMode::Direct, RetryPolicy::default(), 2).unwrap();
        let output = transport
            .download(&root, req, receiver, updates)
            .await
            .unwrap();
        assert_eq!(tokio::fs::read(&output).await.unwrap(), b"hello world");
        latest.changed().await.unwrap();
        assert_eq!(latest.borrow().received, 11);
        assert!(!root.join("test.bin.part").exists());
        drop(sender);
        server.join().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn resumes_from_persistent_part_with_range() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let req = request(port);
        let root = fixture();
        tokio::fs::create_dir_all(&root).await.unwrap();
        tokio::fs::write(root.join("test.bin.part"), b"hello ")
            .await
            .unwrap();
        tokio::fs::write(
            root.join("test.bin.part.json"),
            serde_json::to_vec(&Checkpoint {
                url: req.url.clone(),
                etag: Some("\"v1\"".into()),
                modified: None,
            })
            .unwrap(),
        )
        .await
        .unwrap();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buffer = [0; 4096];
            let n = socket.read(&mut buffer).unwrap();
            let request_text = String::from_utf8_lossy(&buffer[..n]);
            assert!(
                request_text.contains("range: bytes=6-")
                    || request_text.contains("Range: bytes=6-")
            );
            socket.write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 6-10/11\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld").unwrap();
        });
        let (cancel_sender, cancel) = watch::channel(false);
        let (progress, _) = watch::channel(Progress {
            received: 0,
            total: None,
        });
        let transport =
            DownloadTransport::new(ProxyMode::Direct, RetryPolicy::default(), 1).unwrap();
        let output = transport
            .download(&root, req, cancel, progress)
            .await
            .unwrap();
        assert_eq!(tokio::fs::read(output).await.unwrap(), b"hello world");
        drop(cancel_sender);
        server.join().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn broken_body_retries_with_range_through_manual_proxy() {
        let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = proxy.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            for attempt in 0..2 {
                let (mut socket, _) = proxy.accept().unwrap();
                let mut buffer = [0; 4096];
                let n = socket.read(&mut buffer).unwrap();
                let line = String::from_utf8_lossy(&buffer[..n]);
                assert!(line.starts_with("GET http://127.0.0.1:18999/file"));
                if attempt == 0 {
                    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nhello ").unwrap();
                } else {
                    assert!(line.contains("Range: bytes=6-") || line.contains("range: bytes=6-"));
                    socket.write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 6-10/11\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nworld").unwrap();
                }
            }
        });
        let root = fixture();
        let (cancel_sender, cancel) = watch::channel(false);
        let (progress, _) = watch::channel(Progress {
            received: 0,
            total: None,
        });
        let transport = DownloadTransport::new(
            ProxyMode::Manual(format!("http://127.0.0.1:{port}")),
            RetryPolicy::default(),
            1,
        )
        .unwrap();
        let output = transport
            .download(&root, request(18999), cancel, progress)
            .await
            .unwrap();
        assert_eq!(tokio::fs::read(output).await.unwrap(), b"hello world");
        drop(cancel_sender);
        server.join().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn ignored_range_restarts_from_zero_and_bad_checksum_blocks_promotion() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut req = request(port);
        let root = fixture();
        tokio::fs::create_dir_all(&root).await.unwrap();
        tokio::fs::write(root.join("test.bin.part"), b"obsolete")
            .await
            .unwrap();
        tokio::fs::write(
            root.join("test.bin.part.json"),
            serde_json::to_vec(&Checkpoint {
                url: req.url.clone(),
                etag: Some("\"old\"".into()),
                modified: None,
            })
            .unwrap(),
        )
        .await
        .unwrap();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buffer = [0; 4096];
            let n = socket.read(&mut buffer).unwrap();
            assert!(String::from_utf8_lossy(&buffer[..n])
                .to_ascii_lowercase()
                .contains("range: bytes=8-"));
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nETag: \"new\"\r\nConnection: close\r\n\r\nnewer").unwrap();
        });
        req.expected_sha256 = Some("0".repeat(64));
        let (sender, cancel) = watch::channel(false);
        let (progress, _) = watch::channel(Progress {
            received: 0,
            total: None,
        });
        let transport =
            DownloadTransport::new(ProxyMode::Direct, RetryPolicy::default(), 1).unwrap();
        assert!(matches!(
            transport.download(&root, req, cancel, progress).await,
            Err(DownloadError::Integrity)
        ));
        assert_eq!(
            tokio::fs::read(root.join("test.bin.part")).await.unwrap(),
            b"newer"
        );
        assert!(!root.join("test.bin").exists());
        drop(sender);
        server.join().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn same_target_writer_is_rejected_before_network_request() {
        let root = fixture();
        tokio::fs::create_dir_all(&root).await.unwrap();
        let held = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("test.bin.part.lock"))
            .unwrap();
        held.try_lock().unwrap();
        let (sender, cancel) = watch::channel(false);
        let (progress, _) = watch::channel(Progress {
            received: 0,
            total: None,
        });
        let transport =
            DownloadTransport::new(ProxyMode::Direct, RetryPolicy::default(), 2).unwrap();
        assert!(matches!(
            transport
                .download(&root, request(18999), cancel, progress)
                .await,
            Err(DownloadError::Busy)
        ));
        drop(sender);
        drop(held);
        std::fs::remove_dir_all(root).unwrap();
    }
}
