//! Bounded, single-threaded STA dispatch for the synchronous shell icon probe.
//!
//! This returns raw DIB bytes. Channel order and alpha semantics remain unverified,
//! so callers convert only through `ShellIconResponse::into_icon_bitmap` with an
//! explicit `DibAlpha` choice, never by reinterpreting the raw bytes.

use crate::icon_pixels::{DibAlpha, normalize_dib};
use crate::shell_items::{ShellIconDib, probe_shell_icon};
use drape_core::domain::Guid;
use drape_core::ports::{Cancellation, OperationId, PortError};
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStrExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::thread::{self, JoinHandle};

const MAX_QUEUED_ICON_REQUESTS: usize = 32;

/// A bounded request for one already-enumerated filesystem item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellIconRequest {
    pub operation: OperationId,
    pub item: Guid,
    pub path: OsString,
    pub pixel_size: u32,
    pub byte_limit: usize,
}

/// Owned shell pixels tagged with the originating request for stale-result checks.
#[derive(Debug)]
pub struct ShellIconResponse {
    pub operation: OperationId,
    pub item: Guid,
    pixel_size: u32,
    byte_limit: usize,
    pub dib: ShellIconDib,
}

impl ShellIconResponse {
    /// Consumes the native result and converts its pixels using the request budget.
    /// The caller explicitly selects the alpha interpretation.
    pub fn into_icon_bitmap(
        self,
        alpha: DibAlpha,
    ) -> Result<((OperationId, Guid), drape_core::domain::IconBitmap), PortError> {
        let Self {
            operation,
            item,
            pixel_size,
            byte_limit,
            dib,
        } = self;
        if dib.width != pixel_size || dib.height != pixel_size {
            return Err(PortError::LimitExceeded);
        }
        let bitmap = normalize_dib(&dib, alpha, byte_limit)?;
        Ok(((operation, item), bitmap))
    }
}

/// A single pending shell-icon response; native work is owned by its worker.
/// Dropping this handle abandons queued work or its eventual result without
/// waiting for extraction. Completed response bytes remain caller-owned.
pub struct PendingShellIcon {
    response: Option<Receiver<Result<ShellIconResponse, PortError>>>,
    cancelled: Arc<AtomicBool>,
    finished: bool,
}

impl PendingShellIcon {
    /// Observes completion without waiting for the native probe.
    /// Returns None while pending. Completion, cancellation and failure are
    /// consumed once; later polling returns Unavailable.
    pub fn try_receive(&mut self) -> Result<Option<ShellIconResponse>, PortError> {
        if self.finished {
            return Err(PortError::Unavailable);
        }
        if self.cancelled.load(Ordering::Acquire) {
            self.finished = true;
            // Disconnect as well as discarding buffered pixels: a worker that
            // already passed its cancellation check cannot retain a late result.
            drop(self.response.take());
            return Err(PortError::Cancelled);
        }
        match self
            .response
            .as_ref()
            .ok_or(PortError::Unavailable)?
            .try_recv()
        {
            Ok(result) => {
                self.finished = true;
                drop(self.response.take());
                result.map(Some)
            }
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                self.finished = true;
                drop(self.response.take());
                Err(PortError::Unavailable)
            }
        }
    }

    /// Requests abandonment without interrupting native owners. Polling the
    /// cancellation or dropping this handle disconnects the response channel.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

impl Drop for PendingShellIcon {
    fn drop(&mut self) {
        self.cancel();
    }
}

enum WorkerMessage {
    Load {
        request: ShellIconRequest,
        cancelled: Arc<AtomicBool>,
        response: SyncSender<Result<ShellIconResponse, PortError>>,
    },
    Shutdown,
}

/// One dedicated serial worker with a finite request queue.
///
/// A full queue fails immediately with `LimitExceeded`. `submit` returns a
/// non-blocking pending handle with explicit cancellation and abandonment;
/// `load` remains a blocking compatibility API. Win32/COM calls cannot be interrupted safely; an
/// in-flight call completes and releases its native owners before its result drops.
/// Dropping this worker waits for that completion, as required for COM lifetime safety.
/// The owner must never drop it on a path that precedes desktop restoration.
pub struct ShellIconWorker {
    sender: Option<SyncSender<WorkerMessage>>,
    thread: Option<JoinHandle<()>>,
}

impl ShellIconWorker {
    /// Submits a bounded request without waiting for native extraction.
    /// Rejects invalid native paths, impossible dimensions and insufficient pixel
    /// budgets before occupying a queue slot, following the native probe's limits.
    pub fn submit(
        &self,
        request: ShellIconRequest,
        cancellation: &Cancellation,
    ) -> Result<PendingShellIcon, PortError> {
        cancellation.check()?;
        i32::try_from(request.pixel_size).map_err(|_| PortError::LimitExceeded)?;
        let stride = request
            .pixel_size
            .checked_mul(4)
            .ok_or(PortError::LimitExceeded)?;
        drape_core::domain::IconBitmap::required_bytes(
            request.pixel_size,
            request.pixel_size,
            stride,
            request.byte_limit,
        )
        .map_err(|_| PortError::LimitExceeded)?;
        let (path_len, contains_nul) = request
            .path
            .encode_wide()
            .take(32_768)
            .fold((0, false), |(len, contains_nul), unit| {
                (len + 1, contains_nul || unit == 0)
            });
        if path_len >= 32_768 {
            return Err(PortError::LimitExceeded);
        }
        if path_len == 0 || contains_nul {
            return Err(PortError::Unavailable);
        }
        let sender = self.sender.as_ref().ok_or(PortError::Unavailable)?;
        let (response_sender, response) = mpsc::sync_channel(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let message = WorkerMessage::Load {
            request,
            cancelled: Arc::clone(&cancelled),
            response: response_sender,
        };
        match sender.try_send(message) {
            Ok(()) => Ok(PendingShellIcon {
                response: Some(response),
                cancelled,
                finished: false,
            }),
            Err(TrySendError::Full(_)) => Err(PortError::LimitExceeded),
            Err(TrySendError::Disconnected(_)) => Err(PortError::Unavailable),
        }
    }

    /// Starts the worker with a caller-selected queue bound from 1 through 32.
    pub fn new(queue_limit: usize) -> Result<Self, PortError> {
        Self::with_probe(queue_limit, probe_shell_icon)
    }

    fn with_probe<F>(queue_limit: usize, probe: F) -> Result<Self, PortError>
    where
        F: FnMut(&OsStr, u32, usize) -> Result<ShellIconDib, PortError> + Send + 'static,
    {
        if !(1..=MAX_QUEUED_ICON_REQUESTS).contains(&queue_limit) {
            return Err(PortError::LimitExceeded);
        }
        let (sender, receiver) = mpsc::sync_channel(queue_limit);
        let thread = thread::Builder::new()
            .name("drape-shell-icons".into())
            .spawn(move || run_worker(receiver, probe))
            .map_err(|_| PortError::Unavailable)?;
        Ok(Self {
            sender: Some(sender),
            thread: Some(thread),
        })
    }

    /// Loads a raw, memory-only shell icon and returns owned bytes.
    ///
    /// The caller should run this blocking method on its bounded request worker,
    /// not the Slint event loop. `operation` and `item` are copied through so the
    /// UI bridge can reject stale results before doing event-loop image conversion.
    /// Cancellation during this blocking call cannot be observed through this API.
    pub fn load(
        &self,
        request: ShellIconRequest,
        cancellation: &Cancellation,
    ) -> Result<ShellIconResponse, PortError> {
        let mut pending = self.submit(request, cancellation)?;
        let result = pending
            .response
            .take()
            .ok_or(PortError::Unavailable)?
            .recv()
            .map_err(|_| PortError::Unavailable)?;
        pending.finished = true;
        cancellation.check()?;
        result
    }
}

impl Drop for ShellIconWorker {
    fn drop(&mut self) {
        // The owner must never reach this Drop before desktop restoration.
        if let Some(sender) = self.sender.take() {
            // Blocking send ensures a full bounded queue drains before shutdown.
            // The worker owns all in-flight native objects until the probe returns.
            let _ = sender.send(WorkerMessage::Shutdown);
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run_worker<F>(receiver: Receiver<WorkerMessage>, mut probe: F)
where
    F: FnMut(&OsStr, u32, usize) -> Result<ShellIconDib, PortError>,
{
    while let Ok(message) = receiver.recv() {
        match message {
            WorkerMessage::Shutdown => break,
            WorkerMessage::Load {
                request,
                cancelled,
                response,
            } => {
                if cancelled.load(Ordering::Acquire) {
                    let _ = response.send(Err(PortError::Cancelled));
                    continue;
                }
                let result =
                    probe(&request.path, request.pixel_size, request.byte_limit).and_then(|dib| {
                        validate_shell_icon_dib(&dib, request.pixel_size, request.byte_limit)?;
                        Ok(ShellIconResponse {
                            operation: request.operation,
                            item: request.item,
                            pixel_size: request.pixel_size,
                            byte_limit: request.byte_limit,
                            dib,
                        })
                    });
                // Discard abandoned pixels only after the probe releases native owners.
                let result = if cancelled.load(Ordering::Acquire) {
                    Err(PortError::Cancelled)
                } else {
                    result
                };
                let _ = response.send(result);
            }
        }
    }
}

fn validate_shell_icon_dib(
    dib: &ShellIconDib,
    requested_pixel_size: u32,
    byte_limit: usize,
) -> Result<(), PortError> {
    if dib.width > requested_pixel_size || dib.height > requested_pixel_size {
        return Err(PortError::LimitExceeded);
    }
    let tight_stride = dib.width.checked_mul(4).ok_or(PortError::LimitExceeded)?;
    if dib.stride != tight_stride {
        return Err(PortError::LimitExceeded);
    }
    let expected_len = drape_core::domain::IconBitmap::required_bytes(
        dib.width, dib.height, dib.stride, byte_limit,
    )
    .map_err(|_| PortError::LimitExceeded)?;
    if dib.bottom_up_bgrx.len() != expected_len {
        return Err(PortError::Unavailable);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::sync::mpsc::{Receiver, Sender};

    type TestResponse = Receiver<Result<ShellIconResponse, PortError>>;
    type TestProbe = dyn FnMut(&OsStr, u32, usize) -> Result<ShellIconDib, PortError> + Send;

    struct ReleaseOnDrop(Option<Sender<()>>);

    impl Drop for ReleaseOnDrop {
        fn drop(&mut self) {
            if let Some(sender) = self.0.take() {
                let _ = sender.send(());
            }
        }
    }

    #[test]
    fn terminal_cancellation_disconnects_late_pixel_completion() {
        let (sender, response) = mpsc::sync_channel(1);
        let mut pending = PendingShellIcon {
            response: Some(response),
            cancelled: Arc::new(AtomicBool::new(false)),
            finished: false,
        };
        pending.cancel();
        assert!(matches!(pending.try_receive(), Err(PortError::Cancelled)));
        let request = request();
        let late_result = sender.send(Ok(ShellIconResponse {
            operation: request.operation,
            item: request.item,
            pixel_size: request.pixel_size,
            byte_limit: request.byte_limit,
            dib: dib(),
        }));
        assert!(
            late_result.is_err(),
            "terminal cancellation must disconnect late pixel completion"
        );
        assert!(matches!(pending.try_receive(), Err(PortError::Unavailable)));
    }

    #[test]
    fn asynchronous_submission_returns_before_probe_and_preserves_identity() {
        let (started_sender, started_receiver) = mpsc::channel();
        let (release_sender, release_receiver) = mpsc::channel();
        let worker =
            ShellIconWorker::with_probe(1, blocking_probe(started_sender, release_receiver))
                .unwrap();
        let release = ReleaseOnDrop(Some(release_sender));
        let expected = request();
        let mut pending = worker
            .submit(expected.clone(), &Cancellation::default())
            .expect("submission must not wait for the blocked native probe");
        started_receiver.recv().unwrap();
        let waiting = pending.try_receive();
        drop(release);
        drop(worker);

        assert!(matches!(waiting, Ok(None)));
        let response = pending.try_receive().unwrap().unwrap();
        assert_eq!(response.operation, expected.operation);
        assert_eq!(response.item, expected.item);
        assert_eq!(response.dib.bottom_up_bgrx, vec![0; 4]);
        assert!(matches!(pending.try_receive(), Err(PortError::Unavailable)));
    }

    #[test]
    fn pending_cancellation_and_drop_skip_queued_native_probes() {
        let (started_sender, started_receiver) = mpsc::channel();
        let (release_sender, release_receiver) = mpsc::channel();
        let calls = Arc::new(AtomicUsize::new(0));
        let observed_calls = Arc::clone(&calls);
        let mut first = true;
        let worker = ShellIconWorker::with_probe(2, move |_, _, _| {
            observed_calls.fetch_add(1, Ordering::SeqCst);
            if first {
                first = false;
                let _ = started_sender.send(());
                release_receiver.recv().unwrap();
            }
            Ok(dib())
        })
        .unwrap();
        let release = ReleaseOnDrop(Some(release_sender));
        let mut active = worker.submit(request(), &Cancellation::default()).unwrap();
        started_receiver.recv().unwrap();
        let mut cancelled = worker.submit(request(), &Cancellation::default()).unwrap();
        cancelled.cancel();
        drop(worker.submit(request(), &Cancellation::default()).unwrap());
        drop(release);
        drop(worker);

        assert!(active.try_receive().unwrap().is_some());
        assert!(matches!(cancelled.try_receive(), Err(PortError::Cancelled)));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn pending_in_flight_cancellation_does_not_wait_for_native_release() {
        let (started_sender, started_receiver) = mpsc::channel();
        let (release_sender, release_receiver) = mpsc::channel();
        let completed = Arc::new(AtomicBool::new(false));
        let probe_completed = Arc::clone(&completed);
        let worker = ShellIconWorker::with_probe(1, move |_, _, _| {
            let _ = started_sender.send(());
            release_receiver.recv().unwrap();
            probe_completed.store(true, Ordering::Release);
            Ok(dib())
        })
        .unwrap();
        let release = ReleaseOnDrop(Some(release_sender));
        let mut pending = worker.submit(request(), &Cancellation::default()).unwrap();
        started_receiver.recv().unwrap();
        pending.cancel();
        let cancelled = pending.try_receive();
        let still_running = !completed.load(Ordering::Acquire);
        drop(release);
        drop(worker);

        assert!(matches!(cancelled, Err(PortError::Cancelled)));
        assert!(still_running);
        assert!(completed.load(Ordering::Acquire));
        assert!(matches!(pending.try_receive(), Err(PortError::Unavailable)));
    }

    #[test]
    fn asynchronous_submission_preserves_pre_cancellation_and_queue_bounds() {
        let (started_sender, started_receiver) = mpsc::channel();
        let (release_sender, release_receiver) = mpsc::channel();
        let worker =
            ShellIconWorker::with_probe(1, blocking_probe(started_sender, release_receiver))
                .unwrap();
        let release = ReleaseOnDrop(Some(release_sender));
        let pre_cancelled = Cancellation::default();
        pre_cancelled.cancel();
        let rejected = worker.submit(request(), &pre_cancelled);
        let active = worker.submit(request(), &Cancellation::default()).unwrap();
        started_receiver.recv().unwrap();
        let queued = worker.submit(request(), &Cancellation::default()).unwrap();
        let full = worker.submit(request(), &Cancellation::default());
        drop(release);
        drop(worker);

        assert!(matches!(rejected, Err(PortError::Cancelled)));
        assert!(matches!(full, Err(PortError::LimitExceeded)));
        drop((active, queued));
    }

    fn request() -> ShellIconRequest {
        ShellIconRequest {
            operation: OperationId(3),
            item: Guid::parse("6f1c2b8e-0000-4000-8000-000000000100").unwrap(),
            path: OsString::from("unavailable-by-design"),
            pixel_size: 32,
            byte_limit: 4096,
        }
    }

    fn dib() -> ShellIconDib {
        ShellIconDib {
            width: 1,
            height: 1,
            stride: 4,
            bottom_up_bgrx: vec![0; 4],
        }
    }

    fn enqueue(worker: &ShellIconWorker, cancelled: Arc<AtomicBool>) -> TestResponse {
        let (response, receiver) = mpsc::sync_channel(1);
        let sent = worker
            .sender
            .as_ref()
            .unwrap()
            .try_send(WorkerMessage::Load {
                request: request(),
                cancelled,
                response,
            });
        assert!(sent.is_ok());
        receiver
    }

    fn blocking_probe(started: Sender<()>, release: Receiver<()>) -> Box<TestProbe> {
        let mut first_call = true;
        Box::new(move |_, _, _| {
            if first_call {
                first_call = false;
                let _ = started.send(());
                release.recv().unwrap();
            }
            Ok(dib())
        })
    }

    #[test]
    fn invalid_pixel_requests_are_rejected_before_queue_admission() {
        let (started_sender, started_receiver) = mpsc::channel();
        let (release_sender, release_receiver) = mpsc::channel();
        let worker =
            ShellIconWorker::with_probe(1, blocking_probe(started_sender, release_receiver))
                .unwrap();
        let release = ReleaseOnDrop(Some(release_sender));
        let active = worker.submit(request(), &Cancellation::default()).unwrap();
        started_receiver.recv().unwrap();

        for (pixel_size, byte_limit) in [
            (i32::MAX as u32 + 1, usize::MAX),
            (i32::MAX as u32, usize::MAX),
            (u32::MAX, usize::MAX),
            (32, 4095),
        ] {
            let mut invalid = request();
            invalid.pixel_size = pixel_size;
            invalid.byte_limit = byte_limit;
            let rejected = worker.submit(invalid, &Cancellation::default());
            assert!(
                matches!(rejected, Err(PortError::LimitExceeded)),
                "impossible pixel requests must fail before occupying the queue"
            );
        }

        let queued = worker
            .submit(request(), &Cancellation::default())
            .expect("rejected requests must leave the queue slot available");
        drop(release);
        drop(worker);
        drop((active, queued));
    }

    #[test]
    fn invalid_paths_are_rejected_before_queue_admission() {
        use std::os::windows::ffi::OsStringExt;

        let (started_sender, started_receiver) = mpsc::channel();
        let (release_sender, release_receiver) = mpsc::channel();
        let worker =
            ShellIconWorker::with_probe(1, blocking_probe(started_sender, release_receiver))
                .unwrap();
        let release = ReleaseOnDrop(Some(release_sender));
        let active = worker.submit(request(), &Cancellation::default()).unwrap();
        started_receiver.recv().unwrap();

        for (path, expected_error) in [
            (OsString::new(), PortError::Unavailable),
            (OsString::from("bad\0path"), PortError::Unavailable),
            (OsString::from("x".repeat(32_768)), PortError::LimitExceeded),
            (
                OsString::from_wide(&vec![0; 32_768]),
                PortError::LimitExceeded,
            ),
        ] {
            let mut invalid = request();
            invalid.path = path;
            assert!(
                matches!(
                    worker.submit(invalid, &Cancellation::default()),
                    Err(error) if error == expected_error
                ),
                "invalid paths must fail before occupying the queue"
            );
        }

        let mut valid = request();
        let mut units = vec![b'x' as u16; 32_767];
        units[0] = 0xd800;
        valid.path = OsString::from_wide(&units);
        let queued = worker
            .submit(valid, &Cancellation::default())
            .expect("bounded non-NUL UTF-16 paths must retain the available queue slot");
        drop(release);
        drop(worker);
        drop((active, queued));
    }

    #[test]
    fn probe_dib_dimensions_and_storage_must_fit_request_and_byte_budget() {
        let invalid_results = [
            (
                ShellIconDib {
                    width: 33,
                    height: 1,
                    stride: 132,
                    bottom_up_bgrx: vec![0; 132],
                },
                PortError::LimitExceeded,
            ),
            (
                ShellIconDib {
                    width: 2,
                    height: 2,
                    stride: 8,
                    bottom_up_bgrx: vec![0; 8],
                },
                PortError::Unavailable,
            ),
            (
                ShellIconDib {
                    width: 32,
                    height: 32,
                    stride: 132,
                    bottom_up_bgrx: vec![0; 4224],
                },
                PortError::LimitExceeded,
            ),
        ];

        for (dib, expected_error) in invalid_results {
            let mut probe_result = Some(dib);
            let worker = ShellIconWorker::with_probe(1, move |_, _, _| {
                probe_result.take().ok_or(PortError::Unavailable)
            })
            .unwrap();
            assert!(
                matches!(
                    worker.load(request(), &Cancellation::default()),
                    Err(error) if error == expected_error
                ),
                "probe output must respect dimensions, buffer shape, and byte budget"
            );
        }
    }

    #[test]
    fn worker_result_converts_to_owned_top_down_bitmap() {
        let request = ShellIconRequest {
            pixel_size: 2,
            byte_limit: 16,
            ..request()
        };
        let response = ShellIconResponse {
            operation: request.operation,
            item: request.item,
            pixel_size: request.pixel_size,
            byte_limit: request.byte_limit,
            dib: ShellIconDib {
                width: 2,
                height: 2,
                stride: 8,
                bottom_up_bgrx: vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
            },
        };
        let ((operation, item), bitmap) = response
            .into_icon_bitmap(crate::icon_pixels::DibAlpha::Straight)
            .unwrap();
        assert_eq!((operation, item), (request.operation, request.item));
        assert_eq!(
            bitmap.pixels(),
            &[9, 10, 11, 12, 13, 14, 15, 16, 1, 2, 3, 4, 5, 6, 7, 8]
        );
    }

    #[test]
    fn conversion_uses_request_byte_limit() {
        let request = ShellIconRequest {
            pixel_size: 1,
            byte_limit: 3,
            ..request()
        };
        let response = ShellIconResponse {
            operation: request.operation,
            item: request.item,
            pixel_size: request.pixel_size,
            byte_limit: request.byte_limit,
            dib: ShellIconDib {
                width: 1,
                height: 1,
                stride: 4,
                bottom_up_bgrx: vec![0; 4],
            },
        };
        assert_eq!(
            response.into_icon_bitmap(crate::icon_pixels::DibAlpha::Opaque),
            Err(PortError::LimitExceeded)
        );
    }

    #[test]
    fn conversion_rejects_mismatched_request_dimensions() {
        let request = ShellIconRequest {
            pixel_size: 2,
            byte_limit: 16,
            ..request()
        };
        let response = ShellIconResponse {
            operation: request.operation,
            item: request.item,
            pixel_size: request.pixel_size,
            byte_limit: request.byte_limit,
            dib: ShellIconDib {
                width: 1,
                height: 1,
                stride: 4,
                bottom_up_bgrx: vec![0; 4],
            },
        };
        assert_eq!(
            response.into_icon_bitmap(crate::icon_pixels::DibAlpha::Opaque),
            Err(PortError::LimitExceeded)
        );
    }

    #[test]
    fn worker_rejects_unbounded_or_empty_queue_limits() {
        assert!(matches!(
            ShellIconWorker::new(0),
            Err(PortError::LimitExceeded)
        ));
        assert!(matches!(
            ShellIconWorker::new(MAX_QUEUED_ICON_REQUESTS + 1),
            Err(PortError::LimitExceeded)
        ));
    }

    #[test]
    fn pre_cancelled_request_never_reaches_the_native_worker() {
        let worker =
            ShellIconWorker::with_probe(1, |_, _, _| panic!("probe must not run")).unwrap();
        let cancellation = Cancellation::default();
        cancellation.cancel();

        assert!(matches!(
            worker.load(request(), &cancellation),
            Err(PortError::Cancelled)
        ));
    }

    #[test]
    fn full_queue_returns_limit_exceeded_without_blocking() {
        let (started_sender, started_receiver) = mpsc::channel();
        let (release_sender, release_receiver) = mpsc::channel();
        let worker =
            ShellIconWorker::with_probe(1, blocking_probe(started_sender, release_receiver))
                .unwrap();

        thread::scope(|scope| {
            let load_worker = &worker;
            let loading =
                scope.spawn(move || load_worker.load(request(), &Cancellation::default()));
            started_receiver.recv().unwrap();
            let _queued = enqueue(&worker, Arc::new(AtomicBool::new(false)));
            assert!(matches!(
                worker.load(request(), &Cancellation::default()),
                Err(PortError::LimitExceeded)
            ));
            release_sender.send(()).unwrap();
            assert!(loading.join().unwrap().is_ok());
        });
    }

    #[test]
    fn abandoned_queued_request_does_not_run_probe() {
        let (started_sender, started_receiver) = mpsc::channel();
        let (release_sender, release_receiver) = mpsc::channel();
        let calls = Arc::new(AtomicUsize::new(0));
        let probe_calls = Arc::clone(&calls);
        let worker = ShellIconWorker::with_probe(1, move |_, _, _| {
            if probe_calls.fetch_add(1, Ordering::SeqCst) == 0 {
                let _ = started_sender.send(());
                release_receiver.recv().unwrap();
            }
            Ok(dib())
        })
        .unwrap();

        thread::scope(|scope| {
            let load_worker = &worker;
            let loading =
                scope.spawn(move || load_worker.load(request(), &Cancellation::default()));
            started_receiver.recv().unwrap();
            let abandoned = Arc::new(AtomicBool::new(false));
            let queued_response = enqueue(&worker, Arc::clone(&abandoned));
            abandoned.store(true, Ordering::Release);
            release_sender.send(()).unwrap();
            assert!(loading.join().unwrap().is_ok());
            assert!(matches!(
                queued_response.recv().unwrap(),
                Err(PortError::Cancelled)
            ));
        });
        drop(worker);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn drop_waits_for_in_flight_probe() {
        let (started_sender, started_receiver) = mpsc::channel();
        let (release_sender, release_receiver) = mpsc::channel();
        let worker =
            ShellIconWorker::with_probe(1, blocking_probe(started_sender, release_receiver))
                .unwrap();
        let _response = enqueue(&worker, Arc::new(AtomicBool::new(false)));
        started_receiver.recv().unwrap();
        let (dropped_sender, dropped_receiver) = mpsc::channel();

        let dropping = thread::spawn(move || {
            drop(worker);
            dropped_sender.send(()).unwrap();
        });
        // A bounded wait gives a non-joining Drop time to report and fail the test.
        assert_eq!(
            dropped_receiver.recv_timeout(std::time::Duration::from_millis(200)),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
        release_sender.send(()).unwrap();
        dropped_receiver.recv().unwrap();
        dropping.join().unwrap();
    }

    #[test]
    fn panicking_probe_makes_later_calls_unavailable() {
        let worker = ShellIconWorker::with_probe(1, |_, _, _| -> Result<ShellIconDib, PortError> {
            panic!("injected probe panic")
        })
        .unwrap();

        assert!(matches!(
            worker.load(request(), &Cancellation::default()),
            Err(PortError::Unavailable)
        ));
        assert!(matches!(
            worker.load(request(), &Cancellation::default()),
            Err(PortError::Unavailable)
        ));
    }
}
