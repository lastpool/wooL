//! The copy queue's own time, with `WOOL_CARD_TIMES` (`crate::cardzones`
//! measures the host queues' lists, not this one): each list the copy queue
//! is sent (`Host::copy_send_refs`) takes a timestamp at its start and one
//! at its end, resolved into a read-back buffer in the same list, and read
//! once the copy queue's fence has passed the signal behind it. From them,
//! per frame: how long the copy queue ran, each list's time, how long a list
//! stood between its send and its start (behind the lists before it, or a
//! wait the queue was given: the tile mappings', [`tile_wait`]), and a fit of
//! a list's time to its copies and its bytes.
//!
//! Nothing is timed without the switch, or where the device has no
//! timestamps on copy queues (said once).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use windows::Win32::Graphics::Direct3D12::{
    D3D12_FEATURE_D3D12_OPTIONS3, D3D12_FEATURE_DATA_D3D12_OPTIONS3, D3D12_HEAP_FLAG_NONE, D3D12_HEAP_PROPERTIES,
    D3D12_HEAP_TYPE_READBACK, D3D12_QUERY_HEAP_DESC, D3D12_QUERY_HEAP_TYPE_COPY_QUEUE_TIMESTAMP,
    D3D12_QUERY_TYPE_TIMESTAMP, D3D12_RESOURCE_DESC, D3D12_RESOURCE_DIMENSION_BUFFER, D3D12_RESOURCE_STATE_COPY_DEST,
    D3D12_TEXTURE_LAYOUT_ROW_MAJOR, ID3D12CommandQueue, ID3D12GraphicsCommandList, ID3D12QueryHeap, ID3D12Resource,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

/// Lists timed and not yet read back, at most: two timestamps each.
const SLOTS: u32 = 1024;

/// The timestamps' heap and read-back buffer (mapped for the run).
struct Stamps {
    heap: ID3D12QueryHeap,
    back: ID3D12Resource,
    at: *const u64,
}

/// A list timed and not yet read back.
struct Pending {
    slot: u32,
    /// The copy queue's fence value signalled behind it.
    value: u64,
    copies: u64,
    bytes: u64,
    /// When it was sent: the PC's performance counter.
    sent: i64,
}

/// What was read back since the last line.
#[derive(Default)]
struct Sums {
    lists: u64,
    /// Each list's time, in the copy queue's ticks.
    each: Vec<u64>,
    /// From each list's send to its start, in milliseconds (with a clock
    /// calibration).
    stood: Vec<f64>,
    /// A least-squares fit of a list's time (µs) to a constant, its copies
    /// and its megabytes: sums of 1, c, m, t, cc, cm, mm, ct, mt.
    fit: [f64; 9],
}

struct State {
    stamps: Stamps,
    next: u32,
    pending: VecDeque<Pending>,
    sums: Sums,
    /// Lists not timed (every slot waiting to be read back).
    untimed: u64,
    /// The copy queue's ticks a second, and a reading of its clock against
    /// the PC's performance counter ([`calibrate`]).
    hz: u64,
    clock: Option<(u64, u64)>,
}

// SAFETY: `at` points into the mapped read-back buffer, which the state
// owns and which is read only under the state's lock.
unsafe impl Send for State {}

/// Made at the first list timed; None where it cannot be.
static STATE: OnceLock<Option<Mutex<State>>> = OnceLock::new();

/// Since the last line: the times the copy queue was told to wait for the
/// graphics queue's tile mappings (`Host::copies_behind_tiles`).
static TILE_WAITS: AtomicU64 = AtomicU64::new(0);

fn state() -> Option<&'static Mutex<State>> {
    STATE.get_or_init(|| make().map(Mutex::new)).as_ref()
}

fn make() -> Option<State> {
    let host = crate::host::host()?;
    let device = &host.device;
    let mut options = D3D12_FEATURE_DATA_D3D12_OPTIONS3::default();
    // SAFETY: a plain query into a struct of its size.
    let asked = unsafe {
        device.CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS3, (&raw mut options).cast(), size_of_val(&options) as u32)
    };
    if asked.is_err() || !options.CopyQueueTimestampQueriesSupported.as_bool() {
        tracing::info!("the copy queue's own time (WOOL_CARD_TIMES): the device takes no timestamps on a copy queue");
        return None;
    }
    let mut heap: Option<ID3D12QueryHeap> = None;
    let mut back: Option<ID3D12Resource> = None;
    let readback = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: u64::from(SLOTS) * 2 * 8,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let mut at = std::ptr::null_mut();
    // SAFETY: plain object creation; a read-back buffer may stay mapped.
    unsafe {
        device
            .CreateQueryHeap(
                &D3D12_QUERY_HEAP_DESC { Type: D3D12_QUERY_HEAP_TYPE_COPY_QUEUE_TIMESTAMP, Count: SLOTS * 2, NodeMask: 0 },
                &mut heap,
            )
            .ok()?;
        device
            .CreateCommittedResource(&readback, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_COPY_DEST, None, &mut back)
            .ok()?;
        back.as_ref()?.Map(0, None, Some(&mut at)).ok()?;
    }
    crate::hostmem::committed(crate::hostmem::Pool::Diagnostics, &readback, back.as_ref()?);
    Some(State {
        stamps: Stamps { heap: heap?, back: back?, at: at.cast() },
        next: 0,
        pending: VecDeque::new(),
        sums: Sums::default(),
        untimed: 0,
        hz: 0,
        clock: None,
    })
}

fn performance_counter() -> i64 {
    let mut count = 0;
    // SAFETY: a valid out pointer.
    unsafe { windows_sys::Win32::System::Performance::QueryPerformanceCounter(&mut count) };
    count
}

fn performance_hz() -> i64 {
    static HZ: OnceLock<i64> = OnceLock::new();
    *HZ.get_or_init(|| {
        let mut hz = 0;
        // SAFETY: a valid out pointer.
        unsafe { windows_sys::Win32::System::Performance::QueryPerformanceFrequency(&mut hz) };
        hz.max(1)
    })
}

/// At the start of a copy list (open, nothing recorded yet), with the
/// switch: its first timestamp. The slot its [`end`] takes.
pub(crate) fn begin(list: &ID3D12GraphicsCommandList) -> Option<u32> {
    if !crate::cardzones::times() {
        return None;
    }
    let mut s = state()?.lock().unwrap_or_else(|e| e.into_inner());
    if s.pending.len() >= SLOTS as usize {
        s.untimed += 1;
        return None;
    }
    let slot = s.next;
    s.next = (slot + 1) % SLOTS;
    // SAFETY: an open copy list; a slot of the heap no list in the air uses.
    unsafe { list.EndQuery(&s.stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, slot * 2) };
    Some(slot)
}

/// At the end of a copy list [`begin`] gave `slot`, before its close: its
/// second timestamp, both resolved into the read-back buffer; `copies` of
/// `bytes` in it, `value` the copy queue's fence value signalled behind it.
pub(crate) fn end(list: &ID3D12GraphicsCommandList, slot: Option<u32>, copies: u64, bytes: u64, value: u64) {
    let Some(slot) = slot else { return };
    let Some(state) = state() else { return };
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: an open copy list; the slot's two timestamps and their place
    // in the read-back buffer, which lives for the run.
    unsafe {
        list.EndQuery(&s.stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, slot * 2 + 1);
        list.ResolveQueryData(&s.stamps.heap, D3D12_QUERY_TYPE_TIMESTAMP, slot * 2, 2, &s.stamps.back, u64::from(slot) * 16);
    }
    s.pending.push_back(Pending { slot, value, copies, bytes, sent: performance_counter() });
}

/// The copy queue's fence has reached `completed`: the lists signalled
/// behind it are read back.
pub(crate) fn landed(completed: u64) {
    if !crate::cardzones::times() {
        return;
    }
    let Some(state) = STATE.get().and_then(Option::as_ref) else { return };
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    let State { stamps, pending, sums, hz, clock, .. } = &mut *s;
    while let Some(p) = pending.front() {
        if p.value > completed {
            break;
        }
        // SAFETY: the slot's two timestamps in the mapped read-back buffer,
        // resolved by a list the fence has passed.
        let (start, stop) =
            unsafe { (stamps.at.add(p.slot as usize * 2).read_volatile(), stamps.at.add(p.slot as usize * 2 + 1).read_volatile()) };
        let ticks = stop.saturating_sub(start);
        sums.lists += 1;
        sums.each.push(ticks);
        if *hz != 0 {
            let us = ticks as f64 * 1e6 / *hz as f64;
            let (c, m) = (p.copies as f64, p.bytes as f64 / 1e6);
            for (sum, v) in sums.fit.iter_mut().zip([1.0, c, m, us, c * c, c * m, m * m, c * us, m * us]) {
                *sum += v;
            }
            if let Some((card, ours)) = *clock {
                // Where the copy queue's clock stood at the send.
                let at_send = card as f64 + (p.sent - ours as i64) as f64 * *hz as f64 / performance_hz() as f64;
                sums.stood.push((start as f64 - at_send) * 1e3 / *hz as f64);
            }
        }
        pending.pop_front();
    }
}

/// At the frame line: the copy queue's clock read against the PC's, for
/// the lists read back until the next.
pub(crate) fn calibrate(queue: &ID3D12CommandQueue) {
    if !crate::cardzones::times() {
        return;
    }
    let Some(state) = STATE.get().and_then(Option::as_ref) else { return };
    let (mut card, mut ours) = (0, 0);
    // SAFETY: plain queries of our queue.
    let (clock, hz) = unsafe { (queue.GetClockCalibration(&mut card, &mut ours).ok(), queue.GetTimestampFrequency().ok()) };
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    if let (Some(()), Some(hz)) = (clock, hz) {
        s.clock = Some((card, ours));
        s.hz = hz;
    }
}

/// The copy queue was told to wait for the graphics queue's tile mappings.
pub(crate) fn tile_wait() {
    TILE_WAITS.fetch_add(1, Ordering::Relaxed);
}

/// With the switch, behind the copy queue's line: what was read back since
/// the last, per frame.
pub(crate) fn line(frames: f64) {
    let waits = TILE_WAITS.swap(0, Ordering::Relaxed);
    if !crate::cardzones::times() {
        return;
    }
    let Some(state) = STATE.get().and_then(Option::as_ref) else { return };
    let mut s = state.lock().unwrap_or_else(|e| e.into_inner());
    let sums = std::mem::take(&mut s.sums);
    let untimed = std::mem::take(&mut s.untimed);
    let hz = s.hz;
    drop(s);
    if sums.lists == 0 || hz == 0 {
        return;
    }
    tracing::info!("{}", words(&sums, untimed, waits, hz, frames));
}

fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// A list's time (µs) as `a + b * copies + c * megabytes` from [`Sums::fit`],
/// least squares; None where the lists do not tell the three apart.
fn fit(f: &[f64; 9]) -> Option<(f64, f64, f64)> {
    let [n, c, m, t, cc, cm, mm, ct, mt] = *f;
    // The normal equations, [n c m; c cc cm; m cm mm] x = [t; ct; mt].
    let det = |a: [[f64; 3]; 3]| {
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    };
    let a = [[n, c, m], [c, cc, cm], [m, cm, mm]];
    let d = det(a);
    if n < 8.0 || d.abs() < 1e-9 * (n * cc * mm).abs().max(1.0) {
        return None;
    }
    let with = |k: usize| {
        let mut b = a;
        for (row, v) in b.iter_mut().zip([t, ct, mt]) {
            row[k] = v;
        }
        det(b) / d
    };
    Some((with(0), with(1), with(2)))
}

fn words(sums: &Sums, untimed: u64, waits: u64, hz: u64, frames: f64) -> String {
    let ms = |ticks: u64| ticks as f64 * 1e3 / hz as f64;
    let busy: u64 = sums.each.iter().sum();
    let mut each: Vec<f64> = sums.each.iter().map(|&t| ms(t)).collect();
    let longest = each.iter().copied().fold(0.0, f64::max);
    let mut stood = sums.stood.clone();
    let stood_longest = stood.iter().copied().fold(f64::NAN, f64::max);
    let fitted = match fit(&sums.fit) {
        Some((a, b, c)) => format!("{a:.1} µs a list, {b:.2} µs a copy and {c:.0} µs a MB"),
        None => "not told apart".to_owned(),
    };
    format!(
        "the copy queue's own time (WOOL_CARD_TIMES), per frame: busy {:.2} ms in {:.1} lists (each: median {:.3} \
         ms, the longest {:.3}); from a list's send to its start: median {:.3} ms, the longest {:.3}; a list's \
         time fitted: {fitted}; lists not timed {:.1}; the copy queue told to wait for tile mappings {:.2}",
        ms(busy) / frames,
        sums.lists as f64 / frames,
        median(&mut each),
        longest,
        median(&mut stood),
        stood_longest,
        untimed as f64 / frames,
        waits as f64 / frames,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_finds_a_known_line() {
        // t = 5 + 1.5 c + 40 m, over lists that vary both.
        let mut f = [0.0; 9];
        for (c, m) in [(10.0, 0.1), (200.0, 0.5), (1000.0, 3.0), (50.0, 8.0), (700.0, 0.2), (5.0, 1.0), (300.0, 6.0), (90.0, 2.5)]
        {
            let t: f64 = 5.0 + 1.5 * c + 40.0 * m;
            for (sum, v) in f.iter_mut().zip([1.0, c, m, t, c * c, c * m, m * m, c * t, m * t]) {
                *sum += v;
            }
        }
        let (a, b, c) = fit(&f).unwrap();
        assert!((a - 5.0).abs() < 1e-6 && (b - 1.5).abs() < 1e-9 && (c - 40.0).abs() < 1e-6, "{a} {b} {c}");
        // Too few lists, or lists that do not vary: not told apart.
        assert!(fit(&[0.0; 9]).is_none());
    }

    #[test]
    fn line_says_every_count() {
        let sums = Sums {
            lists: 20,
            each: vec![1_000_000, 3_000_000],
            stood: vec![0.5, 2.0, 0.1],
            fit: [0.0; 9],
        };
        assert_eq!(
            words(&sums, 2, 4, 1_000_000_000, 2.0),
            "the copy queue's own time (WOOL_CARD_TIMES), per frame: busy 2.00 ms in 10.0 lists (each: median 3.000 \
             ms, the longest 3.000); from a list's send to its start: median 0.500 ms, the longest 2.000; a list's \
             time fitted: not told apart; lists not timed 1.0; the copy queue told to wait for tile mappings 2.00"
        );
    }
}
