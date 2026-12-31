//! The pipelines of the title's list made ahead of a run (`wool prepare`), so
//! that the run that follows finds each one's blob on disk and its name in
//! the warm manifest.
//!
//! What a start queues ([`super::listed`]) is what is made here: every listed
//! creation, and the quad mask variant of each that draws to a target set a
//! variant was drawn with, or that was itself drawn. The name of a blob follows from the host
//! description, so it is the same one here and there as long as the switches,
//! the settings file and the replacement shaders are: the caller sets those as
//! a run does before the host device is made.
//!
//! A blob on disk is not enough with NVIDIA's driver: it can refer to the
//! driver's own cache, which the driver keeps by the program's name and
//! empties as it likes. A blob whose code is not there still loads, and the
//! driver compiles it again meanwhile: 40 to 300 ms against 1 to 9 (400
//! pipelines, one thread, the same blobs, one run after the other). So after
//! a change of the program's place, of the driver or of the card every blob is
//! loaded once ([`DriverHas`]), and later a few now and then.
//!
//! Stopping it loses nothing that was made: a blob is written whole under its
//! name, and the manifest every [`SAVE_EVERY`].

use super::super::{blobs, manifest};
use super::*;

/// What [`prepare`] has done so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prepared {
    /// Pipelines gone through, of [`Prepared::of`].
    pub done: u64,
    /// Every pipeline a start would queue, quad mask variants included, and
    /// the shaders translated alone.
    pub of: u64,
    /// Compiled now, with no blob on disk before.
    pub compiled: u64,
    /// Their blob on disk already.
    pub ready: u64,
    /// Left out by a switch, or with no shader stored for them.
    pub skipped: u64,
    /// Refused by the host or not translated.
    pub failed: u64,
    /// Shaders translated alone (`also` of [`prepare`]).
    pub translated: u64,
}

const SAY_EVERY: Duration = Duration::from_millis(250);
const SAVE_EVERY: Duration = Duration::from_secs(20);
/// How long the end waits for the last blobs to be written.
const WRITE_PATIENCE: Duration = Duration::from_secs(120);

#[derive(Default)]
struct Counts {
    compiled: AtomicU64,
    ready: AtomicU64,
    skipped: AtomicU64,
    failed: AtomicU64,
    translated: AtomicU64,
}

impl Counts {
    fn now(&self, of: u64) -> Prepared {
        let n = |count: &AtomicU64| count.load(Ordering::Relaxed);
        let mut p = Prepared {
            of,
            compiled: n(&self.compiled),
            ready: n(&self.ready),
            skipped: n(&self.skipped),
            failed: n(&self.failed),
            translated: n(&self.translated),
            done: 0,
        };
        p.done = p.compiled + p.ready + p.skipped + p.failed + p.translated;
        p
    }

    fn of(&self, outcome: Outcome) -> &AtomicU64 {
        match outcome {
            Outcome::Compiled => &self.compiled,
            Outcome::Ready => &self.ready,
            Outcome::Skipped => &self.skipped,
            Outcome::Failed => &self.failed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Compiled,
    Ready,
    Skipped,
    Failed,
}

/// The file in the pipelines' folder that says for which program, card and
/// driver every blob was loaded or made, and how many ([`DriverHas`]).
const LOADED_FILE: &str = "driver-loaded.txt";
/// A few blobs are loaded to see that the driver still has their code, once
/// the file above is this old.
const LOOK_AGAIN: Duration = Duration::from_secs(24 * 60 * 60);
const LOOKED_AT: usize = 64;
/// A load over this was a compile, or near to it.
const SLOW_LOAD: Duration = Duration::from_millis(30);

/// Whether the driver's own cache has what the blobs refer to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DriverHas {
    /// Not a driver that needs it, or loaded lately.
    All,
    /// Loaded once: to be looked at with a few.
    Maybe,
    /// Never loaded by this program with this driver.
    Unknown,
}

/// What the file has to say for the blobs to be known to the driver.
fn loaded_words() -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    let folder = blobs::entries_dir().and_then(|dir| dir.file_name()).unwrap_or_default().to_string_lossy().into_owned();
    format!("{exe}\n{folder}\n")
}

fn driver_has(needed: bool, written: Option<(&str, Duration)>, words: &str) -> DriverHas {
    match written {
        _ if !needed => DriverHas::All,
        Some((text, age)) if text == words => {
            if age < LOOK_AGAIN { DriverHas::All } else { DriverHas::Maybe }
        }
        _ => DriverHas::Unknown,
    }
}

fn driver_has_now() -> DriverHas {
    let path = blobs::dir().map(|dir| dir.join(LOADED_FILE));
    let written = path.as_ref().and_then(|path| {
        let age = std::fs::metadata(path).ok()?.modified().ok()?.elapsed().unwrap_or_default();
        Some((std::fs::read_to_string(path).ok()?, age))
    });
    driver_has(
        wool_shader::emit::host_nvidia() && !crate::host::on_wine(),
        written.as_ref().map(|(text, age)| (text.as_str(), *age)),
        &loaded_words(),
    )
}

/// `n` places spread over `0..len`.
fn spread(len: usize, n: usize) -> impl Iterator<Item = usize> {
    let n = n.min(len);
    (0..n).map(move |i| i * len / n.max(1))
}

/// Whether so many of the loads were slow that the driver has let go of its
/// cache. The first load of a process opens the cache and is always slow.
fn let_go(took: &[Duration]) -> bool {
    let rest = took.get(1..).unwrap_or_default();
    rest.iter().filter(|&&t| t > SLOW_LOAD).count() * 4 > rest.len()
}

/// Loads a few blobs one after the other ([`let_go`]).
fn still_there(list: &[Arc<Pending>]) -> bool {
    let took: Vec<Duration> = spread(list.len(), LOOKED_AT)
        .map(|at| {
            let started = Instant::now();
            let _ = make_one(&list[at], true);
            started.elapsed()
        })
        .collect();
    let there = !let_go(&took);
    tracing::info!(
        there,
        looked_at = took.len(),
        slow = took.iter().filter(|&&t| t > SLOW_LOAD).count(),
        "pipelines: whether the driver still has the code of the blobs"
    );
    there
}

/// The listed creations as a start queues them, those drawn in earlier runs
/// first ([`spread_among`] for compute), and how many name a shader that is not stored.
fn to_make() -> (Vec<Arc<Pending>>, u64) {
    let mut containers = super::super::created::containers();
    queue(super::super::created::list(), &prior_quads(), &prior_draws(), |stage, hash| {
        containers.get_mut(hash).map(|stored| stored.resolve(stage))
    })
}

/// [`to_make`] of `list`, by the keys drawn `with_variant` and `drawn`, with
/// the shaders `shader` gives. What a longer list or more keys add to it is all
/// that changes: no pipeline goes, and none gets another key.
fn queue(
    list: Vec<super::super::created::Listed>,
    with_variant: &HashSet<String>,
    drawn: &HashSet<String>,
    mut shader: impl FnMut(&'static str, &str) -> Option<Arc<Shader>>,
) -> (Vec<Arc<Pending>>, u64) {
    let mut without_shader = 0;
    let mut bases = Vec::with_capacity(list.len());
    let mut target_sets = HashSet::new();
    for listed in list {
        let shaders: Option<Vec<Arc<Shader>>> =
            listed.shaders.iter().map(|(stage, hash)| shader(*stage, hash)).collect();
        let Some(shaders) = shaders else {
            without_shader += 1;
            continue;
        };
        let p = Arc::new(Pending::of_stream(shaders, listed.graphics(), listed.stream()));
        if let Some(g) = &p.graphics
            && !with_variant.is_empty()
            && with_variant.contains(listed_quad_key(&listed.shaders, &p).as_ref())
        {
            target_sets.insert(g.target_set());
        }
        bases.push(p);
    }
    let mut all = Vec::with_capacity(bases.len());
    for p in bases {
        // A drawn one's is made in the background of its first draw, whatever
        // it draws to ([`prewarm`]).
        let variant = p.graphics.as_ref().is_some_and(|g| target_sets.contains(&g.target_set()) || drawn.contains(p.key()));
        if variant {
            all.push(Arc::new(Pending::quad_of(&p)));
        }
        all.push(p);
    }
    // The order is kept within each part.
    all.sort_by_key(|p| !drawn.contains(p.key()));
    let (compute, graphics) = all.into_iter().partition(|p| p.computes());
    (spread_among(compute, graphics), without_shader)
}

/// `few` spread evenly among `many`, each in its own order. A compute
/// pipeline takes some thirty times as long as a graphics one on a first
/// start (2,682 of them 220 s of 440, all at the front): done together the
/// progress stood at 2 % for half of the time, and the time left said hours.
fn spread_among<T>(few: Vec<T>, many: Vec<T>) -> Vec<T> {
    let (n, m) = (few.len(), many.len());
    let mut out = Vec::with_capacity(n + m);
    let mut many = many.into_iter();
    for (i, one) in few.into_iter().enumerate() {
        out.extend(many.by_ref().take((i + 1) * m / (n + 1) - i * m / (n + 1)));
        out.push(one);
    }
    out.extend(many);
    out
}

/// Makes `p`'s blob unless it is on disk, and notes its name in the manifest
/// as a start would ([`Pending::make`]). With `load` a blob on disk is loaded
/// too, to prove it and to time it.
fn make_one(p: &Pending, load: bool) -> Outcome {
    if p.shaders.is_empty()
        || super::super::skipped_shader(&p.shaders).is_some()
        || p.shaders.iter().any(|s| left_out_on_amd(&s.hash))
    {
        return Outcome::Skipped;
    }
    let compute = p.computes();
    if !load
        && !compute
        && manifest::mode() == manifest::Mode::On
        && manifest::expected(p.key()).is_some_and(|name| blobs::on_disk(&name))
    {
        return Outcome::Ready;
    }
    let graphics = p.base.as_deref().map_or(p.graphics.as_deref(), |base| base.graphics.as_deref());
    forget_described();
    let compiled = blobs::made_here();
    let (made, passed) =
        blobs::unless_on_disk(!load, || HostPipeline::new(&p.shaders, graphics, p.base.is_some()));
    let name = blobs::take_last_name();
    let run_own = super::super::samplers::take_run_own();
    if made.is_none() && !passed {
        // A program that does not translate has no quad mask variant, nor has one of ours in place
        // of the title's with `WOOL_FADE_REPLACED=0`: those draws go with the pipeline without one.
        return if p.base.is_some() { Outcome::Skipped } else { Outcome::Failed };
    }
    if !compute {
        manifest::note(p.key(), name, run_own);
    }
    if passed || blobs::made_here() == compiled { Outcome::Ready } else { Outcome::Compiled }
}

/// Runs `work` over `0..count` on `threads` threads, as many at a time as the
/// PC's memory allows; `tick` is called about four times a second meanwhile.
fn on_threads(name: &str, threads: usize, count: usize, work: impl Fn(usize) + Sync, mut tick: impl FnMut()) {
    let next = AtomicUsize::new(0);
    let threads = threads.max(1);
    std::thread::scope(|scope| {
        let mut started = Vec::with_capacity(threads);
        for i in 0..threads {
            let (next, work) = (&next, &work);
            let spawned = super::super::worker_builder().name(format!("{name}-{i}")).spawn_scoped(scope, move || {
                blobs::waits_for_room();
                while next.load(Ordering::Relaxed) < count {
                    // The first is never held, so it always goes on.
                    if i != 0 && i >= super::super::compile_slots(threads) {
                        std::thread::sleep(SAY_EVERY);
                        continue;
                    }
                    let at = next.fetch_add(1, Ordering::Relaxed);
                    if at < count {
                        work(at);
                    }
                }
            });
            match spawned {
                Ok(thread) => started.push(thread),
                Err(e) => tracing::warn!(error = %e, "pipelines: a thread to prepare them is not started"),
            }
        }
        while !started.iter().all(|t| t.is_finished()) {
            std::thread::sleep(SAY_EVERY);
            tick();
        }
    });
}

/// Makes the blob of every pipeline a start would queue for the title's list
/// (`super::created`), before the title runs, on `threads` threads, each
/// pipeline released once made. Then each of `also` (containers no listed
/// pipeline names: on a first start with no list, those read from the title's
/// files) is translated into the shader cache, counted in the same progress.
/// `say` is called about four times a second, and once at the end, when all
/// is on disk. `None` when there is no host device.
///
/// To look at single pipelines, `only` names the keys of those to go through
/// (all with none), and `load` loads the ones that are ready as well.
pub fn prepare(
    threads: usize,
    also: &[Vec<u8>],
    load: bool,
    only: &[String],
    mut say: impl FnMut(&Prepared),
) -> Option<Prepared> {
    crate::host::host()?;
    let began = Instant::now();
    manifest::load();
    let (mut list, without_shader) = to_make();
    if !only.is_empty() {
        list.retain(|p| only.iter().any(|key| key == p.key()));
    }
    let of = list.len() as u64 + without_shader + also.len() as u64;
    let has = if only.is_empty() { driver_has_now() } else { DriverHas::All };
    let load = load
        || match has {
            DriverHas::All => false,
            DriverHas::Maybe => !still_there(&list),
            DriverHas::Unknown => true,
        };
    let counts = Counts::default();
    counts.skipped.store(without_shader, Ordering::Relaxed);
    tracing::info!(
        of,
        variants = list.iter().filter(|p| p.base.is_some()).count(),
        without_a_stored_shader = without_shader,
        also = also.len(),
        threads,
        driver_has = ?has,
        load,
        "pipelines: to prepare ahead of the run"
    );
    let mut saved = Instant::now();
    let mut tick = || {
        if saved.elapsed() >= SAVE_EVERY {
            blobs::save_created();
            saved = Instant::now();
        }
        say(&counts.now(of));
    };
    let refused = Mutex::new(0u32);
    let slowest = Mutex::new((Duration::ZERO, String::new()));
    on_threads(
        "wool-prepare",
        threads,
        list.len(),
        |at| {
            let p = &list[at];
            let started = Instant::now();
            // A panic in the translator is this pipeline's failure alone.
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| make_one(p, load)))
                .unwrap_or(Outcome::Failed);
            counts.of(outcome).fetch_add(1, Ordering::Relaxed);
            if load {
                let mut slowest = slowest.lock().unwrap_or_else(|e| e.into_inner());
                if started.elapsed() > slowest.0 {
                    *slowest = (started.elapsed(), p.key().to_owned());
                }
                drop(slowest);
            }
            if !only.is_empty() {
                tracing::info!(
                    key = %p.key(), shaders = ?p.shaders, us = started.elapsed().as_micros() as u64, ?outcome,
                    blocks = p.blocks_draw(),
                    "pipelines: one looked at"
                );
            }
            if outcome == Outcome::Failed {
                let mut refused = refused.lock().unwrap_or_else(|e| e.into_inner());
                *refused += 1;
                if *refused <= 8 {
                    tracing::warn!(key = %p.key(), shaders = ?p.shaders, "pipelines: one could not be prepared");
                }
            }
        },
        &mut tick,
    );
    on_threads(
        "wool-prepare-shaders",
        threads,
        also.len(),
        |at| {
            let translated = crate::pipeline::warm_container(&also[at]).is_ok();
            let count = if translated { &counts.translated } else { &counts.failed };
            count.fetch_add(1, Ordering::Relaxed);
        },
        &mut tick,
    );
    // Every blob on disk, and its name, before the end is said.
    let waiting = Instant::now();
    while blobs::queued_writes() > 0 && waiting.elapsed() < WRITE_PATIENCE {
        std::thread::sleep(Duration::from_millis(50));
    }
    super::super::save_pipeline_cache();
    if (load || has != DriverHas::All)
        && only.is_empty()
        && let Some(dir) = blobs::dir()
        && let Err(e) = std::fs::write(dir.join(LOADED_FILE), loaded_words())
    {
        tracing::warn!(error = %e, "pipelines: what the driver has could not be noted, the next time loads all again");
    }
    let done = counts.now(of);
    tracing::info!(
        done = done.done,
        of,
        compiled = done.compiled,
        ready = done.ready,
        skipped = done.skipped,
        failed = done.failed,
        translated_alone = done.translated,
        slowest = ?*slowest.lock().unwrap_or_else(|e| e.into_inner()),
        ms = began.elapsed().as_millis() as u64,
        "pipelines: prepared"
    );
    say(&done);
    Some(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The shipped list of an update joined into the player's: what was
    /// prepared is asked for under the same keys, so its blobs stand.
    #[test]
    fn a_longer_list_only_adds_to_what_is_made() {
        use super::super::super::created::{Record, replay_record};
        use super::super::tests::test_shader;
        let hashes = ["308fb94acd6bff45", "84115dd138edbac6", "cf9264a021fd83a4", "0260409b066ffdbe"];
        let record = |hash: &str, mask: u32| {
            let mut record = Record::new(true);
            record.shader(&test_shader("mesh", hash));
            // SAFETY: a sample mask's subobject: its type, then its value.
            unsafe { record.subobject(9, [9, mask].as_ptr().cast(), 8) };
            replay_record(&record)
        };
        let own = || vec![record(hashes[0], 1), record(hashes[1], 1), record(hashes[3], 1)];
        let stored = |stage, hash: &str| (hash != hashes[3]).then(|| test_shader(stage, hash));
        let keys = |list: Vec<Arc<Pending>>| list.iter().map(|p| p.key().to_owned()).collect::<Vec<_>>();
        let none = HashSet::new();
        let before = own().iter().map(|l| l.key()).collect::<Vec<_>>();
        let (first, lacking) = queue(own(), &none, &HashSet::from([before[1].clone()]), stored);
        let first = keys(first);
        // Two of three have their shaders; the drawn one has a variant.
        assert_eq!((first.len(), lacking), (3, 1));
        let mut longer = own();
        longer.push(record(hashes[2], 1));
        longer.push(record(hashes[0], 3));
        let new = longer[3].key();
        let drawn = HashSet::from([before[1].clone(), new.clone()]);
        let (second, lacking) = queue(longer, &none, &drawn, stored);
        let second = keys(second);
        assert_eq!((second.len(), lacking), (6, 1));
        assert!(first.iter().all(|key| second.contains(key)), "{first:?} {second:?}");
        assert!(second.contains(&new) && second.contains(&quad_key(&new)));
        assert_eq!(second.iter().collect::<HashSet<_>>().len(), second.len(), "each once");
    }

    #[test]
    fn progress_adds_up() {
        let counts = Counts::default();
        for (outcome, n) in
            [(Outcome::Compiled, 5), (Outcome::Ready, 4), (Outcome::Skipped, 3), (Outcome::Failed, 2)]
        {
            counts.of(outcome).fetch_add(n, Ordering::Relaxed);
        }
        counts.translated.fetch_add(1, Ordering::Relaxed);
        let now = counts.now(20);
        assert_eq!((now.done, now.of), (15, 20));
        assert_eq!((now.compiled, now.ready, now.skipped, now.failed, now.translated), (5, 4, 3, 2, 1));
    }

    #[test]
    fn each_is_done_once_and_the_ticks_end_with_the_work() {
        let done: Vec<AtomicU64> = (0..200).map(|_| AtomicU64::new(0)).collect();
        let mut ticks = 0;
        on_threads("wool-prepare-test", 4, done.len(), |at| { done[at].fetch_add(1, Ordering::Relaxed); }, || ticks += 1);
        assert!(done.iter().all(|n| n.load(Ordering::Relaxed) == 1));
        assert!(ticks < 100);
        on_threads("wool-prepare-test", 0, 0, |_| panic!("nothing to do"), || ());
    }

    #[test]
    fn blobs_are_loaded_again_for_another_program_or_driver() {
        let day = Duration::from_secs(90_000);
        assert_eq!(driver_has(false, None, "a"), DriverHas::All, "a driver whose blobs hold the code");
        assert_eq!(driver_has(true, None, "a"), DriverHas::Unknown);
        assert_eq!(driver_has(true, Some(("b", Duration::ZERO)), "a"), DriverHas::Unknown);
        assert_eq!(driver_has(true, Some(("a", Duration::ZERO)), "a"), DriverHas::All);
        assert_eq!(driver_has(true, Some(("a", day)), "a"), DriverHas::Maybe);
    }

    #[test]
    fn slow_loads_mean_the_driver_let_go() {
        let ms = Duration::from_millis;
        assert!(!let_go(&[]));
        assert!(!let_go(&[ms(85), ms(2), ms(9), ms(1), ms(3)]), "only the first is slow");
        assert!(let_go(&[ms(85), ms(2), ms(90), ms(120), ms(3)]));
        assert_eq!(spread(10, 4).collect::<Vec<_>>(), [0, 2, 5, 7]);
        assert_eq!(spread(2, 64).collect::<Vec<_>>(), [0, 1]);
        assert_eq!(spread(0, 64).count(), 0);
    }

    #[test]
    fn the_slow_ones_are_spread_evenly() {
        assert_eq!(spread_among(vec![-1, -2], vec![1, 2, 3, 4, 5, 6]), [1, 2, -1, 3, 4, -2, 5, 6]);
        assert_eq!(spread_among(vec![-1, -2, -3], vec![1]), [-1, -2, -3, 1]);
        assert_eq!(spread_among(Vec::new(), vec![1, 2]), [1, 2]);
        assert_eq!(spread_among(vec![-1], Vec::new()), [-1]);
    }

    #[test]
    fn a_pipeline_with_no_shader_is_passed_over() {
        assert_eq!(make_one(&Pending::new(Vec::new(), None), false), Outcome::Skipped);
    }
}
