//! Host pipelines are made by workers, not by the title thread that first
//! records a draw with them. Translating a shader and the host driver's
//! compile take from milliseconds to seconds each (structurisation of the
//! biggest compute programs ~0.4 s, some driver compiles 3.4 s), and
//! the title's first world frame wants over 1,200 new pipelines: made
//! on its recording threads, that frame took more than 30 s and the
//! title's GPU watchdog ended the run (decision 0007, "Pipelines made off
//! the title's threads").
//!
//! A first use queues the pipeline and waits for it within a budget per
//! frame, so the cheap ones (menus, one-off passes such as a colour-grading
//! bake) are there at once as before; past the budget a draw or dispatch
//! whose pipeline is not ready is dropped, as an untranslated one is.
//!
//! The default budget is half a second per title frame. A pass the title
//! runs only once and whose pipeline takes longer is lost. Passes over the
//! screen (no vertex input, no depth) have workers and a longer budget of
//! their own ([`screen_budget`]): the title fills its lighting tables with
//! such draws once, at the world's first frame, and behind a world's worth of
//! pipelines they were dropped; that run had no lamps and no diffuse light to
//! its end (run textures-d2, the first after a new translation; Belobug
//! 18e57db8 found the same).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::Shader;
use super::host::{GraphicsState, HostPipeline, TargetFormats};

/// What a host pipeline is made from, and the host pipeline once made.
pub(crate) struct Pending {
    shaders: Vec<Arc<Shader>>,
    pub(crate) graphics: Option<Box<GraphicsState>>,
    queue_state: AtomicU8,
    /// Taken by a worker from [`Queue::slow`].
    was_slow: AtomicBool,
    made: OnceLock<Option<HostPipeline>>,
    /// Per-pipeline completion signal so unrelated pipelines never contend on a
    /// global wait lock (`avatarmanz#448`).
    done: (Mutex<()>, Condvar),
    /// What identifies it across runs (shader containers and state), and
    /// whether a draw or dispatch has requested it yet.
    key: String,
    used: AtomicBool,
    /// A pass over the screen ([`GraphicsState::screen_pass`]).
    screen: bool,
    /// Total microseconds draws have waited for this pipeline so far
    /// ([`wait_once`]).
    waited_us: AtomicU64,
    /// The frame a draw first waited for it, plus one; 0: never waited
    /// ([`wait_again_budget`], Belobug#410).
    first_wait: AtomicU64,
    /// Declared render-target/depth formats, plus chain of format variants
    /// created on demand when the title draws into different formats (`fxceless a35c5573`).
    pub(crate) formats: TargetFormats,
    variant: OnceLock<Arc<Pending>>,
}

// SAFETY: D3D12 objects are free-threaded; the graphics state (whose input
// elements point into its own names) is only read after creation.
unsafe impl Send for Pending {}
// SAFETY: as above.
unsafe impl Sync for Pending {}

/// Confirmed first-scene and skin-bake producers prioritized ahead of cold
/// shaders on startup or after a driver/cache rebuild.
fn scene_input(shaders: &[Arc<Shader>]) -> bool {
    shaders.iter().any(|s| {
        matches!(
            s.hash.as_str(),
            "970c4fbb3b017c0e"
                | "068c90badc86f1fd"
                | "e4a7e088c7780ce8"
                | FIRST_FRAME_IMAGE
                | "2cc4c197ee29e291"
                | "369cbe906ea72764"
        ) || crate::draw::BAKE_PIXEL_SHADERS.contains(&s.hash.as_str())
    })
}

impl Pending {
    pub(crate) fn new(shaders: Vec<Arc<Shader>>, graphics: Option<Box<GraphicsState>>) -> Pending {
        let mut key = blake3::Hasher::new();
        for s in &shaders {
            key.update(s.stage.as_bytes());
            key.update(s.hash.as_bytes());
        }
        key.update(graphics.as_ref().map(|g| g.describe()).unwrap_or_default().as_bytes());
        let screen = (graphics.as_ref().is_some_and(|g| g.screen_pass())
            && shaders.iter().all(|s| s.stage != "mesh"))
            || scene_input(&shaders);
        let key = key.finalize().to_hex()[..32].to_owned();
        if super::known::recording() == super::known::Recording::All {
            super::known::note(&key, &shaders, graphics.as_deref());
        }
        Pending {
            formats: graphics.as_ref().map_or([0; 9], |g| g.formats()),
            variant: OnceLock::new(),
            screen,
            shaders,
            graphics,
            queue_state: AtomicU8::new(NOT_QUEUED),
            was_slow: AtomicBool::new(false),
            made: OnceLock::new(),
            done: (Mutex::new(()), Condvar::new()),
            key,
            used: AtomicBool::new(false),
            waited_us: AtomicU64::new(0),
            first_wait: AtomicU64::new(0),
        }
    }

    fn startup_producer_hash(&self) -> Option<&str> {
        let [shader] = self.shaders.as_slice() else { return None };
        (self.graphics.is_none() && is_startup_producer(shader.stage, &shader.hash))
            .then_some(shader.hash.as_str())
    }

    fn make(&self) {
        self.make_with(|| {
            let _building = crate::timeline::span("pipeline: build a host pipeline");
            let producer = self.startup_producer_hash();
            let lighting = scene_lighting(&self.key);
            if let Some(shader) = producer {
                tracing::info!(shader, key = %self.key, "startup producer build started");
            }
            if let Some((group, pass)) = lighting {
                tracing::info!(group = group.label(), pass, key = %self.key, "scene lighting pipeline build started");
            }
            let began = Instant::now();
            let made = HostPipeline::new(&self.shaders, self.graphics.as_deref());
            let build_ms = began.elapsed().as_millis() as u64;
            if let Some(shader) = producer {
                tracing::info!(
                    shader,
                    key = %self.key,
                    build_ms,
                    ready = made.is_some(),
                    "startup producer build finished"
                );
            }
            if let Some((group, pass)) = lighting {
                tracing::info!(
                    group = group.label(),
                    pass,
                    key = %self.key,
                    build_ms,
                    ready = made.is_some(),
                    "scene lighting pipeline build finished"
                );
            }
            super::library::note_time(&self.key, build_ms);
            made
        });
    }

    fn make_with(&self, build: impl FnOnce() -> Option<HostPipeline>) {
        self.made.get_or_init(|| {
            // Ported from fxceless/victory-fork #1353: a panicking translation
            // must complete this queue entry and wake its waiters.
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(build)) {
                Ok(pipeline) => pipeline,
                Err(_) => {
                    tracing::warn!(shaders = ?self.shaders, "host pipeline build panicked");
                    None
                }
            }
        });
        self.notify_waiters();
    }

    /// Wakes this pipeline's waiters after publishing its result. Taking the
    /// lock prevents a waiter from missing the notification between checking
    /// the result and going to sleep.
    fn notify_waiters(&self) {
        let (lock, done) = &self.done;
        let _held = lock.lock().unwrap_or_else(|e| e.into_inner());
        done.notify_all();
    }
}

/// Why a pipeline has no host pipeline (diagnostics): its shaders that do
/// not translate, else "refused" or "being made"; `None` if it has one.
#[cfg(feature = "diagnostics")]
pub(crate) fn missing(p: &Pending) -> Option<String> {
    match p.made.get() {
        Some(Some(_)) => None,
        None => Some("being made".into()),
        Some(None) => {
            let failed: Vec<String> = p
                .shaders
                .iter()
                .filter(|s| matches!(s.translated.get(), Some(None)))
                .map(|s| format!("{} {}", s.stage, s.hash))
                .collect();
            Some(if failed.is_empty() {
                match super::host::refusal(&p.shaders, p.graphics.as_deref()) {
                    Some(why) => format!("refused {:?} ({why})", p.shaders),
                    None => format!("refused {:?}", p.shaders),
                }
            } else {
                failed.join(" + ")
            })
        }
    }
}

/// The hashes of the shaders `p` is made of.
pub(crate) fn hashes(p: &Pending) -> String {
    let hashes: Vec<&str> = p.shaders.iter().map(|s| s.hash.as_str()).collect();
    hashes.join("+")
}

/// Waiting allowed per title frame, over all threads.
fn wait_budget() -> Duration {
    static BUDGET: OnceLock<Duration> = OnceLock::new();
    *BUDGET.get_or_init(|| {
        let millis = std::env::var("VICTORY_PIPELINE_WAIT_MS")
            .ok()
            .and_then(|value| value.trim().parse::<u64>().ok())
            .unwrap_or(500);
        tracing::info!(millis, "host pipeline wait budget per frame");
        Duration::from_millis(millis)
    })
}

/// As [`wait_budget`], for passes over the screen (`VICTORY_SCREEN_WAIT_MS`,
/// 10 s; 0: like the others). Below the title's 30 s watchdog.
fn screen_budget() -> Duration {
    static BUDGET: OnceLock<Duration> = OnceLock::new();
    *BUDGET.get_or_init(|| {
        let millis = std::env::var("VICTORY_SCREEN_WAIT_MS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(10_000);
        Duration::from_millis(millis)
    })
}

/// Whether passes over the screen go before the others.
fn screens_first() -> bool {
    !screen_budget().is_zero()
}

/// Pipelines queued and not made yet.
static WAITING: AtomicU64 = AtomicU64::new(0);

/// Pipelines queued and not made yet (for the frame line).
pub(crate) fn waiting() -> u64 {
    WAITING.load(Ordering::Relaxed)
}

/// The host pipeline if it is made (or is made within the frame's budget);
/// queues it on first use.
pub(crate) fn ready(p: &Arc<Pending>) -> Option<&HostPipeline> {
    // A still-pending pipeline was requested by the title too. Prewarm it
    // on the next launch, even if this run never got to use it.
    let lighting = if !p.used.load(Ordering::Relaxed) && !p.used.swap(true, Ordering::Relaxed) {
        super::library::note_used(&p.key);
        if super::known::recording() == super::known::Recording::Used {
            super::known::note(&p.key, &p.shaders, p.graphics.as_deref());
        }
        scene_lighting(&p.key).map(|(group, pass)| (group, pass, crate::frame::current()))
    } else {
        None
    };
    let pending_at_use = p.made.get().is_none();
    if pending_at_use {
        start(p, REQUESTED, false);
        if p.graphics.is_none() && compute_waits() {
            // Made here, or waited for while a worker makes it (fxceless #1312).
            p.make();
        } else {
            wait(p, crate::frame::current());
        }
    }
    let state = p.made.get();
    let host = state.and_then(Option::as_ref);
    if let Some((group, pass, frame)) = lighting {
        tracing::info!(
            group = group.label(),
            pass,
            key = %p.key,
            frame,
            pending_at_use,
            pending = state.is_none(),
            ready = host.is_some(),
            "scene lighting pipeline first use"
        );
    }
    host
}

/// Whether a dispatch waits unconditionally for its compute pipeline
/// (`VICTORY_PIPELINE_COMPUTE_WAIT=1`; OFF by default per fxceless#1420 because
/// unconditional compute waits can stall the main thread >30 s on cutscene
/// transitions and trigger the title's watchdog fault `+0x23cf683`).
fn compute_waits() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_PIPELINE_COMPUTE_WAIT").is_some_and(|v| v == "1"))
}

/// Makes `p` on this thread if it is not made yet (waiting for a worker
/// that is making it); whether it has a host pipeline.
pub(crate) fn now(p: &Arc<Pending>) -> bool {
    p.make();
    p.made.get().is_some_and(|made| made.is_some())
}

/// Pipelines made again for the formats bound at a draw, since the start.
static VARIANTS: AtomicU64 = AtomicU64::new(0);

/// Whether a draw into views of other formats than its pipeline declares gets a
/// host pipeline for those formats ([`for_formats`]); on unless `VICTORY_TARGET_VARIANTS=0`.
fn variants_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_TARGET_VARIANTS").is_none_or(|v| v != "0"))
}

/// The host pipeline for a draw with `p` into views of the formats `bound`
/// that `p` does not declare.
#[cold]
pub(crate) fn for_formats<'a>(p: &'a Arc<Pending>, bound: &TargetFormats) -> Option<&'a HostPipeline> {
    match p.graphics.as_deref() {
        Some(g) if variants_on() => ready(variant(p, g, &super::host::formats_for(&p.formats, bound))),
        _ => ready(p),
    }
}

fn variant<'a>(p: &'a Arc<Pending>, g: &GraphicsState, bound: &TargetFormats) -> &'a Arc<Pending> {
    let mut at = p;
    for _ in 0..64 {
        let next = at.variant.get_or_init(|| {
            let so_far = VARIANTS.fetch_add(1, Ordering::Relaxed) + 1;
            tracing::info!(
                declared = ?p.formats,
                bound = ?bound,
                so_far,
                "a pipeline is made again for the render target formats bound at its draw (VICTORY_TARGET_VARIANTS=0: use title pipeline)"
            );
            Arc::new(Pending::new(p.shaders.clone(), Some(Box::new(g.with_formats(bound)))))
        });
        if next.formats == *bound {
            return next;
        }
        at = next;
    }
    p
}

/// Start the head deformation producer during loading even on a fresh library.
/// Ported from TaynanGT/Vice-Tay@3e3fd579 (GPL-3.0). The existing shared
/// frame deadline still bounds a first dispatch that reaches it before a worker.
const HEAD_DEFORMATION: &str = "61e54e90adccaf6a";
/// A first-frame compute pass that waited for its PSO during a cold NVIDIA run.
const FIRST_FRAME_IMAGE: &str = "ebe4e53f031f5249";

fn is_startup_producer(stage: &str, hash: &str) -> bool {
    stage == "compute" && matches!(hash, HEAD_DEFORMATION | FIRST_FRAME_IMAGE)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SceneLightingMode {
    Off,
    Materials,
    Atmosphere,
    All,
}

impl SceneLightingMode {
    fn for_adapter(value: Option<&str>, adapter_ids: Option<(u32, u32)>) -> Self {
        match value {
            Some("materials") => Self::Materials,
            Some("atmosphere") => Self::Atmosphere,
            Some("1") => Self::All,
            // The native 1080p opening was tested on the desktop RTX 4090.
            // Promoting the fog passes too delayed other visible draws.
            None if adapter_ids == Some((0x10de, 0x2684)) => Self::Materials,
            _ => Self::Off,
        }
    }

    fn includes(self, group: Self) -> bool {
        self == Self::All || self == group
    }

    fn label(self) -> &'static str {
        match self {
            Self::Off => "0",
            Self::Materials => "materials",
            Self::Atmosphere => "atmosphere",
            Self::All => "1",
        }
    }
}

/// Full PSO keys of lighting passes still in flight when first bound in both
/// NVIDIA startup captures. Their first-use waits use the ordinary budget.
fn scene_lighting(key: &str) -> Option<(SceneLightingMode, &'static str)> {
    use SceneLightingMode::{Atmosphere, Materials};
    match key {
        "6e43c05826326e95c52b2cb6cbd07415" => Some((Materials, "standard")),
        "343f7d439b9494014316c30ace69c481" => Some((Materials, "standard without directional light")),
        "5f4a6938b0e302ada858d875ee148d3a" => Some((Materials, "skin")),
        "8c3c100697f46fed98a0e25b711f173f" => Some((Materials, "skin without directional light")),
        "0336f3bf2ac9f035fbca84a050b430e7" => Some((Materials, "studio standard")),
        "bc189c2ebfe68e94ec9a1eef3066107f" => Some((Materials, "studio skin")),
        "d25ba210a974bdb2d659d4d03c020810" => Some((Atmosphere, "classified reconstruction full")),
        "7a41bbbcb6f6fb17ca574219a71820b4" => Some((Atmosphere, "classified reconstruction without alpha")),
        _ => None,
    }
}

fn prewarm_scene_lighting() -> SceneLightingMode {
    static MODE: OnceLock<SceneLightingMode> = OnceLock::new();
    *MODE.get_or_init(|| {
        let setting = std::env::var("VICTORY_PREWARM_SCENE_LIGHTING").ok();
        let adapter_ids = crate::host::host().and_then(|host| host.adapter_ids);
        SceneLightingMode::for_adapter(setting.as_deref(), adapter_ids)
    })
}

/// Start the measured first-frame producers before their first consumers,
/// including when no earlier run recorded their keys.
pub(crate) fn early(p: &Arc<Pending>) {
    let prewarm = if let Some((group, pass)) = scene_lighting(&p.key) {
        let mode = prewarm_scene_lighting();
        let prewarm = mode.includes(group) && workers();
        tracing::info!(group = group.label(), pass, key = %p.key, mode = mode.label(), prewarm, "scene lighting pipeline created");
        prewarm
    } else {
        false
    };
    let priority = if let Some(shader) = p.startup_producer_hash() {
        tracing::info!(shader, key = %p.key, "startup producer queued at title creation");
        REQUESTED
    } else if prewarm {
        REQUESTED
    } else if !p.shaders.is_empty() && super::library::wanted_early(&p.key) {
        EARLY
    } else {
        return;
    };
    super::library::EARLY.fetch_add(1, Ordering::Relaxed);
    start(p, priority, prewarm);
}

/// Whether the frame's budget is one for all threads together: a thread
/// that waits takes what is left of it and gives back what it did not
/// use. Counted only when a wait had ended, the budget was one per thread:
/// each of the title's five recording threads began its first wait of a
/// frame with nothing counted yet and waited the whole half second, 2.5 s
/// of waiting in every frame in which pipelines were being made (runs
/// 34-49: "2504 ms waiting for pipelines" in each such frame).
/// On by default; `VICTORY_PIPELINE_WAIT_SHARED=0` counts as before.
fn shared_budget() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_PIPELINE_WAIT_SHARED").is_none_or(|v| v != "0"))
}

/// Whether one pipeline is waited for at most one budget over the whole run,
/// rather than stalling every frame it stays in view while compiling
/// (`VICTORY_PIPELINE_WAIT_ONCE=0`: wait every frame as before).
fn wait_once() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_PIPELINE_WAIT_ONCE").is_none_or(|v| v != "0"))
}

/// Shared wall-clock deadline per frame so concurrent recording threads wait
/// together within one frame budget instead of starving each other (ported
/// from VIctory-RTX3090).
struct FrameDeadline(Option<(u64, Instant)>);

impl FrameDeadline {
    fn remaining(&mut self, frame: u64, budget: Duration, now: Instant) -> Duration {
        match self.0 {
            Some((previous, _)) if frame < previous => Duration::ZERO,
            Some((previous, started)) if frame == previous => {
                budget.saturating_sub(now.saturating_duration_since(started))
            }
            _ => {
                self.0 = Some((frame, now));
                budget
            }
        }
    }
}

fn parse_wait_again_ms(raw: Option<&str>) -> Option<Duration> {
    let millis = raw?.trim().parse::<u64>().ok()?;
    Some(Duration::from_millis(millis))
}

/// What a pipeline still being made may take of a frame's budget after the
/// first frame that waited for it (`VICTORY_PIPELINE_WAIT_AGAIN_MS`; unset:
/// [`wait_budget`] every frame, as before). Not for passes over the screen.
fn wait_again_budget() -> Option<Duration> {
    static BUDGET: OnceLock<Option<Duration>> = OnceLock::new();
    *BUDGET.get_or_init(|| {
        let raw = std::env::var("VICTORY_PIPELINE_WAIT_AGAIN_MS").ok();
        let budget = parse_wait_again_ms(raw.as_deref())?;
        tracing::info!(
            millis = budget.as_millis() as u64,
            "host pipeline wait budget after its first frame"
        );
        Some(budget)
    })
}

fn budget_for(first_wait: u64, frame: u64, full: Duration, again: Option<Duration>) -> Duration {
    if first_wait == 0 || first_wait == frame.wrapping_add(1) {
        full
    } else {
        again.unwrap_or(full)
    }
}

fn apply_again_budget(
    first_wait: &AtomicU64,
    frame: u64,
    available: Duration,
    full: Duration,
    again: Option<Duration>,
) -> Duration {
    let Some(again) = again.filter(|_| !available.is_zero()) else {
        return available;
    };
    let mine = frame.wrapping_add(1);
    let first = match first_wait.compare_exchange(0, mine, Ordering::Relaxed, Ordering::Relaxed) {
        Ok(_) => mine,
        Err(first) => first,
    };
    available.min(budget_for(first, frame, full, Some(again)))
}

/// Waits for `p` while frame `frame` has budget left.
fn wait(p: &Pending, frame: u64) {
    let screen = p.screen && screens_first();
    let budget = if screen { screen_budget() } else { wait_budget() };
    if budget.is_zero() {
        return;
    }
    let own = if wait_once() {
        let own = budget.saturating_sub(Duration::from_micros(p.waited_us.load(Ordering::Relaxed)));
        if own.is_zero() {
            return;
        }
        own
    } else {
        Duration::MAX
    };
    // The frame the budget belongs to and what its callers have waited.
    static SPENT: [Mutex<(u64, Duration)>; 2] = [const { Mutex::new((u64::MAX, Duration::ZERO)) }; 2];
    static DEADLINES: [Mutex<FrameDeadline>; 2] = [const { Mutex::new(FrameDeadline(None)) }; 2];
    let spent_of = &SPENT[usize::from(screen)];
    let again = if screen { None } else { wait_again_budget() };
    let shared = shared_budget();
    let started = Instant::now();
    let available = if shared {
        DEADLINES[usize::from(screen)]
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remaining(frame, budget, started)
            .min(own)
    } else {
        let mut spent = spent_of.lock().unwrap_or_else(|e| e.into_inner());
        if spent.0 != frame {
            *spent = (frame, Duration::ZERO);
        }
        budget.saturating_sub(spent.1).min(own)
    };
    let left = apply_again_budget(&p.first_wait, frame, available, budget, again);
    if left.is_zero() {
        return;
    }
    let waiting = crate::timeline::span("pipeline: first use waits for a host pipeline");
    let (lock, done) = &p.done;
    let mut held = lock.lock().unwrap_or_else(|e| e.into_inner());
    while p.made.get().is_none() {
        let rest = left.saturating_sub(started.elapsed());
        if rest.is_zero() {
            break;
        }
        held = done.wait_timeout(held, rest).unwrap_or_else(|e| e.into_inner()).0;
    }
    drop(held);
    let waited = started.elapsed().min(left);
    if wait_once() && p.made.get().is_none() {
        p.waited_us.fetch_add(waited.as_micros() as u64, Ordering::Relaxed);
    }
    waiting.end();
    if screen && waited > Duration::from_millis(500) {
        tracing::info!(
            ms = waited.as_millis() as u64,
            made = p.made.get().is_some(),
            shaders = ?p.shaders,
            "a pass over the screen was waited for (VICTORY_SCREEN_WAIT_MS=0: dropped past half a second a frame)"
        );
    }
    if !shared {
        let mut spent = spent_of.lock().unwrap_or_else(|e| e.into_inner());
        // A frame that began meanwhile has its own budget.
        if spent.0 == frame {
            spent.1 += waited;
        }
    }
    #[cfg(feature = "diagnostics")]
    crate::copystat::add(
        crate::copystat::C::PipelineWaitUs,
        started.elapsed().as_micros() as u64,
    );
}

const NOT_QUEUED: u8 = 0;
const EARLY: u8 = 1;
const REQUESTED: u8 = 2;
const MAKING: u8 = 3;

/// How many workers may make pipelines at once that are known to take long
/// and that no draw has asked for: a quarter of them. On a fresh cache (a
/// change of the translator or the driver) the early list begins with
/// programs that take tens of seconds each: all 16 workers were in them
/// through the whole of the title's loading, 97 pipelines made in 20 s, and
/// the first minute and a half of the world ran at 0.5 to 1.6 s a frame,
/// dropping up to 2,900 draws a frame (run shaders-1).
/// `VICTORY_PIPELINE_SLOW=0`: in the order the title creates them, as before.
fn slow_limit() -> usize {
    static LIMIT: OnceLock<usize> = OnceLock::new();
    *LIMIT.get_or_init(|| {
        if std::env::var_os("VICTORY_PIPELINE_SLOW").is_some_and(|v| v == "0") {
            usize::MAX
        } else {
            let asked = std::env::var("VICTORY_PIPELINE_WORKERS")
                .ok()
                .and_then(|v| v.trim().parse().ok());
            (worker_count(asked, std::thread::available_parallelism().map_or(2, |n| n.get())) / 4).max(1)
        }
    })
}

struct Queue {
    /// Requested passes over the screen: before all others, and the only ones
    /// [`SCREEN_WORKERS`] take.
    screen: VecDeque<Arc<Pending>>,
    early: VecDeque<Arc<Pending>>,
    /// Those of the early ones known to take long, and how many of them are
    /// being made ([`slow_limit`]).
    slow: VecDeque<Arc<Pending>>,
    slow_now: usize,
    requested: VecDeque<Arc<Pending>>,
    /// Requested pipelines known to take long: served after fast requested
    /// pipelines so quick draws are never stuck behind 10-second compiles.
    requested_slow: VecDeque<Arc<Pending>>,
}

impl Queue {
    const fn new() -> Self {
        Self {
            screen: VecDeque::new(),
            early: VecDeque::new(),
            slow: VecDeque::new(),
            slow_now: 0,
            requested: VecDeque::new(),
            requested_slow: VecDeque::new(),
        }
    }

    /// Queues an unrequested pipeline or promotes one queued at creation.
    /// Returns whether it is new to the queue, or `None` if nothing changed.
    fn push(&mut self, p: &Arc<Pending>, priority: u8, prewarm: bool) -> Option<bool> {
        let slow = !prewarm && slow_limit() != usize::MAX && super::library::slow(&p.key);
        self.push_as(p, priority, slow)
    }

    fn push_as(&mut self, p: &Arc<Pending>, priority: u8, slow: bool) -> Option<bool> {
        let prev = p.queue_state.load(Ordering::Relaxed);
        if prev >= priority {
            return None;
        }
        p.queue_state.store(priority, Ordering::Relaxed);
        if priority == REQUESTED && p.screen && screens_first() {
            self.screen.push_back(p.clone());
        } else if priority == REQUESTED && slow {
            self.requested_slow.push_back(p.clone());
        } else if priority == REQUESTED {
            self.requested.push_back(p.clone());
        } else if slow {
            self.slow.push_back(p.clone());
        } else {
            self.early.push_back(p.clone());
        }
        Some(prev == NOT_QUEUED)
    }

    fn pop(&mut self, screens_only: bool, slow_limit: usize) -> Option<Arc<Pending>> {
        // An early entry can have been promoted and claimed already.
        let unclaimed = |list: &mut VecDeque<Arc<Pending>>| {
            std::iter::from_fn(|| list.pop_front()).find(|p| p.queue_state.load(Ordering::Relaxed) == EARLY)
        };
        let mut p = self.screen.pop_front();
        if p.is_none() && !screens_only {
            p = self
                .requested
                .pop_front()
                .or_else(|| self.requested_slow.pop_front())
                .or_else(|| unclaimed(&mut self.early));
            if p.is_none() && self.slow_now < slow_limit {
                p = unclaimed(&mut self.slow);
                if let Some(p) = &p {
                    p.was_slow.store(true, Ordering::Relaxed);
                    self.slow_now += 1;
                }
            }
        }
        let p = p?;
        p.queue_state.store(MAKING, Ordering::Relaxed);
        Some(p)
    }
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue::new());
static AVAILABLE: Condvar = Condvar::new();

/// Start or promote work for a draw without waiting behind the entire early
/// list. Queue changes and worker claims happen under the same lock.
fn start(p: &Arc<Pending>, priority: u8, prewarm: bool) {
    if p.queue_state.load(Ordering::Relaxed) >= priority {
        return;
    }
    if !workers() {
        if p.queue_state.swap(MAKING, Ordering::Relaxed) == NOT_QUEUED {
            p.make();
        }
        return;
    }
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(new) = queue.push(p, priority, prewarm) {
        if new {
            PEAK.fetch_max(WAITING.fetch_add(1, Ordering::Relaxed) + 1, Ordering::Relaxed);
        }
        // (One woken could be a worker that takes passes over the screen
        // alone: it would leave the pipeline to nobody.)
        AVAILABLE.notify_all();
    }
}

/// Workers that make passes over the screen alone, besides the others.
const SCREEN_WORKERS: usize = 2;

fn next(screens_only: bool) -> Arc<Pending> {
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if let Some(p) = queue.pop(screens_only, slow_limit()) {
            return p;
        }
        queue = AVAILABLE.wait(queue).unwrap_or_else(|e| e.into_inner());
    }
}

/// How many workers make pipelines: `asked` (`VICTORY_PIPELINE_WORKERS`, 1 to
/// 64), else two thirds of the logical processors, 2 to 16. They run below the
/// title's own threads, and a cold cache queues hundreds at once.
fn worker_count(asked: Option<usize>, processors: usize) -> usize {
    match asked {
        Some(n) => n.clamp(1, 64),
        None => (processors * 2 / 3).clamp(2, 16),
    }
}

/// Starts the workers ([`worker_count`]) on first use.
fn workers() -> bool {
    static RUNNING: OnceLock<bool> = OnceLock::new();
    *RUNNING.get_or_init(|| {
        let mut running = false;
        let workers = worker_count(
            std::env::var("VICTORY_PIPELINE_WORKERS")
                .ok()
                .and_then(|v| v.trim().parse().ok()),
            std::thread::available_parallelism().map_or(2, |n| n.get()),
        );
        tracing::info!(workers, "pipeline workers");
        let screens = if screens_first() { SCREEN_WORKERS } else { 0 };
        for i in 0..workers + screens {
            let screens_only = i >= workers;
            let spawned = std::thread::Builder::new()
                .name(format!("victory-pipelines-{i}"))
                .spawn(move || {
                    // Below the title's own threads (loading, recording),
                    // and the streaming one, which is below normal itself
                    // (`VICTORY_PIPELINE_LOWEST=0`: level with it, as before).
                    let lowest = !screens_only && std::env::var_os("VICTORY_PIPELINE_LOWEST").is_none_or(|v| v != "0");
                    // SAFETY: a plain call on our own thread.
                    unsafe {
                        use windows::Win32::System::Threading::*;
                        let priority = if lowest { THREAD_PRIORITY_LOWEST } else { THREAD_PRIORITY_BELOW_NORMAL };
                        let _ = SetThreadPriority(GetCurrentThread(), priority);
                    }
                    loop {
                        let p = next(screens_only);
                        p.make();
                        if p.was_slow.load(Ordering::Relaxed) {
                            let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
                            queue.slow_now -= 1;
                            AVAILABLE.notify_all();
                        }
                        if WAITING.fetch_sub(1, Ordering::Relaxed) == 1 {
                            drained();
                        } else {
                            super::library::save(false);
                        }
                    }
                });
            if let Err(e) = spawned {
                tracing::warn!(error = %e, "no pipeline worker");
            } else {
                running = true;
            }
        }
        running
    })
}

/// The most pipelines waiting at once since the workers last ran out.
static PEAK: AtomicU64 = AtomicU64::new(0);

/// The workers ran out of work: logged after a batch of 10 or more, and
/// the cache saved (at most every 20 s).
fn drained() {
    use super::library::{EARLY, LOADED, MADE, STATIC_SAMPLERS_RECREATED};
    if PEAK.swap(0, Ordering::Relaxed) >= 10 {
        tracing::info!(
            made = MADE.load(Ordering::Relaxed),
            loaded = LOADED.load(Ordering::Relaxed),
            static_samplers_recreated = STATIC_SAMPLERS_RECREATED.load(Ordering::Relaxed),
            started_early = EARLY.load(Ordering::Relaxed),
            "host pipelines all made"
        );
    }
    super::library::save(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warm_book_includes_requested_format_variants() {
        use super::super::{known, library, shader};
        const FIXTURE: &str = "VICTORY_TEST_PIPELINE_RECORDING_DIR";
        let Ok(dir) = std::env::var(FIXTURE) else {
            for mode in ["0", "used", "1"] {
                let dir = tempfile::tempdir().unwrap();
                let out = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--exact", "pipeline::make::tests::warm_book_includes_requested_format_variants"])
                    .env(FIXTURE, dir.path())
                    .env("VICTORY_PIPELINE_BOOK", mode)
                    .output().unwrap();
                assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
                assert!(String::from_utf8_lossy(&out.stdout).contains("1 passed"));
            }
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        library::use_pipeline_cache(dir.clone());
        let vs = shader("vertex", b"synthetic vertex");
        let mut state = Box::<GraphicsState>::default();
        state.targets.NumRenderTargets = 1;
        let base = Arc::new(Pending::new(vec![vs], Some(state)));
        let mut formats = base.formats;
        formats[0] = 28; // RGBA8_UNORM
        let requested = variant(&base, base.graphics.as_deref().unwrap(), &formats);
        assert_ne!(base.key, requested.key);
        // Exercise first-use recording even when compilation returned no host PSO.
        assert!(requested.made.set(None).is_ok());
        for _ in 0..2 {
            assert!(ready(requested).is_none());
        }
        known::flush();
        let mut recorded = known::keys(&dir);
        recorded.sort();
        let mut expected = match known::recording() {
            known::Recording::Off => vec![],
            known::Recording::Used => vec![requested.key.clone()],
            known::Recording::All => vec![base.key.clone(), requested.key.clone()],
        };
        expected.sort();
        assert_eq!(recorded, expected);
    }

    #[test]
    fn only_the_two_first_frame_compute_producers_are_promoted_at_creation() {
        for hash in [HEAD_DEFORMATION, FIRST_FRAME_IMAGE] {
            assert!(is_startup_producer("compute", hash));
            assert!(!is_startup_producer("pixel", hash));
        }
        assert!(!is_startup_producer("compute", "970c4fbb3b017c0e"));
        assert!(!is_startup_producer("compute", "unknown"));
    }

    #[test]
    fn scene_lighting_prewarm_keeps_screen_first_and_claims_each_pipeline_once() {
        let mut lighting = Pending::new(Vec::new(), None);
        lighting.key = "6e43c05826326e95c52b2cb6cbd07415".to_owned();
        assert_eq!(scene_lighting(&lighting.key), Some((SceneLightingMode::Materials, "standard")));
        assert_eq!(scene_lighting("6e43c05826326e95c52b2cb6cbd07416"), None);
        assert!(!lighting.screen);
        let lighting = Arc::new(lighting);
        let delayed = Arc::new(Pending::new(Vec::new(), None));
        let mut queue = Queue::new();
        assert_eq!(queue.push_as(&lighting, EARLY, true), Some(true));
        assert_eq!(queue.push_as(&delayed, REQUESTED, true), Some(true));
        assert_eq!(queue.push(&lighting, REQUESTED, true), Some(false));
        assert_eq!(queue.push(&lighting, REQUESTED, false), None);

        if screens_first() {
            let mut screen = Pending::new(Vec::new(), None);
            screen.screen = true;
            let screen = Arc::new(screen);
            assert_eq!(queue.push_as(&screen, REQUESTED, false), Some(true));
            assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &screen));
            assert!(queue.pop(true, 1).is_none());
        }
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &lighting));
        let mut builds = 0;
        lighting.make_with(|| {
            builds += 1;
            None
        });
        assert_eq!(builds, 1);
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &delayed));
        assert!(queue.pop(false, 1).is_none());
        assert_eq!(queue.push(&lighting, REQUESTED, true), None);
    }

    #[test]
    fn scene_lighting_prewarm_selects_the_two_groups_independently() {
        use SceneLightingMode::{All, Atmosphere, Materials, Off};
        let group_for = |key| scene_lighting(key).map(|(group, _)| group);
        assert_eq!(group_for("d25ba210a974bdb2d659d4d03c020810"), Some(Atmosphere));
        assert_eq!(group_for("7a41bbbcb6f6fb17ca574219a71820b4"), Some(Atmosphere));
        assert_eq!(group_for("e8c1306efd3dd8f050d4a5f7e34bbb41"), None);
        assert_eq!(group_for("820ffee513cef10ff1a2fb70536a4272"), None);
        for (value, mode, materials, atmosphere) in [
            (None, Materials, true, false),
            (Some("0"), Off, false, false),
            (Some("materials"), Materials, true, false),
            (Some("atmosphere"), Atmosphere, false, true),
            (Some("1"), All, true, true),
            (Some("unknown"), Off, false, false),
        ] {
            assert_eq!(SceneLightingMode::for_adapter(value, Some((0x10de, 0x2684))), mode);
            assert_eq!(mode.includes(Materials), materials);
            assert_eq!(mode.includes(Atmosphere), atmosphere);
        }
        for ids in [None, Some((0x10de, 0x2800)), Some((0x1002, 0x2684))] {
            assert_eq!(SceneLightingMode::for_adapter(None, ids), Off);
            assert_eq!(SceneLightingMode::for_adapter(Some("atmosphere"), ids), Atmosphere);
        }
    }

    #[test]
    fn worker_count_follows_the_processors_and_the_switch() {
        assert_eq!(worker_count(None, 1), 2);
        assert_eq!(worker_count(None, 24), 16);
        assert_eq!(worker_count(None, 64), 16);
        assert_eq!(worker_count(Some(0), 24), 1);
        assert_eq!(worker_count(Some(20), 24), 20);
    }

    #[test]
    fn completing_one_pipeline_does_not_take_another_pipelines_wait_lock() {
        let pending = Pending::new(Vec::new(), None);
        let held = pending.done.0.lock().unwrap();
        let (send, finished) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let unrelated = Pending::new(Vec::new(), None);
            unrelated.make();
            send.send(unrelated.made.get().is_some()).unwrap();
        });
        let result = finished.recv_timeout(Duration::from_secs(5));
        drop(held);
        worker.join().unwrap();
        assert_eq!(result, Ok(true));
        assert!(pending.made.get().is_none());
    }

    /// A first use queues the pipeline and, within the budget, gets the
    /// worker's answer (here: no host pipeline for no shaders).
    #[test]
    fn first_use_is_made_by_a_worker() {
        let p = Arc::new(Pending::new(Vec::new(), None));
        assert!(ready(&p).is_none());
        assert_ne!(p.queue_state.load(Ordering::Relaxed), NOT_QUEUED);
        let started = Instant::now();
        while p.made.get().is_none() && started.elapsed() < Duration::from_secs(10) {
            std::thread::yield_now();
        }
        assert!(matches!(p.made.get(), Some(None)));
    }

    #[test]
    fn pending_pipeline_is_recorded_for_the_next_launch() {
        let mut p = Pending::new(Vec::new(), None);
        p.key = "pending-pipeline-test".to_owned();
        // Simulate a worker that has taken the job but cannot finish it yet.
        p.queue_state.store(MAKING, Ordering::Relaxed);
        let p = Arc::new(p);

        assert!(!super::super::library::wanted_early(&p.key));
        assert!(ready(&p).is_none());
        assert!(p.made.get().is_none());
        assert!(super::super::library::wanted_early(&p.key));
    }

    #[test]
    fn draws_promote_early_pipelines_without_claiming_them_twice() {
        let earlier = Arc::new(Pending::new(Vec::new(), None));
        let promoted = Arc::new(Pending::new(Vec::new(), None));
        let requested = Arc::new(Pending::new(Vec::new(), None));
        let mut queue = Queue::new();

        assert_eq!(queue.push(&earlier, EARLY, false), Some(true));
        assert_eq!(queue.push(&promoted, EARLY, false), Some(true));
        assert_eq!(queue.push(&requested, REQUESTED, false), Some(true));
        assert_eq!(queue.push(&promoted, REQUESTED, false), Some(false));
        assert_eq!(queue.push(&promoted, REQUESTED, false), None);

        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &requested));
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &promoted));
        assert_eq!(queue.push(&promoted, REQUESTED, false), None);
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &earlier));
        assert!(queue.pop(false, 1).is_none());
    }

    #[test]
    fn pipelines_known_to_take_long_leave_workers_for_the_others() {
        let new = || Arc::new(Pending::new(Vec::new(), None));
        let (long, longer, asked, quick) = (new(), new(), new(), new());
        let mut queue = Queue::new();
        for p in [&long, &longer, &asked] {
            assert_eq!(queue.push_as(p, EARLY, true), Some(true));
        }
        assert_eq!(queue.push_as(&quick, EARLY, false), Some(true));
        // The quick one first, then one long one at a time; one a draw asks
        // for waits for nobody.
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &quick));
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &long));
        assert!(queue.pop(false, 1).is_none());
        assert_eq!(queue.push_as(&asked, REQUESTED, true), Some(false));
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &asked));
        assert!(!asked.was_slow.load(Ordering::Relaxed));
        assert!(queue.pop(false, 1).is_none());
        queue.slow_now -= 1;
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &longer));
        assert!(queue.pop(false, 1).is_none());
    }

    /// Passes over the screen go before all others, and workers of their own
    /// take nothing else.
    #[test]
    fn passes_over_the_screen_go_first() {
        let of = |screen| {
            let mut p = Pending::new(Vec::new(), None);
            p.screen = screen;
            Arc::new(p)
        };
        let (world, screen) = (of(false), of(true));
        let mut queue = Queue::new();
        assert_eq!(queue.push(&world, REQUESTED, false), Some(true));
        assert_eq!(queue.push(&screen, REQUESTED, false), Some(true));
        assert!(Arc::ptr_eq(&queue.pop(true, 1).unwrap(), &screen));
        assert!(queue.pop(true, 1).is_none());
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &world));
    }

    /// Fast requested pipelines compile ahead of known-slow requested pipelines,
    /// while known-slow requested pipelines still preempt early background work.
    #[test]
    fn fast_requested_pipelines_go_before_slow_requested() {
        let new = || Arc::new(Pending::new(Vec::new(), None));
        let (slow_req, fast_req, early_fast) = (new(), new(), new());
        let mut queue = Queue::new();
        assert_eq!(queue.push_as(&early_fast, EARLY, false), Some(true));
        assert_eq!(queue.push_as(&slow_req, REQUESTED, true), Some(true));
        assert_eq!(queue.push_as(&fast_req, REQUESTED, false), Some(true));
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &fast_req));
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &slow_req));
        assert!(Arc::ptr_eq(&queue.pop(false, 1).unwrap(), &early_fast));
        assert!(queue.pop(false, 1).is_none());
    }

    #[test]
    fn concurrent_pipeline_waits_share_the_frame_deadline() {
        let mut deadline = FrameDeadline(None);
        let budget = Duration::from_millis(500);
        let now = Instant::now();
        assert_eq!(deadline.remaining(11, budget, now), budget);
        let later = now + Duration::from_millis(200);
        assert_eq!(deadline.remaining(11, budget, later), Duration::from_millis(300));
        let expired = now + budget;
        assert_eq!(deadline.remaining(11, budget, expired), Duration::ZERO);
        assert_eq!(deadline.remaining(12, budget, expired), budget);
        assert_eq!(deadline.remaining(11, budget, expired), Duration::ZERO);
    }
}
