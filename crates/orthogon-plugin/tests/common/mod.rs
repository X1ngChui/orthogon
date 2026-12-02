//! A minimal in-process CLAP host: drives the real plug-in (the nice-plug CLAP wrapper around
//! `Orthogon`) through its C entry point, as a DAW would, on the test thread.
#![allow(dead_code)]

#[path = "../../../orthogon-dsp/tests/common/verify.rs"]
pub mod verify;

use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::events::{
    CLAP_CORE_EVENT_SPACE_ID, CLAP_EVENT_PARAM_VALUE, CLAP_EVENT_TRANSPORT,
    CLAP_TRANSPORT_HAS_SECONDS_TIMELINE, CLAP_TRANSPORT_HAS_TEMPO, CLAP_TRANSPORT_IS_LOOP_ACTIVE,
    CLAP_TRANSPORT_IS_PLAYING, clap_event_header, clap_event_param_value, clap_event_transport,
    clap_input_events, clap_output_events,
};
use clap_sys::ext::latency::{CLAP_EXT_LATENCY, clap_plugin_latency};
use clap_sys::ext::params::{CLAP_EXT_PARAMS, clap_param_info, clap_plugin_params};
use clap_sys::ext::state::{CLAP_EXT_STATE, clap_plugin_state};
use clap_sys::ext::tail::{CLAP_EXT_TAIL, clap_plugin_tail};
use clap_sys::factory::plugin_factory::{CLAP_PLUGIN_FACTORY_ID, clap_plugin_factory};
use clap_sys::fixedpoint::CLAP_SECTIME_FACTOR;
use clap_sys::host::clap_host;
use clap_sys::plugin::clap_plugin;
use clap_sys::process::clap_process_status;
use clap_sys::stream::{clap_istream, clap_ostream};
use clap_sys::version::CLAP_VERSION;
use std::ffi::{CStr, CString, c_char, c_void};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering};

/// A parameter as the host sees it.
#[derive(Clone, Debug)]
pub struct ParamInfo {
    pub id: u32,
    pub name: String,
    pub flags: u32,
    pub min: f64,
    pub max: f64,
    pub default: f64,
}

/// A parameter change at a sample offset within a process call.
#[derive(Clone, Copy, Debug)]
pub struct ParamEvent {
    pub time: u32,
    pub id: u32,
    pub value: f64,
}

/// Transport state sent with a process call (seconds timeline, as most CLAP hosts send it).
#[derive(Clone, Copy, Debug)]
pub struct Transport {
    pub playing: bool,
    pub pos_seconds: f64,
    pub loop_seconds: Option<(f64, f64)>,
}

#[derive(Debug, Default)]
struct HostFlags {
    callback: AtomicBool,
    restart: AtomicBool,
}

unsafe extern "C" fn host_get_extension(_: *const clap_host, _: *const c_char) -> *const c_void {
    null()
}
unsafe extern "C" fn host_request_restart(h: *const clap_host) {
    unsafe { host_flags(h) }
        .restart
        .store(true, Ordering::SeqCst);
}
unsafe extern "C" fn host_request_process(_: *const clap_host) {}
unsafe extern "C" fn host_request_callback(h: *const clap_host) {
    unsafe { host_flags(h) }
        .callback
        .store(true, Ordering::SeqCst);
}
unsafe fn host_flags<'a>(h: *const clap_host) -> &'a HostFlags {
    unsafe { &*((*h).host_data as *const HostFlags) }
}

struct EventList {
    params: Vec<clap_event_param_value>,
}

unsafe extern "C" fn events_size(list: *const clap_input_events) -> u32 {
    let l = unsafe { &*((*list).ctx as *const EventList) };
    l.params.len() as u32
}
unsafe extern "C" fn events_get(
    list: *const clap_input_events,
    i: u32,
) -> *const clap_event_header {
    let l = unsafe { &*((*list).ctx as *const EventList) };
    &l.params[i as usize].header
}
unsafe extern "C" fn out_push(_: *const clap_output_events, _: *const clap_event_header) -> bool {
    true
}

unsafe extern "C" fn ostream_write(s: *const clap_ostream, buf: *const c_void, size: u64) -> i64 {
    let out = unsafe { &mut *((*s).ctx as *mut Vec<u8>) };
    let bytes = unsafe { std::slice::from_raw_parts(buf as *const u8, size as usize) };
    out.extend_from_slice(bytes);
    size as i64
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

unsafe extern "C" fn istream_read(s: *const clap_istream, buf: *mut c_void, size: u64) -> i64 {
    let r = unsafe { &mut *((*s).ctx as *mut Reader) };
    let n = (size as usize).min(r.data.len() - r.pos);
    unsafe { std::ptr::copy_nonoverlapping(r.data[r.pos..].as_ptr(), buf as *mut u8, n) };
    r.pos += n;
    n as i64
}

/// One plug-in instance.
pub struct Instance {
    plugin: *const clap_plugin,
    _host: Box<clap_host>,
    flags: Box<HostFlags>,
    params: *const clap_plugin_params,
    state: *const clap_plugin_state,
    latency: *const clap_plugin_latency,
    tail: *const clap_plugin_tail,
    active: bool,
}

impl Instance {
    /// Creates and initialises an instance through the CLAP factory.
    pub fn new() -> Self {
        let entry = &orthogon_plugin::clap_entry;
        unsafe {
            assert!((entry.init.unwrap())(c"".as_ptr()));
            let factory = (entry.get_factory.unwrap())(CLAP_PLUGIN_FACTORY_ID.as_ptr())
                as *const clap_plugin_factory;
            assert!(!factory.is_null());
            let flags = Box::new(HostFlags::default());
            let host = Box::new(clap_host {
                clap_version: CLAP_VERSION,
                host_data: &*flags as *const HostFlags as *mut c_void,
                name: c"orthogon-test-host".as_ptr(),
                vendor: c"test".as_ptr(),
                url: c"".as_ptr(),
                version: c"0".as_ptr(),
                get_extension: Some(host_get_extension),
                request_restart: Some(host_request_restart),
                request_process: Some(host_request_process),
                request_callback: Some(host_request_callback),
            });
            let id = CString::new(orthogon_plugin::brand::CLAP_ID).unwrap();
            let plugin = ((*factory).create_plugin.unwrap())(factory, &*host, id.as_ptr());
            assert!(!plugin.is_null(), "factory did not create the plug-in");
            assert!(((*plugin).init.unwrap())(plugin));
            let ext = |id: &CStr| ((*plugin).get_extension.unwrap())(plugin, id.as_ptr());
            let s = Self {
                plugin,
                params: ext(CLAP_EXT_PARAMS) as *const clap_plugin_params,
                state: ext(CLAP_EXT_STATE) as *const clap_plugin_state,
                latency: ext(CLAP_EXT_LATENCY) as *const clap_plugin_latency,
                tail: ext(CLAP_EXT_TAIL) as *const clap_plugin_tail,
                _host: host,
                flags,
                active: false,
            };
            assert!(!s.params.is_null() && !s.state.is_null());
            assert!(!s.latency.is_null() && !s.tail.is_null());
            s
        }
    }

    /// Activates for `sample_rate` and blocks of up to `max_frames`, and starts processing.
    pub fn activate(&mut self, sample_rate: f64, max_frames: u32) {
        unsafe {
            let p = self.plugin;
            assert!(((*p).activate.unwrap())(p, sample_rate, 1, max_frames));
            assert!(((*p).start_processing.unwrap())(p));
        }
        self.active = true;
        self.main_thread();
    }

    pub fn deactivate(&mut self) {
        if self.active {
            unsafe {
                let p = self.plugin;
                ((*p).stop_processing.unwrap())(p);
                ((*p).deactivate.unwrap())(p);
            }
            self.active = false;
        }
    }

    /// Runs the main-thread callback if the plug-in requested one.
    pub fn main_thread(&self) {
        if self.flags.callback.swap(false, Ordering::SeqCst) {
            unsafe { ((*self.plugin).on_main_thread.unwrap())(self.plugin) };
        }
    }

    /// Whether the plug-in asked the host to restart it (e.g. for a latency change).
    pub fn take_restart_request(&self) -> bool {
        self.flags.restart.swap(false, Ordering::SeqCst)
    }

    pub fn params(&self) -> Vec<ParamInfo> {
        unsafe {
            let ext = &*self.params;
            let n = (ext.count.unwrap())(self.plugin);
            (0..n)
                .map(|i| {
                    let mut info: clap_param_info = std::mem::zeroed();
                    assert!((ext.get_info.unwrap())(self.plugin, i, &mut info));
                    ParamInfo {
                        id: info.id,
                        name: CStr::from_ptr(info.name.as_ptr())
                            .to_string_lossy()
                            .into_owned(),
                        flags: info.flags,
                        min: info.min_value,
                        max: info.max_value,
                        default: info.default_value,
                    }
                })
                .collect()
        }
    }

    /// The parameter with this display name.
    /// The parameter with the frozen string ID `id` (display names may change; IDs do not).
    pub fn param(&self, id: &str) -> ParamInfo {
        let hash = param_hash(id);
        self.params()
            .into_iter()
            .find(|p| p.id == hash)
            .unwrap_or_else(|| panic!("no parameter with ID {id}"))
    }

    /// Current value of a parameter in the host's units.
    pub fn value(&self, id: u32) -> f64 {
        let mut v = 0.0;
        unsafe { assert!(((*self.params).get_value.unwrap())(self.plugin, id, &mut v)) };
        v
    }

    /// Applies parameter changes outside of processing.
    pub fn flush(&self, events: &[ParamEvent]) {
        let list = EventList {
            params: events.iter().map(param_event).collect(),
        };
        let input = clap_input_events {
            ctx: &list as *const EventList as *mut c_void,
            size: Some(events_size),
            get: Some(events_get),
        };
        let output = clap_output_events {
            ctx: null_mut(),
            try_push: Some(out_push),
        };
        unsafe { ((*self.params).flush.unwrap())(self.plugin, &input, &output) };
    }

    /// Processes one block (`left`/`right` in, `out_l`/`out_r` out).
    pub fn process(
        &self,
        left: &[f32],
        right: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
        events: &[ParamEvent],
        transport: Option<Transport>,
    ) -> clap_process_status {
        let n = left.len();
        assert!(right.len() == n && out_l.len() == n && out_r.len() == n);
        let mut in_ptrs = [left.as_ptr() as *mut f32, right.as_ptr() as *mut f32];
        let mut out_ptrs = [out_l.as_mut_ptr(), out_r.as_mut_ptr()];
        let inputs = clap_audio_buffer {
            data32: in_ptrs.as_mut_ptr(),
            data64: null_mut(),
            channel_count: 2,
            latency: 0,
            constant_mask: 0,
        };
        let mut outputs = clap_audio_buffer {
            data32: out_ptrs.as_mut_ptr(),
            data64: null_mut(),
            channel_count: 2,
            latency: 0,
            constant_mask: 0,
        };
        let list = EventList {
            params: events.iter().map(param_event).collect(),
        };
        let in_events = clap_input_events {
            ctx: &list as *const EventList as *mut c_void,
            size: Some(events_size),
            get: Some(events_get),
        };
        let out_events = clap_output_events {
            ctx: null_mut(),
            try_push: Some(out_push),
        };
        let transport = transport.map(transport_event);
        let process = clap_sys::process::clap_process {
            steady_time: -1,
            frames_count: n as u32,
            transport: transport.as_ref().map_or(null(), |t| t as *const _),
            audio_inputs: &inputs,
            audio_outputs: &mut outputs,
            audio_inputs_count: 1,
            audio_outputs_count: 1,
            in_events: &in_events,
            out_events: &out_events,
        };
        let status = unsafe { ((*self.plugin).process.unwrap())(self.plugin, &process) };
        self.main_thread();
        status
    }

    /// The host's reset (e.g. after a transport relocation).
    pub fn reset(&self) {
        unsafe { ((*self.plugin).reset.unwrap())(self.plugin) };
    }

    pub fn latency(&self) -> u32 {
        unsafe { ((*self.latency).get.unwrap())(self.plugin) }
    }

    pub fn tail(&self) -> u32 {
        unsafe { ((*self.tail).get.unwrap())(self.plugin) }
    }

    /// Saves the state as the host would store it in a project.
    pub fn save(&self) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::new();
        let stream = clap_ostream {
            ctx: &mut out as *mut Vec<u8> as *mut c_void,
            write: Some(ostream_write),
        };
        unsafe { assert!(((*self.state).save.unwrap())(self.plugin, &stream)) };
        out
    }

    /// Loads a saved state; returns whether the plug-in accepted it.
    pub fn load(&self, data: &[u8]) -> bool {
        let mut reader = Reader { data, pos: 0 };
        let stream = clap_istream {
            ctx: &mut reader as *mut Reader as *mut c_void,
            read: Some(istream_read),
        };
        let ok = unsafe { ((*self.state).load.unwrap())(self.plugin, &stream) };
        self.main_thread();
        ok
    }
}

// SAFETY: the CLAP threading rules are followed by the tests: `process` and `reset` run on one
// audio thread at a time, everything else on the creating (main) thread.
unsafe impl Send for Instance {}
unsafe impl Sync for Instance {}

impl Drop for Instance {
    fn drop(&mut self) {
        self.deactivate();
        unsafe { ((*self.plugin).destroy.unwrap())(self.plugin) };
    }
}

fn param_event(e: &ParamEvent) -> clap_event_param_value {
    clap_event_param_value {
        header: clap_event_header {
            size: std::mem::size_of::<clap_event_param_value>() as u32,
            time: e.time,
            space_id: CLAP_CORE_EVENT_SPACE_ID,
            type_: CLAP_EVENT_PARAM_VALUE,
            flags: 0,
        },
        param_id: e.id,
        cookie: null_mut(),
        note_id: -1,
        port_index: -1,
        channel: -1,
        key: -1,
        value: e.value,
    }
}

fn sectime(s: f64) -> i64 {
    (s * CLAP_SECTIME_FACTOR as f64).round() as i64
}

fn transport_event(t: Transport) -> clap_event_transport {
    let mut flags = CLAP_TRANSPORT_HAS_SECONDS_TIMELINE | CLAP_TRANSPORT_HAS_TEMPO;
    if t.playing {
        flags |= CLAP_TRANSPORT_IS_PLAYING;
    }
    let (ls, le) = t.loop_seconds.unwrap_or((0.0, 0.0));
    if t.loop_seconds.is_some() {
        flags |= CLAP_TRANSPORT_IS_LOOP_ACTIVE;
    }
    clap_event_transport {
        header: clap_event_header {
            size: std::mem::size_of::<clap_event_transport>() as u32,
            time: 0,
            space_id: CLAP_CORE_EVENT_SPACE_ID,
            type_: CLAP_EVENT_TRANSPORT,
            flags: 0,
        },
        flags,
        song_pos_beats: 0,
        song_pos_seconds: sectime(t.pos_seconds),
        tempo: 120.0,
        tempo_inc: 0.0,
        loop_start_beats: 0,
        loop_end_beats: 0,
        loop_start_seconds: sectime(ls),
        loop_end_seconds: sectime(le),
        bar_start: 0,
        bar_number: 0,
        tsig_num: 4,
        tsig_denom: 4,
    }
}

/// Deterministic white noise in [−peak, peak] (SplitMix64).
pub fn noise(n: usize, seed: u64, peak: f32) -> Vec<f32> {
    let mut s = seed;
    (0..n)
        .map(|_| {
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^= z >> 31;
            ((z >> 11) as f64 * (2.0 / (1u64 << 53) as f64) - 1.0) as f32 * peak
        })
        .collect()
}

/// Deterministic uniform integers (SplitMix64).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }
    pub fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z % n as u64) as usize
    }
}

/// nice-plug 0.4.2's VST3/CLAP parameter number: a 31-bit hash of the string ID.
pub fn param_hash(id: &str) -> u32 {
    let mut hash: u32 = 0;
    for c in id.bytes() {
        hash = hash.wrapping_mul(31).wrapping_add(u32::from(c));
    }
    hash & !(1 << 31)
}
