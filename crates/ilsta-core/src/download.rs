//! Bounded streaming download into an app-owned directory. No arbitrary IPC URL or path is exposed.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use reqwest::header::{CONTENT_RANGE, ETAG, IF_RANGE, LAST_MODIFIED, RANGE};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::sync::{oneshot, watch, Semaphore};

use crate::connectivity::{ConnectivityEngine, Failure, NetworkError, RetryPolicy};
use crate::error::CoreError;
use crate::scheduler::{TaskHandle, TaskPriority, TaskScheduler, TaskSpec};
use crate::storage::LocalStore;

#[derive(Clone, Debug)]
pub enum ProxyMode {
    Direct,
    System,
    Manual(String),
}

#[derive(Clone, Copy, Debug)]
pub struct DownloadTimeouts {
    pub connect: Duration,
    pub read: Duration,
    pub operation: Duration,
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

impl DownloadError {
    pub const fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid_input",
            Self::Network(NetworkError::Cancelled) => "cancelled",
            Self::Network(NetworkError::TimedOut) => "timeout",
            Self::Network(NetworkError::CircuitOpen) => "circuit_open",
            Self::Network(_) => "network",
            Self::Http(_) => "http",
            Self::Proxy => "proxy",
            Self::Busy => "busy",
            Self::Protocol => "protocol",
            Self::Io(_) => "storage",
            Self::Integrity => "integrity",
            Self::TooLarge => "too_large",
        }
    }
}

/// The caller owns the handle and may cancel it. Completion carries the
/// transport result; progress never contains URLs, credentials or file bytes.
pub struct DownloadTask {
    pub handle: TaskHandle,
    pub progress: watch::Receiver<Progress>,
    pub completion: oneshot::Receiver<Result<PathBuf, DownloadError>>,
}

#[derive(Serialize, Deserialize)]
struct Checkpoint {
    url_sha256: String,
    etag: Option<String>,
    modified: Option<String>,
}

pub struct DownloadTransport {
    client: reqwest::Client,
    limiter: Arc<Semaphore>,
    policy: RetryPolicy,
    endpoints: Mutex<HashMap<String, Arc<ConnectivityEngine>>>,
    manual_proxy: bool,
}

impl DownloadTransport {
    /// Download checkpoints live under the existing per-user Local Storage
    /// root. No new database or remote storage dependency is introduced.
    pub fn submit_in_store(
        self: Arc<Self>,
        scheduler: &TaskScheduler,
        store: &LocalStore,
        request: DownloadRequest,
    ) -> Result<DownloadTask, CoreError> {
        self.submit(scheduler, store.root().join("downloads"), request)
    }

    /// Submit an approved download through the existing Adaptive Runtime
    /// scheduler. The scheduler enforces concurrency and resource admission.
    pub fn submit(
        self: Arc<Self>,
        scheduler: &TaskScheduler,
        directory: PathBuf,
        request: DownloadRequest,
    ) -> Result<DownloadTask, CoreError> {
        let (progress_sender, progress) = watch::channel(Progress {
            received: 0,
            total: None,
        });
        let (completion_sender, completion) = oneshot::channel();
        let handle = scheduler.submit(
            TaskSpec {
                priority: TaskPriority::Normal,
                timeout: Duration::from_secs(3600),
                estimated_memory_bytes: 2 * 1024 * 1024,
                estimated_cpu_milli_percent: 100,
                estimated_gpu_bytes: 0,
            },
            move |mut context| async move {
                let (_cancel_sender, cancel) = watch::channel(false);
                let result = tokio::select! {
                    result = self.download(&directory, request, cancel, progress_sender) => result,
                    _ = context.cancelled() => Err(DownloadError::Network(NetworkError::Cancelled)),
                };
                let outcome = match &result {
                    Ok(_) => Ok(()),
                    Err(DownloadError::Network(NetworkError::Cancelled)) => {
                        Err(CoreError::TaskCancelled)
                    }
                    Err(error) => Err(CoreError::ModuleFailed {
                        module: "connectivity".into(),
                        reason: error.code().into(),
                    }),
                };
                let _ = completion_sender.send(result);
                outcome
            },
        )?;
        Ok(DownloadTask {
            handle,
            progress,
            completion,
        })
    }

    pub fn new(
        proxy: ProxyMode,
        policy: RetryPolicy,
        maximum_parallel: usize,
    ) -> Result<Self, DownloadError> {
        let bounded = policy.timeout.min(Duration::from_secs(8));
        Self::new_with_timeouts(
            proxy,
            policy,
            maximum_parallel,
            DownloadTimeouts {
                connect: bounded,
                read: bounded,
                operation: policy.timeout,
            },
        )
    }

    pub fn new_with_timeouts(
        proxy: ProxyMode,
        mut policy: RetryPolicy,
        maximum_parallel: usize,
        timeouts: DownloadTimeouts,
    ) -> Result<Self, DownloadError> {
        if timeouts.connect.is_zero()
            || timeouts.read.is_zero()
            || timeouts.operation.is_zero()
            || timeouts.connect > timeouts.operation
            || timeouts.read > timeouts.operation
        {
            return Err(DownloadError::InvalidInput);
        }
        policy.timeout = timeouts.operation;
        if !policy.validate() || !(1..=8).contains(&maximum_parallel) {
            return Err(DownloadError::InvalidInput);
        }
        let manual_proxy = matches!(&proxy, ProxyMode::Manual(_));
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(timeouts.connect)
            .read_timeout(timeouts.read)
            .timeout(timeouts.operation);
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
            endpoints: Mutex::new(HashMap::new()),
            manual_proxy,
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
        if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
            return Err(DownloadError::InvalidInput);
        }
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
        for path in [&target, &part, &state, &lock_path] {
            reject_symlink(path)?;
        }
        let lock = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        lock.try_lock().map_err(|_| DownloadError::Busy)?;
        let _lock = lock;
        let endpoint = format!(
            "{}://{}:{}",
            url.scheme(),
            url.host_str().unwrap_or_default(),
            url.port_or_known_default().unwrap_or_default()
        );
        let engine = {
            let mut endpoints = self
                .endpoints
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if endpoints.len() >= 32 && !endpoints.contains_key(&endpoint) {
                return Err(DownloadError::InvalidInput);
            }
            endpoints
                .entry(endpoint)
                .or_insert_with(|| {
                    Arc::new(ConnectivityEngine::new(self.policy).expect("validated retry policy"))
                })
                .clone()
        };
        let request = Arc::new(request);
        let mut final_cancel = cancel.clone();
        let result = engine
            .run_detailed(cancel, || {
                let request = request.clone();
                let part = part.clone();
                let state = state.clone();
                let progress = progress.clone();
                async move { self.attempt(&part, &state, &request, &progress).await }
            })
            .await
            .map_err(|(network, detail)| detail.unwrap_or(DownloadError::Network(network)))?;
        if let Some(expected) = &request.expected_sha256 {
            let mut hash = Sha256::new();
            let mut file = tokio::fs::File::open(&part).await?;
            let mut buffer = [0u8; 65536];
            use tokio::io::AsyncReadExt;
            loop {
                let n = tokio::select! {
                    biased;
                    _ = wait_cancel(&mut final_cancel) => return Err(DownloadError::Network(NetworkError::Cancelled)),
                    read = file.read(&mut buffer) => read?,
                };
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
        if *final_cancel.borrow() {
            return Err(DownloadError::Network(NetworkError::Cancelled));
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
    ) -> Result<u64, (Failure, DownloadError)> {
        let url_sha256 = hash_url(&request.url);
        let checkpoint = match tokio::fs::read(state).await {
            Ok(bytes) => serde_json::from_slice::<Checkpoint>(&bytes)
                .ok()
                .filter(|v| v.url_sha256 == url_sha256),
            Err(_) => None,
        };
        // A partial response cannot be tied to its original object without a
        // server validator. Restart rather than concatenate unrelated bytes.
        let offset = if checkpoint.as_ref().and_then(resume_validator).is_some() {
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
            if let Some(tag) = checkpoint.as_ref().and_then(resume_validator) {
                outgoing = outgoing.header(IF_RANGE, tag);
            }
        }
        let mut response = outgoing
            .send()
            .await
            .map_err(|error| self.request_error(error, true))?;
        let status = response.status();
        if status.as_u16() == 416 && offset > 0 {
            let _ = tokio::fs::remove_file(state).await;
            let _ = tokio::fs::remove_file(part).await;
            return Err((Failure::Retryable, DownloadError::Protocol));
        }
        if status.is_server_error() || status.as_u16() == 429 {
            return Err((Failure::Retryable, DownloadError::Http(status.as_u16())));
        }
        if !status.is_success() {
            return Err((Failure::Permanent, DownloadError::Http(status.as_u16())));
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
                .is_some_and(|v| valid_content_range(v, offset, response.content_length()));
        if status.as_u16() == 206 && !resume {
            let _ = tokio::fs::remove_file(state).await;
            let _ = tokio::fs::remove_file(part).await;
            return Err((Failure::Retryable, DownloadError::Protocol));
        }
        let options = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(resume)
            .truncate(!resume)
            .open(part)
            .await;
        let mut file = options.map_err(|error| (Failure::Permanent, DownloadError::Io(error)))?;
        let next = Checkpoint {
            url_sha256,
            etag: header(&response, ETAG),
            modified: header(&response, LAST_MODIFIED),
        };
        let bytes =
            serde_json::to_vec(&next).map_err(|_| (Failure::Permanent, DownloadError::Protocol))?;
        let temp = state.with_extension("json.tmp");
        tokio::fs::write(&temp, bytes)
            .await
            .map_err(|error| (Failure::Permanent, DownloadError::Io(error)))?;
        tokio::fs::rename(temp, state)
            .await
            .map_err(|error| (Failure::Permanent, DownloadError::Io(error)))?;
        let mut count = if resume { offset } else { 0 };
        let total = response.content_length().and_then(|n| n.checked_add(count));
        if total.is_some_and(|n| n > request.max_bytes) {
            return Err((Failure::Permanent, DownloadError::TooLarge));
        }
        let _ = progress.send(Progress {
            received: count,
            total,
        });
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|error| self.request_error(error, false))?
        {
            count = count
                .checked_add(chunk.len() as u64)
                .ok_or((Failure::Permanent, DownloadError::TooLarge))?;
            if count > request.max_bytes {
                return Err((Failure::Permanent, DownloadError::TooLarge));
            }
            file.write_all(&chunk)
                .await
                .map_err(|error| (Failure::Permanent, DownloadError::Io(error)))?;
            let _ = progress.send(Progress {
                received: count,
                total,
            });
        }
        file.sync_all()
            .await
            .map_err(|error| (Failure::Permanent, DownloadError::Io(error)))?;
        if total.is_some_and(|n| n != count) {
            return Err((Failure::Retryable, DownloadError::Protocol));
        }
        Ok(count)
    }

    fn request_error(&self, error: reqwest::Error, sending: bool) -> (Failure, DownloadError) {
        if error.is_timeout() {
            (
                Failure::TimedOut,
                DownloadError::Network(NetworkError::TimedOut),
            )
        } else if self.manual_proxy && sending {
            (Failure::Retryable, DownloadError::Proxy)
        } else {
            (
                Failure::Retryable,
                DownloadError::Network(NetworkError::Failed(Failure::Retryable)),
            )
        }
    }
}

fn header(response: &reqwest::Response, name: reqwest::header::HeaderName) -> Option<String> {
    response
        .headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}
fn reject_symlink(path: &Path) -> Result<(), DownloadError> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(DownloadError::InvalidInput),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(DownloadError::Io(error)),
    }
}
fn hash_url(url: &str) -> String {
    Sha256::digest(url.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
fn resume_validator(checkpoint: &Checkpoint) -> Option<&str> {
    checkpoint
        .etag
        .as_deref()
        .filter(|tag| !tag.starts_with("W/"))
        .or(checkpoint.modified.as_deref())
}
fn valid_content_range(value: &str, offset: u64, body_length: Option<u64>) -> bool {
    let Some((range, total)) = value.strip_prefix("bytes ").and_then(|v| v.split_once('/')) else {
        return false;
    };
    let Some((start, end)) = range.split_once('-') else {
        return false;
    };
    let (Ok(start), Ok(end), Ok(total)) = (
        start.parse::<u64>(),
        end.parse::<u64>(),
        total.parse::<u64>(),
    ) else {
        return false;
    };
    start == offset
        && end >= start
        && end < total
        && body_length.is_none_or(|length| end - start + 1 == length)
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
                url_sha256: hash_url(&req.url),
                etag: None,
                modified: Some("Mon, 14 Dec 2026 12:00:00 GMT".into()),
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
            assert!(request_text.contains("Mon, 14 Dec 2026 12:00:00 GMT"));
            socket.write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 5\r\nContent-Range: bytes 6-10/11\r\nLast-Modified: Mon, 14 Dec 2026 12:00:00 GMT\r\nConnection: close\r\n\r\nworld").unwrap();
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
                url_sha256: hash_url(&req.url),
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

    #[tokio::test]
    async fn active_response_can_be_cancelled_without_publishing_file() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buffer = [0; 4096];
            let _ = socket.read(&mut buffer);
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nETag: \"v1\"\r\n\r\nfirst")
                .unwrap();
            std::thread::sleep(Duration::from_millis(250));
        });
        let root = fixture();
        let (sender, receiver) = watch::channel(false);
        let (progress, mut updates) = watch::channel(Progress {
            received: 0,
            total: None,
        });
        let transport =
            DownloadTransport::new(ProxyMode::Direct, RetryPolicy::default(), 1).unwrap();
        let task_root = root.clone();
        let task = tokio::spawn(async move {
            transport
                .download(&task_root, request(port), receiver, progress)
                .await
        });
        tokio::time::timeout(Duration::from_secs(2), updates.changed())
            .await
            .unwrap()
            .unwrap();
        sender.send(true).unwrap();
        assert!(matches!(
            task.await.unwrap(),
            Err(DownloadError::Network(NetworkError::Cancelled))
        ));
        let checkpoint = tokio::fs::read(root.join("test.bin.part.json"))
            .await
            .unwrap();
        assert!(!String::from_utf8_lossy(&checkpoint).contains("http"));
        server.join().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn changed_validator_discards_old_part_before_retry() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let req = request(port);
        let root = fixture();
        tokio::fs::create_dir_all(&root).await.unwrap();
        tokio::fs::write(root.join("test.bin.part"), b"old ")
            .await
            .unwrap();
        tokio::fs::write(
            root.join("test.bin.part.json"),
            serde_json::to_vec(&Checkpoint {
                url_sha256: hash_url(&req.url),
                etag: Some("\"old\"".into()),
                modified: None,
            })
            .unwrap(),
        )
        .await
        .unwrap();
        let server = std::thread::spawn(move || {
            for attempt in 0..2 {
                let (mut socket, _) = listener.accept().unwrap();
                let mut buffer = [0; 4096];
                let n = socket.read(&mut buffer).unwrap();
                let received = String::from_utf8_lossy(&buffer[..n]).to_ascii_lowercase();
                if attempt == 0 {
                    assert!(received.contains("range: bytes=4-"));
                    socket.write_all(b"HTTP/1.1 206 Partial Content\r\nContent-Length: 3\r\nContent-Range: bytes 4-6/7\r\nETag: \"new\"\r\nConnection: close\r\n\r\nnew").unwrap();
                } else {
                    assert!(!received.contains("range:"));
                    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nETag: \"new\"\r\nConnection: close\r\n\r\nnew data").unwrap();
                }
            }
        });
        let (_sender, cancel) = watch::channel(false);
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
        assert_eq!(tokio::fs::read(output).await.unwrap(), b"new data");
        server.join().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn breaker_remains_open_across_download_calls() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buffer = [0; 4096];
            let _ = socket.read(&mut buffer);
            socket.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        });
        let root = fixture();
        let policy = RetryPolicy {
            attempts: 1,
            failure_threshold: 1,
            ..RetryPolicy::default()
        };
        let transport = DownloadTransport::new(ProxyMode::Direct, policy, 1).unwrap();
        let (_sender, cancel) = watch::channel(false);
        let (progress, _) = watch::channel(Progress {
            received: 0,
            total: None,
        });
        assert!(matches!(
            transport
                .download(&root, request(port), cancel.clone(), progress.clone())
                .await,
            Err(DownloadError::Http(503))
        ));
        assert!(matches!(
            transport
                .download(&root, request(port), cancel, progress)
                .await,
            Err(DownloadError::Network(NetworkError::CircuitOpen))
        ));
        server.join().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn unvalidated_part_is_restarted_without_range() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let req = request(port);
        let root = fixture();
        tokio::fs::create_dir_all(&root).await.unwrap();
        tokio::fs::write(root.join("test.bin.part"), b"stale ")
            .await
            .unwrap();
        tokio::fs::write(
            root.join("test.bin.part.json"),
            serde_json::to_vec(&Checkpoint {
                url_sha256: hash_url(&req.url),
                etag: None,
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
            assert!(!String::from_utf8_lossy(&buffer[..n])
                .to_ascii_lowercase()
                .contains("range:"));
            socket
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nfresh",
                )
                .unwrap();
        });
        let (_sender, cancel) = watch::channel(false);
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
        assert_eq!(tokio::fs::read(output).await.unwrap(), b"fresh");
        server.join().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn stalled_body_times_out_and_proxy_unavailability_is_bounded() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buffer = [0; 4096];
            let _ = socket.read(&mut buffer);
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\nConnection: close\r\n\r\n")
                .unwrap();
            std::thread::sleep(Duration::from_millis(250));
        });
        let root = fixture();
        let policy = RetryPolicy {
            attempts: 1,
            timeout: Duration::from_millis(80),
            ..RetryPolicy::default()
        };
        let transport = DownloadTransport::new(ProxyMode::Direct, policy, 1).unwrap();
        let (_sender, cancel) = watch::channel(false);
        let (progress, _) = watch::channel(Progress {
            received: 0,
            total: None,
        });
        assert!(matches!(
            transport
                .download(&root, request(port), cancel, progress)
                .await,
            Err(DownloadError::Network(NetworkError::TimedOut))
        ));
        server.join().unwrap();
        std::fs::remove_dir_all(&root).unwrap();

        let unused = TcpListener::bind("127.0.0.1:0").unwrap();
        let proxy_port = unused.local_addr().unwrap().port();
        drop(unused);
        let transport = DownloadTransport::new(
            ProxyMode::Manual(format!("http://127.0.0.1:{proxy_port}")),
            policy,
            1,
        )
        .unwrap();
        let (_sender, cancel) = watch::channel(false);
        let (progress, _) = watch::channel(Progress {
            received: 0,
            total: None,
        });
        let result = tokio::time::timeout(
            Duration::from_secs(2),
            transport.download(&root, request(18999), cancel, progress),
        )
        .await
        .unwrap();
        assert!(matches!(
            result,
            Err(DownloadError::Proxy) | Err(DownloadError::Network(NetworkError::TimedOut))
        ));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn scheduler_cancellation_stops_download_and_preserves_partial_state() {
        use crate::{CoreRuntime, RuntimeConfig};
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buffer = [0; 4096];
            let _ = socket.read(&mut buffer);
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\nETag: \"v1\"\r\nConnection: close\r\n\r\nfirst").unwrap();
            std::thread::sleep(Duration::from_millis(300));
        });
        let root = fixture();
        let store = LocalStore::open(&root).unwrap();
        let runtime = CoreRuntime::start(RuntimeConfig::default(), vec![])
            .await
            .unwrap();
        let transport =
            Arc::new(DownloadTransport::new(ProxyMode::Direct, RetryPolicy::default(), 1).unwrap());
        let DownloadTask {
            handle,
            mut progress,
            completion,
        } = transport
            .submit_in_store(&runtime.scheduler(), &store, request(port))
            .unwrap();
        tokio::time::timeout(Duration::from_secs(2), progress.changed())
            .await
            .unwrap()
            .unwrap();
        handle.cancel();
        assert!(matches!(
            completion.await.unwrap(),
            Err(DownloadError::Network(NetworkError::Cancelled))
        ));
        assert_eq!(handle.wait().await, Err(CoreError::TaskCancelled));
        assert!(!root.join("downloads/test.bin").exists());
        runtime.shutdown().await.unwrap();
        server.join().unwrap();
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn retry_wait_can_be_cancelled_after_real_server_error() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (observed, first_response) = oneshot::channel();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut buffer = [0; 4096];
            let _ = socket.read(&mut buffer);
            socket.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
            let _ = observed.send(());
        });
        let root = fixture();
        let policy = RetryPolicy {
            initial_delay: Duration::from_secs(2),
            max_delay: Duration::from_secs(2),
            ..RetryPolicy::default()
        };
        let transport = DownloadTransport::new(ProxyMode::Direct, policy, 1).unwrap();
        let (sender, cancel) = watch::channel(false);
        let (progress, _) = watch::channel(Progress {
            received: 0,
            total: None,
        });
        let work_root = root.clone();
        let task = tokio::spawn(async move {
            transport
                .download(&work_root, request(port), cancel, progress)
                .await
        });
        first_response.await.unwrap();
        // Give reqwest time to parse the response and enter the retry delay.
        tokio::time::sleep(Duration::from_millis(30)).await;
        sender.send(true).unwrap();
        assert!(matches!(
            tokio::time::timeout(Duration::from_secs(1), task)
                .await
                .unwrap()
                .unwrap(),
            Err(DownloadError::Network(NetworkError::Cancelled))
        ));
        server.join().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn dns_failure_is_bounded_and_never_publishes_a_file() {
        let root = fixture();
        let policy = RetryPolicy {
            attempts: 1,
            timeout: Duration::from_secs(2),
            ..RetryPolicy::default()
        };
        let transport = DownloadTransport::new(ProxyMode::Direct, policy, 1).unwrap();
        let mut req = request(80);
        req.url = "https://ilsta-connection-check.invalid/file".into();
        let (_sender, cancel) = watch::channel(false);
        let (progress, _) = watch::channel(Progress {
            received: 0,
            total: None,
        });
        let result = tokio::time::timeout(
            Duration::from_secs(4),
            transport.download(&root, req, cancel, progress),
        )
        .await
        .unwrap();
        assert!(matches!(
            result,
            Err(DownloadError::Network(NetworkError::TimedOut))
                | Err(DownloadError::Network(NetworkError::Failed(
                    Failure::Retryable
                )))
        ));
        assert!(!root.join("test.bin").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    async fn unsatisfiable_range_restarts_from_zero() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let req = request(port);
        let root = fixture();
        tokio::fs::create_dir_all(&root).await.unwrap();
        tokio::fs::write(root.join("test.bin.part"), b"old bytes")
            .await
            .unwrap();
        tokio::fs::write(
            root.join("test.bin.part.json"),
            serde_json::to_vec(&Checkpoint {
                url_sha256: hash_url(&req.url),
                etag: Some("\"old\"".into()),
                modified: None,
            })
            .unwrap(),
        )
        .await
        .unwrap();
        let server = std::thread::spawn(move || {
            for attempt in 0..2 {
                let (mut socket, _) = listener.accept().unwrap();
                let mut buffer = [0; 4096];
                let n = socket.read(&mut buffer).unwrap();
                let text = String::from_utf8_lossy(&buffer[..n]).to_ascii_lowercase();
                if attempt == 0 {
                    assert!(text.contains("range: bytes=9-"));
                    socket.write_all(b"HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                } else {
                    assert!(!text.contains("range:"));
                    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nETag: \"new\"\r\nConnection: close\r\n\r\nfresh").unwrap();
                }
            }
        });
        let (_sender, cancel) = watch::channel(false);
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
        assert_eq!(tokio::fs::read(output).await.unwrap(), b"fresh");
        server.join().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[ignore = "manual 64 MiB loopback streaming resource benchmark"]
    async fn streams_large_file_without_buffering_entire_body() {
        const BLOCK: usize = 64 * 1024;
        const COUNT: usize = 1024;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let block = [0x5au8; BLOCK];
        let mut expected = Sha256::new();
        for _ in 0..COUNT {
            expected.update(block);
        }
        let digest: String = expected
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let server = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let _ = socket.read(&mut request);
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 67108864\r\nETag: \"large-v1\"\r\nConnection: close\r\n\r\n").unwrap();
            for _ in 0..COUNT {
                socket.write_all(&block).unwrap();
                std::thread::sleep(Duration::from_millis(15));
            }
        });
        eprintln!("DOWNLOAD_BENCH_PID={}", std::process::id());
        tokio::time::sleep(Duration::from_secs(2)).await;
        let root = fixture();
        let mut req = request(port);
        req.max_bytes = 64 * 1024 * 1024;
        req.expected_sha256 = Some(digest);
        let policy = RetryPolicy {
            attempts: 1,
            timeout: Duration::from_secs(60),
            ..RetryPolicy::default()
        };
        let transport = DownloadTransport::new(ProxyMode::Direct, policy, 1).unwrap();
        let (_sender, cancel) = watch::channel(false);
        let (progress, mut latest) = watch::channel(Progress {
            received: 0,
            total: None,
        });
        let output = transport
            .download(&root, req, cancel, progress)
            .await
            .unwrap();
        assert_eq!(
            tokio::fs::metadata(output).await.unwrap().len(),
            64 * 1024 * 1024
        );
        latest.changed().await.unwrap();
        assert_eq!(latest.borrow().received, 64 * 1024 * 1024);
        server.join().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
}
