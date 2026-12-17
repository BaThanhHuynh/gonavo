use gonavo::broker;
use gonavo::filters;
use gonavo::launcher_window::search_filtered;
use gonavo::walk::ExtraDrives;
use std::time::{Duration, Instant};

fn median(mut samples: Vec<Duration>) -> (f64, f64) {
    samples.sort();
    let at = |q: f64| samples[((samples.len() - 1) as f64 * q).round() as usize];
    (
        at(0.5).as_secs_f64() * 1000.0,
        at(0.95).as_secs_f64() * 1000.0,
    )
}

#[test]
#[ignore]
fn filtered_search_latency_through_the_service() {
    let root = std::env::var("GONAVO_SEARCH_BENCH_DIR").expect("set GONAVO_SEARCH_BENCH_DIR");
    let queries = [
        "lens".to_owned(),
        format!("in:{root} lens"),
        format!("in:{root}"),
        "folder:src".to_owned(),
        format!("in:{root} .rs modified:30d"),
        "size:>500mb".to_owned(),
        format!("files: in:{root} size:>1mb"),
    ];
    let runs = 40;
    let mut local = None;
    let mut extra = ExtraDrives::new();
    println!("query,results,p50_ms,p95_ms");
    for query in &queries {
        let mut samples = Vec::with_capacity(runs);
        let mut count = 0;
        for _ in 0..runs {
            let started = Instant::now();
            let found = match filters::parse(query) {
                Some(parsed) => search_filtered(&parsed, &mut local, &mut extra),
                None => broker::query_launcher(query).map(|items| {
                    items
                        .into_iter()
                        .filter_map(|(path, folder)| gonavo::launcher::from_path_kind(path, folder))
                        .collect()
                }),
            }
            .expect("service query");
            samples.push(started.elapsed());
            count = found.len();
        }
        let (p50, p95) = median(samples);
        println!("{query},{count},{p50:.2},{p95:.2}");
        assert!(count > 0, "no results for {query}");
    }
}
