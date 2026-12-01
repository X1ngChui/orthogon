//! Coefficient sets of the zero-latency engine: quadrature pair plus focus profile, designed
//! off the audio thread and handed to the engine as a `Box`.

use super::pair::{self, QuadraturePair};
use super::sections::{P_SECTIONS, Profile, Q_SECTIONS};
use crate::design::FocusSpec;

/// Order of the quadrature pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IirOrder {
    /// Least order with `ε ≤ 0.1°` ([`pair::AUTO_EPS_DEG`]).
    Auto,
    /// Fixed order (6–16 in the plug-in).
    Fixed(usize),
}

/// Smallest manual order.
pub const IIR_ORDER_MIN: usize = 6;
/// Largest manual order.
pub const IIR_ORDER_MAX: usize = 16;

/// Structural parameters of a zero-latency coefficient set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IirSpec {
    /// Sample rate in Hz.
    pub sample_rate: f64,
    /// Accuracy edge `fe` in Hz (also the infrasonic guard's edge).
    pub accuracy_edge_hz: f64,
    /// Order of the quadrature pair.
    pub order: IirOrder,
    /// Focus band (`FocusSpec::OFF` for none).
    pub focus: FocusSpec,
}

/// Decay used for the reported tail: the slowest mode falls by 120 dB.
const TAIL_DECAY: f64 = 1e-6;
/// Decay used for the warm-up of a new set before its crossfade: 80 dB.
const WARMUP_DECAY: f64 = 1e-4;
/// Margin for cascaded (repeated) poles, whose envelope decays more slowly than `r^n`.
const MULTIPLICITY_MARGIN: f64 = 1.5;

/// A complete coefficient set.
#[derive(Clone, Debug)]
pub struct IirSet {
    /// The specification it was designed from.
    pub spec: IirSpec,
    /// Quadrature pair.
    pub pair: QuadraturePair,
    /// Focus profile with the infrasonic guard.
    pub profile: Profile,
    /// Profile sections as four-lane coefficients `[b0, b1, b2, a1, a2]` for the lanes
    /// `[P·mid, Q·mid, P·side, Q·side]` (the all-pass padded with identities).
    pub(crate) lanes: [[[f64; 4]; 5]; Q_SECTIONS],
    /// Tail length in samples.
    tail: usize,
    /// Warm-up length in samples.
    warmup: usize,
}

impl IirSet {
    /// Designs the pair and the profile. Call off the audio thread.
    pub fn design(spec: &IirSpec) -> Self {
        let fs = spec.sample_rate;
        let fe = spec.accuracy_edge_hz;
        let n = match spec.order {
            IirOrder::Auto => pair::auto_order(fs, fe, pair::AUTO_EPS_DEG),
            IirOrder::Fixed(n) => n,
        };
        let pair = QuadraturePair::design(n, fs, fe);
        let profile = Profile::design(&spec.focus, fe, fs);
        let mut lanes = [[[0.0; 4]; 5]; Q_SECTIONS];
        for (s, lane) in lanes.iter_mut().enumerate() {
            let p = if s < P_SECTIONS {
                profile.p[s]
            } else {
                super::sections::Biquad::IDENTITY
            };
            let (pc, qc) = (p.coeffs(), profile.q[s].coeffs());
            for k in 0..5 {
                lane[k] = [pc[k], qc[k], pc[k], qc[k]];
            }
        }
        let r = pair.max_pole_radius().max(profile.max_pole_radius());
        let decay_len = |level: f64| (MULTIPLICITY_MARGIN * level.ln() / r.ln()).ceil() as usize;
        Self {
            spec: *spec,
            pair,
            profile,
            lanes,
            tail: decay_len(TAIL_DECAY),
            warmup: decay_len(WARMUP_DECAY),
        }
    }

    /// Latency: none.
    pub fn latency(&self) -> usize {
        0
    }

    /// Tail length in samples: the slowest mode of any section decays by 120 dB (with a margin
    /// for repeated poles).
    pub fn tail(&self) -> usize {
        self.tail
    }

    /// Samples a newly installed set runs alongside the active one before it is crossfaded in:
    /// its filters start from rest, and the error from the missing history decays by 80 dB.
    pub fn warmup(&self) -> usize {
        self.warmup
    }

    /// Order of the pair.
    pub fn order(&self) -> usize {
        self.pair.n
    }
}
