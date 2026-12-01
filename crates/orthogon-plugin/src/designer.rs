//! Designer: a worker thread that designs kernel and coefficient sets off the audio thread and
//! drops the retired ones.
//!
//! The audio thread and the worker communicate only through wait-free single-producer
//! single-consumer queues (`rtrb`); the audio thread never locks or allocates. It wakes the
//! worker with `Thread::unpark`, which neither locks nor allocates. Requests carry a sequence
//! number; the worker designs only the newest pending request.

use orthogon_dsp::{Design, DesignSpec};
use rtrb::{Consumer, Producer, RingBuffer};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::{self, JoinHandle, Thread};
use std::time::Duration;

const REQUESTS: usize = 16;
const RESULTS: usize = 4;
const RETIRED: usize = 16;

#[derive(Debug, Default)]
struct Shared {
    quit: AtomicBool,
    /// Sequence number of the newest request handled (its result is queued).
    done: AtomicU64,
}

/// Audio-thread side of the designer. Dropping it stops and joins the worker.
#[derive(Debug)]
pub struct Designer {
    requests: Producer<(u64, DesignSpec)>,
    results: Consumer<Design>,
    retired: Producer<Design>,
    shared: Arc<Shared>,
    worker: Thread,
    handle: Option<JoinHandle<()>>,
    sent: u64,
}

impl Designer {
    /// Starts the worker thread. Call off the audio thread.
    pub fn spawn() -> Self {
        let (requests, req_rx) = RingBuffer::new(REQUESTS);
        let (res_tx, results) = RingBuffer::new(RESULTS);
        let (retired, ret_rx) = RingBuffer::new(RETIRED);
        let shared = Arc::new(Shared::default());
        let worker_shared = Arc::clone(&shared);
        let handle = thread::Builder::new()
            .name("orthogon-designer".into())
            .spawn(move || run(req_rx, res_tx, ret_rx, &worker_shared))
            .expect("spawn the kernel designer thread");
        Self {
            requests,
            results,
            retired,
            shared,
            worker: handle.thread().clone(),
            handle: Some(handle),
            sent: 0,
        }
    }

    /// Queues a design request. Returns `false` if the queue is full (retry later).
    /// Real-time safe.
    pub fn request(&mut self, spec: DesignSpec) -> bool {
        if self.requests.push((self.sent + 1, spec)).is_err() {
            return false;
        }
        self.sent += 1;
        self.worker.unpark();
        true
    }

    /// Takes a finished design, if any. Real-time safe.
    pub fn poll(&mut self) -> Option<Design> {
        self.results.pop().ok()
    }

    /// Hands a retired design to the worker to be dropped there. Returns it back if the queue
    /// is full. Real-time safe.
    pub fn retire(&mut self, set: Design) -> Result<(), Design> {
        match self.retired.push(set) {
            Ok(()) => {
                self.worker.unpark();
                Ok(())
            }
            Err(rtrb::PushError::Full(set)) => Err(set),
        }
    }

    /// Blocks until every request sent so far has been designed and queued. For tests and
    /// offline use only (not real-time safe).
    pub fn wait_idle(&self) {
        while self.shared.done.load(Ordering::Acquire) < self.sent {
            self.worker.unpark();
            thread::sleep(Duration::from_millis(1));
        }
    }
}

impl Drop for Designer {
    fn drop(&mut self) {
        self.shared.quit.store(true, Ordering::Release);
        self.worker.unpark();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn run(
    mut requests: Consumer<(u64, DesignSpec)>,
    mut results: Producer<Design>,
    mut retired: Consumer<Design>,
    shared: &Shared,
) {
    while !shared.quit.load(Ordering::Acquire) {
        while let Ok(set) = retired.pop() {
            drop(set);
        }
        let mut latest = None;
        while let Ok(req) = requests.pop() {
            latest = Some(req);
        }
        let Some((seq, spec)) = latest else {
            thread::park_timeout(Duration::from_millis(100));
            continue;
        };
        let mut set = spec.design();
        loop {
            match results.push(set) {
                Ok(()) => break,
                Err(rtrb::PushError::Full(back)) => {
                    if shared.quit.load(Ordering::Acquire) {
                        return;
                    }
                    set = back;
                    thread::park_timeout(Duration::from_millis(5));
                }
            }
        }
        shared.done.store(seq, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orthogon_dsp::design::{FirTolerance, FocusSpec};
    use orthogon_dsp::{FirDesignSpec, IirOrder, IirSpec};

    fn spec(fe: f64) -> DesignSpec {
        DesignSpec::Fir(FirDesignSpec {
            sample_rate: 48_000.0,
            accuracy_edge_hz: fe,
            tolerance: FirTolerance::Db0p1,
            focus: FocusSpec::OFF,
            block_size: 256,
        })
    }

    fn fir_spec(d: &Design) -> DesignSpec {
        match d {
            Design::Fir(s) => DesignSpec::Fir(s.spec),
            Design::Iir(s) => DesignSpec::Iir(s.spec),
        }
    }

    #[test]
    fn designs_the_newest_request_and_drops_retired_sets() {
        let mut d = Designer::spawn();
        assert!(d.request(spec(20.0)));
        d.wait_idle();
        let first = d.poll().expect("a kernel set");
        assert_eq!(fir_spec(&first), spec(20.0));
        // A burst of requests: the last one is always designed.
        for fe in [25.0, 30.0, 35.0, 40.0] {
            assert!(d.request(spec(fe)));
        }
        let iir = DesignSpec::Iir(IirSpec {
            sample_rate: 48_000.0,
            accuracy_edge_hz: 10.0,
            order: IirOrder::Auto,
            focus: FocusSpec::OFF,
        });
        assert!(d.request(iir));
        d.wait_idle();
        let mut last = None;
        while let Some(s) = d.poll() {
            last = Some(fir_spec(&s));
        }
        assert_eq!(last, Some(iir));
        assert!(d.retire(first).is_ok());
        drop(d); // joins the worker
    }
}
