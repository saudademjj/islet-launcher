//! Multi-range parallel downloading for large files with clean rollback on failure.
//! Writes directly at each segment's byte offset in a pre-allocated target file,
//! eliminating intermediate `.seg` files and the 2x stitch-copy write.
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use futures::StreamExt;
use sha1::{Digest, Sha1};
use sha2::Sha256;
use tokio_util::sync::CancellationToken;

use crate::core::error::{AppError, AppResult};

use super::speed::{SLOW_WINDOW, SpeedWindow, content_range_bounds};
use super::{DownloadProgress, DownloadTask, FileBytes, Partial, cancelled_error, verify_and_commit};

/// Files at least this large are split across `PARALLEL_PARTS` concurrent
/// HTTP Range streams when the server answers 206 Partial Content.
pub(super) const RANGE_SPLIT_THRESHOLD: u64 = 8 * 1024 * 1024;
pub(super) const PARALLEL_PARTS: usize = 4;
/// Buffer segment writes into 256 KiB blocks before handing them off to a
/// positional write on the blocking pool.
const WRITE_BUFFER_BYTES: usize = 256 * 1024;

pub(super) enum SegmentedOutcome {
    Completed(AppResult<()>),
    /// Server ignored `Range` and returned `200 OK` with the entire body; stream it directly.
    FallbackWhole(reqwest::Response),
    /// A sibling range failed after 206; fall back cleanly to a single-stream attempt.
    RetrySingle,
}

pub(crate) fn split_ranges(total: u64, parts: usize) -> Vec<(u64, u64)> {
    if total == 0 || parts == 0 {
        return Vec::new();
    }
    let chunk_size = total.div_ceil(parts as u64);
    (0..parts as u64)
        .filter_map(|i| {
            let start = i.checked_mul(chunk_size)?;
            (start < total).then_some((start, start.saturating_add(chunk_size - 1).min(total - 1)))
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn attempt_segmented(
    client: &reqwest::Client,
    url: &str,
    task: &DownloadTask,
    total: u64,
    cancel: &CancellationToken,
    partial: &mut Partial,
    accounting: &mut FileBytes<'_>,
    floor: Option<u64>,
) -> SegmentedOutcome {
    let ranges = split_ranges(total, PARALLEL_PARTS);
    if ranges.len() < 2 {
        return SegmentedOutcome::RetrySingle;
    }

    let (first_start, first_end) = ranges[0];
    let first_req = crate::core::net::get(client, url)
        .header(reqwest::header::RANGE, format!("bytes={first_start}-{first_end}"))
        .header(reqwest::header::ACCEPT_ENCODING, "identity");
    let first_resp = tokio::select! {
        _ = cancel.cancelled() => return SegmentedOutcome::Completed(Err(cancelled_error())),
        resp = first_req.send() => match resp {
            Ok(resp) => resp,
            Err(err) => return SegmentedOutcome::Completed(Err(AppError::from(err))),
        },
    };
    let status = first_resp.status();
    if status == reqwest::StatusCode::OK {
        return SegmentedOutcome::FallbackWhole(first_resp);
    }
    if status != reqwest::StatusCode::PARTIAL_CONTENT
        || content_range_bounds(&first_resp) != Some((first_start, first_end, total))
    {
        if !status.is_success() {
            return SegmentedOutcome::Completed(Err(AppError::new(
                "download",
                crate::tr!("下载 {} 失败（HTTP {status}）。", "Downloading {} failed (HTTP {status}).", task.label),
            )));
        }
        return SegmentedOutcome::RetrySingle;
    }

    // Pre-allocate the target partial file once; each range writes lock-free
    // directly into its own disjoint byte range via pwrite / seek_write.
    partial.touched = true;
    let target_path = partial.path.clone();
    let shared_file = match tokio::task::spawn_blocking(move || -> std::io::Result<Arc<std::fs::File>> {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&target_path)?;
        file.set_len(total)?;
        Ok(Arc::new(file))
    })
    .await
    {
        Ok(Ok(file)) => file,
        Ok(Err(err)) => return SegmentedOutcome::Completed(Err(AppError::from(err))),
        Err(err) => {
            return SegmentedOutcome::Completed(Err(AppError::detail(
                "download",
                crate::tr!("创建 {} 临时文件失败。", "Couldn't create temporary file for {}.", task.label),
                err.to_string(),
            )));
        }
    };

    // Rolls back segment bytes even if this future is dropped mid-download by a
    // failing sibling task in `download_all`.
    struct SegBytes<'a> {
        progress: &'a DownloadProgress,
        unknown: bool,
        added: Arc<AtomicU64>,
        transferred: bool,
    }
    impl Drop for SegBytes<'_> {
        fn drop(&mut self) {
            if !self.transferred {
                let bytes = self.added.load(Ordering::Relaxed);
                self.progress.bytes_done.fetch_sub(bytes, Ordering::Relaxed);
                if self.unknown {
                    self.progress.bytes_total.fetch_sub(bytes, Ordering::Relaxed);
                }
            }
        }
    }

    let added = Arc::new(AtomicU64::new(0));
    let mut seg_bytes = SegBytes {
        progress: accounting.progress,
        unknown: accounting.unknown,
        added: added.clone(),
        transferred: false,
    };
    let sub_cancel = cancel.child_token();
    let per_part_floor = floor.map(|f| (f / ranges.len() as u64).max(16 * 1024));

    let mut futures_vec: Vec<std::pin::Pin<Box<dyn std::future::Future<Output = AppResult<()>> + Send + '_>>> =
        Vec::with_capacity(ranges.len());

    let f0 = shared_file.clone();
    let added0 = added.clone();
    let progress_ref = accounting.progress;
    let unknown = accounting.unknown;
    let sc0 = sub_cancel.clone();
    futures_vec.push(Box::pin(async move {
        stream_range_at(
            first_resp,
            f0,
            first_start,
            first_end - first_start + 1,
            &sc0,
            per_part_floor,
            &task.label,
            progress_ref,
            unknown,
            &added0,
        )
        .await
    }));

    for &(start, end) in ranges.iter().skip(1) {
        let file = shared_file.clone();
        let added_i = added.clone();
        let sc = sub_cancel.clone();
        futures_vec.push(Box::pin(async move {
            let req = crate::core::net::get(client, url)
                .header(reqwest::header::RANGE, format!("bytes={start}-{end}"))
                .header(reqwest::header::ACCEPT_ENCODING, "identity");
            let resp = tokio::select! {
                _ = sc.cancelled() => return Err(cancelled_error()),
                r = req.send() => r?,
            };
            if resp.status() != reqwest::StatusCode::PARTIAL_CONTENT
                || content_range_bounds(&resp) != Some((start, end, total))
            {
                return Err(AppError::new("download_range", "range rejected"));
            }
            stream_range_at(
                resp,
                file,
                start,
                end - start + 1,
                &sc,
                per_part_floor,
                &task.label,
                progress_ref,
                unknown,
                &added_i,
            )
            .await
        }));
    }

    let joined = futures::future::try_join_all(futures_vec).await;
    drop(shared_file);
    seg_bytes.transferred = true;
    accounting.added += added.load(Ordering::Relaxed);
    if let Err(err) = joined {
        sub_cancel.cancel();
        if err.code() == "cancelled" || err.code() == "download_slow" {
            partial.restart(accounting);
            accounting.remove(accounting.added);
            return SegmentedOutcome::Completed(Err(err));
        }
        accounting.remove(accounting.added);
        return SegmentedOutcome::RetrySingle;
    }

    // All segments are already in place in `partial.path`; hash sequentially
    // once from the OS page cache without rewriting the file.
    let hash_path = partial.path.clone();
    let with_sha1 = partial.sha1.is_some();
    let with_sha256 = partial.sha256.is_some();
    let hashed = tokio::task::spawn_blocking(move || -> AppResult<(u64, Option<Sha1>, Option<Sha256>)> {
        use std::io::Read;
        let mut file = std::fs::File::open(&hash_path)?;
        let mut buf = [0u8; 128 * 1024];
        let mut len = 0u64;
        let mut sha1 = with_sha1.then(Sha1::new);
        let mut sha256 = with_sha256.then(Sha256::new);
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            if let Some(h) = &mut sha1 {
                h.update(&buf[..n]);
            }
            if let Some(h) = &mut sha256 {
                h.update(&buf[..n]);
            }
            len += n as u64;
        }
        Ok((len, sha1, sha256))
    })
    .await
    .map_err(|e| AppError::detail("download", crate::tr!("校验 {} 失败。", "Verifying {} failed.", task.label), e.to_string()))
    .and_then(|res| res);
    match hashed {
        Ok((len, sha1, sha256)) => {
            if len != total {
                accounting.remove(accounting.added);
                partial.restart(accounting);
                return SegmentedOutcome::Completed(Err(AppError::new(
                    "download_size",
                    crate::tr!("{} 的大小校验失败。", "{} failed the size check.", task.label),
                )));
            }
            partial.len = len;
            partial.sha1 = sha1;
            partial.sha256 = sha256;
        }
        Err(err) => {
            accounting.remove(accounting.added);
            partial.restart(accounting);
            return SegmentedOutcome::Completed(Err(err));
        }
    }
    SegmentedOutcome::Completed(verify_and_commit(task, partial, accounting))
}

#[cfg(unix)]
fn write_all_at(file: &std::fs::File, buf: &[u8], offset: u64) -> std::io::Result<()> {
    use std::os::unix::fs::FileExt;
    file.write_all_at(buf, offset)
}

#[cfg(windows)]
fn write_all_at(file: &std::fs::File, mut buf: &[u8], mut offset: u64) -> std::io::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        let written = file.seek_write(buf, offset)?;
        if written == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::WriteZero,
                "failed to write segment bytes",
            ));
        }
        buf = &buf[written..];
        offset += written as u64;
    }
    Ok(())
}

async fn flush_block(file: &Arc<std::fs::File>, buf: &mut Vec<u8>, offset: &mut u64) -> AppResult<()> {
    if buf.is_empty() {
        return Ok(());
    }
    let write_offset = *offset;
    let block = std::mem::take(buf);
    let len = block.len() as u64;
    let file = file.clone();
    let returned = tokio::task::spawn_blocking(move || -> std::io::Result<Vec<u8>> {
        write_all_at(&file, &block, write_offset)?;
        Ok(block)
    })
    .await
    .map_err(|err| AppError::detail("download", crate::core::i18n::pick("写入下载分片失败。", "Failed to write download segment."), err.to_string()))??;
    *buf = returned;
    buf.clear();
    *offset += len;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn stream_range_at(
    response: reqwest::Response,
    file: Arc<std::fs::File>,
    start_offset: u64,
    expected_len: u64,
    cancel: &CancellationToken,
    floor: Option<u64>,
    label: &str,
    progress: &DownloadProgress,
    unknown_total: bool,
    added: &AtomicU64,
) -> AppResult<()> {
    let mut stream = response.bytes_stream();
    let mut buf = Vec::with_capacity(WRITE_BUFFER_BYTES);
    let mut write_offset = start_offset;
    let mut written = 0u64;
    let mut speed = SpeedWindow::new();
    let mut check = tokio::time::interval(SLOW_WINDOW / 10);
    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Err(cancelled_error()),
            _ = check.tick(), if floor.is_some() => {
                if floor.is_some_and(|f| speed.below(f)) {
                    return Err(AppError::new("download_slow", crate::tr!("{label} 的下载源太慢。", "The source for {label} is too slow.")));
                }
            }
            chunk = stream.next() => {
                match chunk {
                    Some(Ok(bytes)) => {
                        let n = bytes.len() as u64;
                        if written.saturating_add(n) > expected_len {
                            return Err(AppError::new("download_size", crate::tr!("{label} 超出预期大小。", "{label} is larger than expected.")));
                        }
                        buf.extend_from_slice(&bytes);
                        if buf.len() >= WRITE_BUFFER_BYTES {
                            flush_block(&file, &mut buf, &mut write_offset).await?;
                        }
                        written += n;
                        progress.add_bytes(n, unknown_total);
                        added.fetch_add(n, Ordering::Relaxed);
                        speed.add(n);
                    }
                    Some(Err(err)) => return Err(AppError::from(err)),
                    None => break,
                }
            }
        }
    }
    if written != expected_len {
        return Err(AppError::new("download_size", crate::tr!("{label} 分片不完整。", "A segment of {label} was cut short.")));
    }
    flush_block(&file, &mut buf, &mut write_offset).await?;
    Ok(())
}
