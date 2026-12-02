//! Data between the audio thread and the editor: output peaks, the measured correlation, scope
//! samples and the engine status go to the editor; the Mono audition (decision D50) comes from
//! it.
//!
//! The audio side ([`Tap`]) only does atomic loads and stores and pushes into wait-free queues
//! (`rtrb`); nothing on it allocates, locks or blocks, and a full queue just skips the data. The
//! editor side ([`Feed`]) drains the queues once per frame.

use orthogon_dsp::{Monitor, ReadOuts};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Scope samples kept in the queue (about 0.7 s at the scope rate).
const SCOPE_CAPACITY: usize = 8192;
/// Nominal rate at which output samples are sent to the scope, in Hz (the content of interest is
/// below a few hundred hertz).
pub const SCOPE_RATE_HZ: f64 = 12_000.0;

/// Every how many output samples one is sent to the scope at `sample_rate`; the scope's rate
/// is `sample_rate / scope_step(sample_rate)`.
pub fn scope_step(sample_rate: f64) -> usize {
    (sample_rate / SCOPE_RATE_HZ).round().max(1.0) as usize
}
/// Time constant of the measured correlation, in seconds.
const CORRELATION_SECONDS: f64 = 0.3;

/// What the editor shows about the engine: the read-outs of the design producing the output,
/// and whether a requested change is still being designed, warmed up or crossfaded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Status {
    /// Read-outs of the active design and the current parameter targets.
    pub readouts: ReadOuts,
    /// A structural change has been requested and is not yet fully applied.
    pub updating: bool,
    /// Sample rate in Hz.
    pub sample_rate: f64,
}

/// State shared by both sides.
#[derive(Debug, Default)]
struct Shared {
    /// Largest |sample| since the editor last read it, as `f32` bits (left, right, mono
    /// fold-down `(L + R)/2`). Non-negative floats order like their bit patterns, so
    /// `fetch_max` on the bits is a maximum of the values.
    peaks: [AtomicU32; 3],
    /// Measured correlation of the output (`f32` bits); NaN while the output is silent.
    correlation: AtomicU32,
    /// The editor is open: only then are scope samples sent and the audition applied.
    open: AtomicBool,
    /// The editor's Mono audition is on.
    mono: AtomicBool,
}

/// Creates the two ends.
pub fn channel() -> (Tap, Feed) {
    let shared = Arc::new(Shared::default());
    shared
        .correlation
        .store(f32::NAN.to_bits(), Ordering::Relaxed);
    let (scope_tx, scope_rx) = rtrb::RingBuffer::new(SCOPE_CAPACITY);
    let (status_tx, status_rx) = rtrb::RingBuffer::new(4);
    (
        Tap {
            shared: shared.clone(),
            scope: scope_tx,
            status: status_tx,
            sent: None,
            sums: [0.0; 3],
            phase: 0,
        },
        Feed {
            shared,
            scope: scope_rx,
            status: status_rx,
            latest: None,
        },
    )
}

/// Audio-thread end.
#[derive(Debug)]
pub struct Tap {
    shared: Arc<Shared>,
    scope: rtrb::Producer<[f32; 2]>,
    status: rtrb::Producer<Status>,
    /// Last status delivered to the queue.
    sent: Option<Status>,
    /// Exponentially weighted sums `Σ L·R`, `Σ L²`, `Σ R²`.
    sums: [f64; 3],
    /// Scope decimation phase: output samples until the next one is sent.
    phase: usize,
}

impl Tap {
    /// Takes one processed output buffer. Real-time safe.
    pub fn feed(&mut self, left: &[f32], right: &[f32], sample_rate: f64) {
        let n = left.len().min(right.len());
        if n == 0 {
            return;
        }
        let (mut pl, mut pr, mut pm) = (0.0f32, 0.0f32, 0.0f32);
        let (mut lr, mut ll, mut rr) = (0.0f64, 0.0f64, 0.0f64);
        for (&l, &r) in left[..n].iter().zip(&right[..n]) {
            pl = pl.max(l.abs());
            pr = pr.max(r.abs());
            pm = pm.max((0.5 * (l + r)).abs());
            let (l, r) = (f64::from(l), f64::from(r));
            lr += l * r;
            ll += l * l;
            rr += r * r;
        }
        for (slot, v) in self.shared.peaks.iter().zip([pl, pr, pm]) {
            if v.is_finite() {
                slot.fetch_max(v.to_bits(), Ordering::Relaxed);
            }
        }
        let a = (-(n as f64) / (CORRELATION_SECONDS * sample_rate)).exp();
        for (s, v) in self.sums.iter_mut().zip([lr, ll, rr]) {
            *s = a * *s + v;
        }
        let [lr, ll, rr] = self.sums;
        // Below about −150 dBFS RMS the correlation is undefined (silence).
        let corr = if ll * rr > 1e-30 * (CORRELATION_SECONDS * sample_rate).powi(2) {
            (lr / (ll * rr).sqrt()) as f32
        } else {
            f32::NAN
        };
        self.shared
            .correlation
            .store(corr.to_bits(), Ordering::Relaxed);

        if self.shared.open.load(Ordering::Relaxed) {
            let step = scope_step(sample_rate);
            let mut i = self.phase;
            while i < n {
                if self.scope.push([left[i], right[i]]).is_err() {
                    break;
                }
                i += step;
            }
            self.phase = i.saturating_sub(n);
        }
    }

    /// The monitor mode to apply: the mono sum while the editor is open with the Mono audition
    /// on, otherwise the normal output. Real-time safe.
    pub fn audition(&self) -> Monitor {
        if self.shared.open.load(Ordering::Relaxed) && self.shared.mono.load(Ordering::Relaxed) {
            Monitor::Mono
        } else {
            Monitor::Stereo
        }
    }

    /// Publishes the engine status when it has changed. Real-time safe.
    pub fn status(&mut self, status: Status) {
        if self.sent != Some(status) && self.status.push(status).is_ok() {
            self.sent = Some(status);
        }
    }
}

/// Editor end.
#[derive(Debug)]
pub struct Feed {
    shared: Arc<Shared>,
    scope: rtrb::Consumer<[f32; 2]>,
    status: rtrb::Consumer<Status>,
    latest: Option<Status>,
}

impl Feed {
    /// Tells the audio side whether the editor is open (scope samples are sent and the audition
    /// applied only then). Opening or closing ends any audition.
    pub fn set_open(&self, open: bool) {
        self.shared.mono.store(false, Ordering::Relaxed);
        self.shared.open.store(open, Ordering::Relaxed);
    }

    /// Turns the Mono audition on or off (applied while the editor is open).
    pub fn set_mono_audition(&self, on: bool) {
        self.shared.mono.store(on, Ordering::Relaxed);
    }

    /// Largest |sample| of left, right and the mono fold-down since the last call.
    pub fn take_peaks(&self) -> [f32; 3] {
        self.shared
            .peaks
            .each_ref()
            .map(|p| f32::from_bits(p.swap(0, Ordering::Relaxed)))
    }

    /// Measured correlation of the output; `None` while it is silent.
    pub fn correlation(&self) -> Option<f32> {
        let c = f32::from_bits(self.shared.correlation.load(Ordering::Relaxed));
        c.is_finite().then_some(c)
    }

    /// Appends the scope samples received since the last call to `out`.
    pub fn drain_scope(&mut self, out: &mut impl Extend<[f32; 2]>) {
        let n = self.scope.slots();
        if let Ok(chunk) = self.scope.read_chunk(n) {
            out.extend(chunk);
        }
    }

    /// The newest engine status, if any has been received.
    pub fn status(&mut self) -> Option<Status> {
        while let Ok(s) = self.status.pop() {
            self.latest = Some(s);
        }
        self.latest
    }
}
