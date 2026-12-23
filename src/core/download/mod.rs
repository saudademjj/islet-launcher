mod segmented;
mod speed;
#[cfg(test)]
mod tests;

pub use speed::fastest_first;
#[cfg(test)]
pub(crate) use segmented::split_ranges;
#[cfg(test)]
pub(crate) use speed::parse_content_range;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use futures::StreamExt;
use sha1::{Digest, Sha1};
use sha2::Sha256;
use tokio::io::{AsyncWriteExt, BufWriter};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::core::error::{AppError, AppResult};

use segmented::{PARALLEL_PARTS, RANGE_SPLIT_THRESHOLD, SegmentedOutcome, attempt_segmented};
use speed::{SLOW_WINDOW, SpeedWindow};

#[derive(Debug, Clone)]
pub struct DownloadTask {
    pub label: String,
    /// Primary URL (mirror when BMCLAPI is selected).
    pub url: String,
    /// Fallback URLs, tried after the primary URL fails.
    pub fallback_urls: Vec<String>,
    pub dest: PathBuf,
    pub sha1: Option<String>,
    pub sha256: Option<String>,
    pub size: Option<u64>,
    /// Bytes per second below which a source is dropped for the next one,
    /// which resumes where it stopped. None keeps a working source however
    /// slow it is; the last source left is always kept.
    pub min_speed: Option<u64>,
}

impl DownloadTask {
    pub fn with_sha256(mut self, hash: String) -> Self {
        self.sha256 = Some(hash);
        self
    }

    pub fn with_min_speed(mut self, bytes_per_second: u64) -> Self {
        self.min_speed = Some(bytes_per_second);
        self
    }

    pub fn new(
        label: impl Into<String>,
        url: impl Into<String>,
        fallback_urls: Vec<String>,
        dest: PathBuf,
        sha1: Option<String>,
        size: Option<u64>,
    ) -> Self {
        Self {
            label: label.into(),
            url: url.into(),
            fallback_urls,
            dest,
            sha1,
            sha256: None,
            size,
            min_speed: None,
        }
    }
}

#[derive(Debug, Default)]
pub struct DownloadProgress {
    files_total: AtomicU64,
    files_done: AtomicU64,
    pub(super) bytes_total: AtomicU64,
    pub(super) bytes_done: AtomicU64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ProgressSnapshot {
    pub files_done: u64,
    pub files_total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

impl DownloadProgress {
    pub fn new(tasks: &[DownloadTask]) -> Self {
        let bytes_total = tasks
            .iter()
            .filter_map(|task| task.size)
            .fold(0u64, u64::saturating_add);
        Self {
            files_total: AtomicU64::new(tasks.len() as u64),
            files_done: AtomicU64::new(0),
            bytes_total: AtomicU64::new(bytes_total),
            bytes_done: AtomicU64::new(0),
        }
    }

    pub fn snapshot(&self) -> ProgressSnapshot {
        // Load `bytes_done` (Acquire) before `bytes_total` (Acquire) paired with
        // `add_bytes` incrementing `bytes_total` first (Release), guaranteeing
        // every observed snapshot satisfies `bytes_done <= bytes_total`.
        let files_done = self.files_done.load(Ordering::Acquire);
        let files_total = self.files_total.load(Ordering::Acquire);
        let bytes_done = self.bytes_done.load(Ordering::Acquire);
        let bytes_total = self.bytes_total.load(Ordering::Acquire);
        ProgressSnapshot {
            files_done: files_done.min(files_total),
            files_total,
            bytes_done: bytes_done.min(bytes_total),
            bytes_total,
        }
    }

    pub(crate) fn add_bytes(&self, bytes: u64, unknown_total: bool) {
        if unknown_total {
            self.bytes_total.fetch_add(bytes, Ordering::Release);
        }
        self.bytes_done.fetch_add(bytes, Ordering::Release);
    }

    fn file_done(&self, skipped_bytes: u64) {
        if skipped_bytes > 0 {
            self.bytes_done.fetch_add(skipped_bytes, Ordering::Release);
        }
        self.files_done.fetch_add(1, Ordering::Release);
    }
}

pub async fn download_all(
    tasks: Vec<DownloadTask>,
    client: reqwest::Client,
    concurrency: usize,
    cancel: CancellationToken,
    progress: Arc<DownloadProgress>,
) -> AppResult<()> {
    if tasks.is_empty() {
        return Ok(());
    }
    if cancel.is_cancelled() {
        return Err(cancelled_error());
    }
    // Pre-verify existing files in parallel on a bounded worker pool and
    // pre-create unique parent directories once instead of spawning thousands
    // of per-file blocking tasks and redundant create_dir_all calls.
    let cancel_verify = cancel.clone();
    let progress_verify = progress.clone();
    let mut pending = tokio::task::spawn_blocking(move || -> AppResult<Vec<DownloadTask>> {
        let verified = verify_batch(&tasks, &cancel_verify);
        if cancel_verify.is_cancelled() {
            return Err(cancelled_error());
        }
        let mut pending = Vec::new();
        let mut parents = HashSet::new();
        for (task, ok) in tasks.into_iter().zip(verified) {
            if ok {
                progress_verify.file_done(task.size.unwrap_or(0));
            } else {
                if let Some(parent) = task.dest.parent() {
                    parents.insert(parent.to_path_buf());
                }
                pending.push(task);
            }
        }
        for parent in parents {
            std::fs::create_dir_all(parent)?;
        }
        Ok(pending)
    })
    .await
    .map_err(|err| AppError::detail("download", crate::core::i18n::pick("校验本地文件失败。", "Couldn't verify local files."), err.to_string()))??;

    if pending.is_empty() {
        return Ok(());
    }
    // Start largest files first (LPT) so big archives overlap with small assets
    // instead of becoming tail stragglers at the end of a batch.
    pending.sort_by_key(|a| std::cmp::Reverse(a.size.unwrap_or(0)));

    let mirror = Arc::new(MirrorHealth::default());
    let stream = futures::stream::iter(pending.into_iter().map(|task| {
        let client = client.clone();
        let cancel = cancel.clone();
        let progress = progress.clone();
        let mirror = mirror.clone();
        async move { download_one(task, client, cancel, progress, &mirror).await }
    }));
    let mut buffered = stream.buffer_unordered(concurrency.max(1));
    while let Some(result) = buffered.next().await {
        result?;
    }
    Ok(())
}

fn verify_batch(tasks: &[DownloadTask], cancel: &CancellationToken) -> Vec<bool> {
    if tasks.len() <= 2 {
        return tasks
            .iter()
            .map(|task| !cancel.is_cancelled() && verify_existing_sync(task))
            .collect();
    }
    // Schedule largest files first (LPT) so multi-megabyte archives hash in
    // parallel with hundreds of tiny assets instead of tailing at the end.
    let mut order: Vec<usize> = (0..tasks.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(tasks[i].size.unwrap_or(0)));
    let workers = std::thread::available_parallelism()
        .map_or(4, |n| n.get().clamp(2, 8))
        .min(tasks.len());
    let results: Vec<AtomicBool> = (0..tasks.len()).map(|_| AtomicBool::new(false)).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                if cancel.is_cancelled() {
                    break;
                }
                let pos = next.fetch_add(1, Ordering::Relaxed);
                let Some(&idx) = order.get(pos) else {
                    break;
                };
                if verify_existing_sync(&tasks[idx]) {
                    results[idx].store(true, Ordering::Relaxed);
                }
            });
        }
    });
    results.into_iter().map(AtomicBool::into_inner).collect()
}

/// Mirror nodes fail in bulk (for example a node serving a certificate for the
/// wrong host). After this many consecutive mirror failures the rest of the
/// batch goes straight to the official source.
const MIRROR_FAILURE_LIMIT: u32 = 8;

#[derive(Default)]
struct MirrorHealth {
    consecutive_failures: AtomicU32,
    /// Latched: BMCLAPI hands out random nodes, so an occasional success from
    /// a healthy node must not re-enable a mirror that keeps failing.
    disabled: AtomicBool,
}

impl MirrorHealth {
    fn usable(&self) -> bool {
        !self.disabled.load(Ordering::Relaxed)
    }
    fn record(&self, ok: bool) {
        if ok {
            self.consecutive_failures.store(0, Ordering::Relaxed);
        } else if self.consecutive_failures.fetch_add(1, Ordering::Relaxed) + 1
            >= MIRROR_FAILURE_LIMIT
            && !self.disabled.swap(true, Ordering::Relaxed)
        {
            tracing::warn!("mirror keeps failing, using the official source for this batch");
        }
    }
}

async fn download_one(
    task: DownloadTask,
    client: reqwest::Client,
    cancel: CancellationToken,
    progress: Arc<DownloadProgress>,
    mirror: &MirrorHealth,
) -> AppResult<()> {
    // With fallbacks, the primary URL is a mirror: try it once and move on
    // immediately, keeping the retries for the authoritative source.
    let has_fallback = !task.fallback_urls.is_empty();
    let mut sources = Vec::with_capacity(1 + task.fallback_urls.len());
    if !has_fallback || mirror.usable() {
        sources.push((
            task.url.clone(),
            if has_fallback { 1 } else { 3 },
            has_fallback,
        ));
    }
    sources.extend(
        task.fallback_urls
            .iter()
            .map(|url| (url.clone(), 3u32, false)),
    );

    // One partial file per task, kept across attempts and sources: a dropped
    // connection resumes with a Range request instead of starting over.
    let mut partial = Partial::for_task(&task);
    let mut cleanup = PartialFile::new(partial.path.clone());
    let mut accounting = FileBytes {
        progress: &progress,
        added: 0,
        unknown: task.size.is_none(),
        committed: false,
    };

    let mut sources = std::collections::VecDeque::from(sources);
    let mut slow: Vec<String> = Vec::new();
    let mut last_error = None;
    while let Some((url, attempts, is_mirror)) = sources.pop_front() {
        // Only a source with others behind it may be dropped for being slow.
        let floor = task.min_speed.filter(|_| !sources.is_empty());
        for attempt in 0..attempts {
            if cancel.is_cancelled() {
                return Err(cancelled_error());
            }
            match attempt_download(&client, &url, &task, &cancel, &mut partial, &mut accounting, floor, true)
                .await
            {
                Ok(()) => {
                    if is_mirror {
                        mirror.record(true);
                    }
                    cleanup.disarm();
                    accounting.committed = true;
                    progress.file_done(0);
                    return Ok(());
                }
                Err(err) if err.code() == "cancelled" => return Err(err),
                Err(err) if err.code() == "download_slow" => {
                    tracing::info!(file = %task.label, url = %url, resume_at = partial.len, "source too slow, trying the next one");
                    // It may still be the only one that works: it comes back
                    // once, after the others.
                    if !slow.contains(&url) {
                        slow.push(url.clone());
                        sources.push_back((url.clone(), 1, is_mirror));
                    }
                    last_error = Some(err);
                    break;
                }
                Err(err) => {
                    tracing::warn!(
                        file = %task.label,
                        attempt = attempt + 1,
                        mirror = is_mirror,
                        resume_at = partial.len,
                        error = %err,
                        "download attempt failed"
                    );
                    last_error = Some(err);
                    if is_mirror {
                        mirror.record(false);
                    } else if attempt + 1 < attempts {
                        tokio::select! {
                            _ = cancel.cancelled() => return Err(cancelled_error()),
                            _ = tokio::time::sleep(Duration::from_millis(400 * (1 << attempt))) => {}
                        }
                    }
                }
            }
        }
    }
    // Sources that only serve copies failing the checksum are a different
    // problem from sources that can't be reached; the page says which.
    let code = match last_error.as_ref().map(AppError::code) {
        Some("download_hash") => "download_hash",
        _ => "download",
    };
    Err(AppError::detail(
        code,
        crate::tr!("下载 {} 失败，请重试或切换下载源。", "Downloading {} failed; try again or switch the download source.", task.label),
        last_error.map(|e| e.to_string()).unwrap_or_default(),
    ))
}

fn verify_existing_sync(task: &DownloadTask) -> bool {
    use std::io::Read;
    let Ok(metadata) = std::fs::metadata(&task.dest) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    if let Some(size) = task.size
        && metadata.len() != size
    {
        return false;
    }
    let want_sha256 = match &task.sha256 {
        Some(expected) => {
            let mut bytes = [0u8; 32];
            if hex::decode_to_slice(expected, &mut bytes).is_err() {
                return false;
            }
            Some(bytes)
        }
        None => None,
    };
    let want_sha1 = match &task.sha1 {
        Some(expected) => {
            let mut bytes = [0u8; 20];
            if hex::decode_to_slice(expected, &mut bytes).is_err() {
                return false;
            }
            Some(bytes)
        }
        None => None,
    };
    if want_sha256.is_none() && want_sha1.is_none() {
        // Without a hash, an existing regular file with the expected size is the
        // best signal we have. Metadata entries always include a SHA-1.
        return task.size.is_some() || metadata.len() > 0;
    }
    let Ok(mut file) = std::fs::File::open(&task.dest) else {
        return false;
    };
    let mut buf = [0u8; 64 * 1024];
    let mut sha256 = want_sha256.map(|_| Sha256::new());
    let mut sha1 = want_sha1.map(|_| Sha1::new());
    loop {
        match file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if let Some(h) = &mut sha256 {
                    h.update(&buf[..n]);
                }
                if let Some(h) = &mut sha1 {
                    h.update(&buf[..n]);
                }
            }
            Err(_) => return false,
        }
    }
    if let (Some(expected), Some(h)) = (want_sha256, sha256)
        && h.finalize().as_slice() != expected
    {
        return false;
    }
    if let (Some(expected), Some(h)) = (want_sha1, sha1)
        && h.finalize().as_slice() != expected
    {
        return false;
    }
    true
}

/// Verifies an existing file on disk in a single blocking task using a stack
/// buffer, keeping SHA-1/SHA-256 CPU work off the async worker threads.
#[cfg(test)]
async fn verify_existing(task: &DownloadTask) -> bool {
    let task = task.clone();
    tokio::task::spawn_blocking(move || verify_existing_sync(&task))
        .await
        .unwrap_or(false)
}

#[allow(clippy::too_many_arguments)]
async fn attempt_download(
    client: &reqwest::Client,
    url: &str,
    task: &DownloadTask,
    cancel: &CancellationToken,
    partial: &mut Partial,
    accounting: &mut FileBytes<'_>,
    floor: Option<u64>,
    parent_ready: bool,
) -> AppResult<()> {
    attempt_download_inner(
        client,
        url,
        task,
        cancel,
        partial,
        accounting,
        floor,
        RANGE_SPLIT_THRESHOLD,
        parent_ready,
    )
    .await
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
async fn attempt_download_with_threshold(
    client: &reqwest::Client,
    url: &str,
    task: &DownloadTask,
    cancel: &CancellationToken,
    partial: &mut Partial,
    accounting: &mut FileBytes<'_>,
    floor: Option<u64>,
    split_threshold: u64,
) -> AppResult<()> {
    attempt_download_inner(
        client,
        url,
        task,
        cancel,
        partial,
        accounting,
        floor,
        split_threshold,
        false,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn attempt_download_inner(
    client: &reqwest::Client,
    url: &str,
    task: &DownloadTask,
    cancel: &CancellationToken,
    partial: &mut Partial,
    accounting: &mut FileBytes<'_>,
    floor: Option<u64>,
    split_threshold: u64,
    parent_ready: bool,
) -> AppResult<()> {
    if !parent_ready
        && let Some(parent) = task.dest.parent()
    {
        tokio::fs::create_dir_all(parent).await?;
    }
    // A failed write can leave more on disk than was hashed; only resume
    // from a file that matches what the hashers have seen.
    if partial.len > 0
        && tokio::fs::metadata(&partial.path)
            .await
            .map_or(true, |meta| meta.len() != partial.len)
    {
        partial.restart(accounting);
    }

    if partial.len == 0
        && (task.sha1.is_some() || task.sha256.is_some())
        && let Some(total) = task.size.filter(|&size| size >= split_threshold && size >= PARALLEL_PARTS as u64)
    {
        match attempt_segmented(client, url, task, total, cancel, partial, accounting, floor).await {
            SegmentedOutcome::Completed(result) => return result,
            SegmentedOutcome::FallbackWhole(response) => {
                return finish_single_stream(response, false, task, cancel, partial, accounting, floor).await;
            }
            SegmentedOutcome::RetrySingle => {
                partial.restart(accounting);
            }
        }
    }

    let mut request = crate::core::net::get(client, url);
    if partial.len > 0 {
        request = request
            .header(reqwest::header::RANGE, format!("bytes={}-", partial.len))
            .header(reqwest::header::ACCEPT_ENCODING, "identity");
    }
    let response = tokio::select! {
        _ = cancel.cancelled() => return Err(cancelled_error()),
        response = request.send() => response?,
    };
    let status = response.status();
    if !status.is_success() {
        if status == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
            partial.restart(accounting);
        }
        return Err(AppError::new(
            "download",
            crate::tr!("下载 {} 失败（HTTP {status}）。", "Downloading {} failed (HTTP {status}).", task.label),
        ));
    }

    // Servers that ignore the Range header answer 200 with the whole file.
    // On a 206, require the range to start at `partial.len` and reach the end
    // of the entity so a truncated sub-range cannot be silently committed.
    let resumed = partial.len > 0
        && status == reqwest::StatusCode::PARTIAL_CONTENT
        && speed::content_range_bounds(&response)
            .is_some_and(|(start, end, total)| start == partial.len && end + 1 == total);
    finish_single_stream(response, resumed, task, cancel, partial, accounting, floor).await
}

/// Files up to this size are buffered in memory, verified before touching the
/// filesystem, and committed in a single blocking write+rename hop — skipping
/// per-file 128 KiB BufWriter allocations, interval timers and async file hops
/// across thousands of tiny Minecraft assets.
const SMALL_FILE_FAST_PATH: u64 = 256 * 1024;

async fn finish_single_stream(
    response: reqwest::Response,
    resumed: bool,
    task: &DownloadTask,
    cancel: &CancellationToken,
    partial: &mut Partial,
    accounting: &mut FileBytes<'_>,
    floor: Option<u64>,
) -> AppResult<()> {
    if let (Some(expected), Some(length)) = (task.size, response.content_length()) {
        let offset = if resumed { partial.len } else { 0 };
        if length > expected.saturating_sub(offset) {
            partial.restart(accounting);
            return Err(AppError::new("download_size", crate::tr!("{} 超出预期大小。", "{} is larger than expected.", task.label)));
        }
    }
    if !resumed
        && partial.len == 0
        && floor.is_none()
        && let Some(expected) = task.size.filter(|&s| s <= SMALL_FILE_FAST_PATH)
        && response.content_length().is_none_or(|c| c <= SMALL_FILE_FAST_PATH)
    {
        let mut body = Vec::with_capacity(expected as usize);
        let mut stream = response.bytes_stream();
        loop {
            tokio::select! {
                _ = cancel.cancelled() => return Err(cancelled_error()),
                chunk = stream.next() => match chunk {
                    Some(Ok(bytes)) => {
                        if (body.len() as u64).saturating_add(bytes.len() as u64) > expected {
                            partial.restart(accounting);
                            return Err(AppError::new("download_size", crate::tr!("{} 超出预期大小。", "{} is larger than expected.", task.label)));
                        }
                        body.extend_from_slice(&bytes);
                        partial.update(&bytes);
                        accounting.add(bytes.len() as u64);
                    }
                    Some(Err(err)) => {
                        // Persist received bytes so the retry can resume via Range.
                        if !body.is_empty() {
                            partial.touched = true;
                            let tmp = partial.path.clone();
                            let _ = tokio::task::spawn_blocking(move || std::fs::write(&tmp, &body)).await;
                        }
                        return Err(AppError::from(err));
                    }
                    None => break,
                }
            }
        }
        if body.len() as u64 != expected {
            partial.restart(accounting);
            return Err(AppError::new(
                "download_size",
                crate::tr!("{} 的大小校验失败。", "{} failed the size check.", task.label),
            ));
        }
        verify_hashes(task, partial, accounting)?;
        partial.touched = true;
        let tmp = partial.path.clone();
        let dest = task.dest.clone();
        let sync = task.sha1.is_none() && task.sha256.is_none();
        let commit = tokio::task::spawn_blocking(move || -> AppResult<()> {
            use std::io::Write;
            {
                let mut file = std::fs::File::create(&tmp)?;
                file.write_all(&body)?;
                if sync {
                    file.sync_all()?;
                }
            }
            crate::core::util::replace_file(&tmp, &dest)
        })
        .await
        .map_err(|err| AppError::detail("download", crate::tr!("保存 {} 失败。", "Couldn't save {}.", task.label), err.to_string()))
        .and_then(|res| res);
        if let Err(err) = commit {
            partial.restart(accounting);
            return Err(err);
        }
        return Ok(());
    }

    let raw_file = if resumed {
        tokio::fs::OpenOptions::new()
            .append(true)
            .open(&partial.path)
            .await?
    } else {
        partial.restart(accounting);
        partial.touched = true;
        tokio::fs::File::create(&partial.path).await?
    };
    let buf_cap = task.size.map_or(128 * 1024, |s| (s as usize).clamp(8 * 1024, 128 * 1024));
    let mut file = BufWriter::with_capacity(buf_cap, raw_file);
    let mut stream = response.bytes_stream();
    // A stalled stream sends no chunks, so the speed is checked on a timer.
    let mut speed = SpeedWindow::new();
    let mut check = tokio::time::interval(SLOW_WINDOW / 10);

    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Err(cancelled_error()),
            _ = check.tick(), if floor.is_some() => {
                if floor.is_some_and(|floor| speed.below(floor)) {
                    let _ = file.flush().await;
                    return Err(AppError::new("download_slow", crate::tr!("{} 的下载源太慢。", "The source for {} is too slow.", task.label)));
                }
            }
            chunk = stream.next() => {
                match chunk {
                    Some(Ok(bytes)) => {
                        if task.size.is_some_and(|expected| partial.len.saturating_add(bytes.len() as u64) > expected) {
                            drop(file);
                            partial.restart(accounting);
                            return Err(AppError::new("download_size", crate::tr!("{} 超出预期大小。", "{} is larger than expected.", task.label)));
                        }
                        file.write_all(&bytes).await?;
                        partial.update(&bytes);
                        accounting.add(bytes.len() as u64);
                        speed.add(bytes.len() as u64);
                    }
                    Some(Err(err)) => {
                        // Keep what arrived; the next attempt continues from here.
                        let _ = file.flush().await;
                        return Err(AppError::from(err));
                    }
                    None => break,
                }
            }
        }
    }

    file.flush().await?;
    // Hashed files are verified again before every install, so they skip the
    // full-disk flush (F_FULLFSYNC on macOS) that dominates small-file
    // downloads; only files without a hash are synced before they are used.
    if task.sha1.is_none() && task.sha256.is_none() {
        file.into_inner().sync_all().await?;
    } else {
        drop(file);
    }

    verify_and_commit(task, partial, accounting)
}

fn verify_hashes(
    task: &DownloadTask,
    partial: &mut Partial,
    accounting: &mut FileBytes<'_>,
) -> AppResult<()> {
    if let (Some(expected_hash), Some(sha1)) = (&task.sha1, &partial.sha1) {
        let mut expected_bytes = [0u8; 20];
        let matched = hex::decode_to_slice(expected_hash, &mut expected_bytes).is_ok()
            && sha1.clone().finalize().as_slice() == expected_bytes;
        if !matched {
            partial.restart(accounting);
            return Err(AppError::new(
                "download_hash",
                crate::tr!("{} 的 SHA-1 校验失败，镜像文件可能已损坏。", "{} failed its SHA-1 check; the mirror's copy may be damaged.", task.label),
            ));
        }
    }
    if let (Some(expected), Some(sha256)) = (&task.sha256, &partial.sha256) {
        let mut expected_bytes = [0u8; 32];
        let matched = hex::decode_to_slice(expected, &mut expected_bytes).is_ok()
            && sha256.clone().finalize().as_slice() == expected_bytes;
        if !matched {
            partial.restart(accounting);
            return Err(AppError::new(
                "download_hash",
                crate::tr!("{} 的 SHA-256 校验失败。", "{} failed its SHA-256 check.", task.label),
            ));
        }
    }
    Ok(())
}

pub(super) fn verify_and_commit(
    task: &DownloadTask,
    partial: &mut Partial,
    accounting: &mut FileBytes<'_>,
) -> AppResult<()> {
    if let Some(expected_size) = task.size
        && partial.len != expected_size
    {
        partial.restart(accounting);
        return Err(AppError::new(
            "download_size",
            crate::tr!("{} 的大小校验失败。", "{} failed the size check.", task.label),
        ));
    }
    verify_hashes(task, partial, accounting)?;
    crate::core::util::replace_file(&partial.path, &task.dest)?;
    Ok(())
}

/// The bytes of one file received so far, with the hashes of exactly those
/// bytes, so a later attempt can append instead of downloading again.
pub(super) struct Partial {
    pub(super) path: PathBuf,
    pub(super) len: u64,
    pub(super) touched: bool,
    pub(super) sha1: Option<Sha1>,
    pub(super) sha256: Option<Sha256>,
}

impl Partial {
    fn for_task(task: &DownloadTask) -> Self {
        Self::with_hashers(&task.dest, task.sha1.is_some(), task.sha256.is_some())
    }

    #[cfg(test)]
    fn new(dest: &Path, with_sha256: bool) -> Self {
        Self::with_hashers(dest, true, with_sha256)
    }

    fn with_hashers(dest: &Path, with_sha1: bool, with_sha256: bool) -> Self {
        let file_name = dest
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("download");
        Self {
            path: dest.with_file_name(format!(".{file_name}.part-{}", Uuid::new_v4().simple())),
            len: 0,
            touched: false,
            sha1: with_sha1.then(Sha1::new),
            sha256: with_sha256.then(Sha256::new),
        }
    }

    fn update(&mut self, bytes: &[u8]) {
        if let Some(sha1) = &mut self.sha1 {
            sha1.update(bytes);
        }
        if let Some(sha256) = &mut self.sha256 {
            sha256.update(bytes);
        }
        self.len += bytes.len() as u64;
    }

    /// Forget the received bytes and take them back out of the progress.
    pub(super) fn restart(&mut self, accounting: &mut FileBytes<'_>) {
        accounting.remove(self.len);
        self.len = 0;
        if let Some(sha1) = &mut self.sha1 {
            *sha1 = Sha1::new();
        }
        if let Some(sha256) = &mut self.sha256 {
            *sha256 = Sha256::new();
        }
        if self.touched {
            let _ = std::fs::remove_file(&self.path);
            self.touched = false;
        }
    }
}

/// Waits for `future` unless `cancel` comes first, which drops it.
pub(crate) async fn unless_cancelled<T>(cancel: &CancellationToken, future: impl Future<Output = AppResult<T>>) -> AppResult<T> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(cancelled_error()),
        result = future => result,
    }
}

pub(crate) fn cancelled_error() -> AppError {
    AppError::new("cancelled", crate::core::i18n::pick("操作已取消。", "Cancelled."))
}

// Roll back on errors AND when another concurrent download fails and drops us.
pub(super) struct FileBytes<'a> {
    pub(super) progress: &'a DownloadProgress,
    pub(super) added: u64,
    pub(super) unknown: bool,
    pub(super) committed: bool,
}

impl FileBytes<'_> {
    fn add(&mut self, bytes: u64) {
        self.progress.add_bytes(bytes, self.unknown);
        self.added += bytes;
    }
    pub(super) fn remove(&mut self, bytes: u64) {
        let bytes = bytes.min(self.added);
        self.progress
            .bytes_done
            .fetch_sub(bytes, Ordering::Relaxed);
        if self.unknown {
            self.progress
                .bytes_total
                .fetch_sub(bytes, Ordering::Relaxed);
        }
        self.added -= bytes;
    }
}

impl Drop for FileBytes<'_> {
    fn drop(&mut self) {
        if !self.committed {
            self.remove(self.added);
        }
    }
}

struct PartialFile {
    path: PathBuf,
    active: bool,
}
impl PartialFile {
    fn new(path: PathBuf) -> Self {
        Self { path, active: true }
    }
    fn disarm(&mut self) {
        self.active = false;
    }
}
impl Drop for PartialFile {
    fn drop(&mut self) {
        if self.active {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}
