//! pantheond: hosts the multiverse, persists it, and lets observers watch.
//!
//!   pantheond [--port 8810] [--data data/multiverse] [--seed N] [--threads N]
//!             [--max-active N] [--min-active N] [--size 128] [--pace-ms 0] [--fresh]
//!
//! The world runs on whatever cores it is given; fewer threads make it slower, never
//! different.

mod api;
mod sky;
mod store;
mod view;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use cosmos::{Config, Multiverse};

struct Args {
    port: u16,
    data: PathBuf,
    seed: u64,
    threads: usize,
    cfg: Config,
    pace_ms: u64,
    fresh: bool,
    observatory: PathBuf,
}

fn parse() -> Args {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let mut a = Args {
        port: 8810,
        data: PathBuf::from("data/multiverse"),
        seed: 0x9A47_4E07,
        threads: cores.saturating_sub(2).max(1),
        cfg: Config::default(),
        pace_ms: 0,
        fresh: false,
        observatory: PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../observatory")),
    };
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < argv.len() {
        if argv[i] == "--fresh" {
            a.fresh = true;
            i += 1;
            continue;
        }
        let val = argv.get(i + 1).cloned().unwrap_or_default();
        let num = || val.parse::<u64>().unwrap_or_else(|_| panic!("{} needs a number", argv[i]));
        match argv[i].as_str() {
            "--port" => a.port = num() as u16,
            "--data" => a.data = PathBuf::from(&val),
            "--seed" => a.seed = num(),
            "--threads" => a.threads = num().max(1) as usize,
            "--max-active" => a.cfg.max_active = num() as usize,
            "--min-active" => a.cfg.min_active = num() as usize,
            "--searchers" => a.cfg.searchers = num() as usize,
            "--size" => {
                let s = (num() as usize / 4 * 4).max(16);
                a.cfg.w = s;
                a.cfg.h = s;
            }
            "--pace-ms" => a.pace_ms = num(),
            "--observatory" => a.observatory = PathBuf::from(&val),
            other => panic!("unknown argument {other}"),
        }
        i += 2;
    }
    a
}

fn main() {
    let args = parse();
    rayon::ThreadPoolBuilder::new().num_threads(args.threads).build_global().expect("thread pool");
    let store = store::Store::new(&args.data).expect("data directory");

    let mut m = if store.exists() && !args.fresh {
        match store.load() {
            Ok(mut m) => {
                eprintln!("pantheond: resumed multiverse {:x} at round {} ({} universes)", m.seed, m.round, m.entries.len());
                m.cfg.max_active = args.cfg.max_active;
                m.cfg.min_active = args.cfg.min_active;
                m.cfg.searchers = args.cfg.searchers;
                m.cfg.stillborn_after = args.cfg.stillborn_after;
                m.backfill_cosmic();
                m
            }
            Err(e) => panic!("cannot resume {}: {e} (use --fresh to start a new multiverse)", args.data.display()),
        }
    } else {
        eprintln!("pantheond: genesis, seed {:x}, {}x{} universes", args.seed, args.cfg.w, args.cfg.h);
        let mut m = Multiverse::genesis(args.seed, args.cfg.clone());
        m.backfill_cosmic();
        m
    };

    let snap = Arc::new(RwLock::new(Arc::new(view::Snap::build(&m, &view::Snap::empty(), 0.0, args.threads))));
    let stop = Arc::new(AtomicBool::new(false));
    {
        let stop = Arc::clone(&stop);
        ctrlc::set_handler(move || stop.store(true, Ordering::SeqCst)).expect("signal handler");
    }

    let addr = format!("127.0.0.1:{}", args.port);
    let server = Arc::new(tiny_http::Server::http(&addr).unwrap_or_else(|e| panic!("bind {addr}: {e}")));
    let pace = Arc::new(std::sync::Mutex::new(std::collections::HashMap::new()));
    let acts = Arc::new(std::sync::Mutex::new(Vec::new()));
    let ctx = Arc::new(api::Ctx { snap: Arc::clone(&snap), pace: Arc::clone(&pace), acts: Arc::clone(&acts),
                                  sky: sky::Cache::default(), observatory: args.observatory.clone() });
    for _ in 0..4 {
        let (server, ctx) = (Arc::clone(&server), Arc::clone(&ctx));
        std::thread::spawn(move || {
            while let Ok(req) = server.recv() {
                api::handle(&ctx, req);
            }
        });
    }
    eprintln!("pantheond: observatory at http://{addr}  ({} compute threads)", args.threads);

    let mut last_save = Instant::now();
    let mut window = (Instant::now(), 0u64);
    let mut rate = 0.0;
    while !stop.load(Ordering::SeqCst) {
        for (id, every) in pace.lock().unwrap().drain() {
            m.set_pace(id, every);
        }
        let queued: Vec<api::ActRequest> = acts.lock().unwrap().drain(..).collect();
        for a in queued {
            if let Err(e) = m.plant(a.universe, &a.author, a.x, a.y, &a.tape, a.copies, &a.note) {
                eprintln!("pantheond: act by {} in U{} refused: {e}", a.author, a.universe);
            }
        }
        let active = m.active_count() as u64;
        m.round();
        window.1 += active * m.cfg.census_every;
        let dt = window.0.elapsed().as_secs_f64();
        if dt >= 2.0 {
            rate = window.1 as f64 / dt;
            window = (Instant::now(), 0);
        }
        let next = view::Snap::build(&m, &snap.read().unwrap(), rate, args.threads);
        *snap.write().unwrap() = Arc::new(next);
        if last_save.elapsed() >= Duration::from_secs(60) {
            if let Err(e) = store.save(&m) {
                eprintln!("pantheond: save failed: {e}");
            }
            last_save = Instant::now();
        }
        if args.pace_ms > 0 {
            std::thread::sleep(Duration::from_millis(args.pace_ms));
        }
    }
    eprintln!("pantheond: saving before exit");
    store.save(&m).expect("final save");
}
