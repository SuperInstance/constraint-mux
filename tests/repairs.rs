use constraint_mux::consonance::*;
use constraint_mux::multiplexer::Multiplexer;

fn heard(chunks: &[&[u8]]) -> Vec<f64> {
    let mux = Multiplexer::new("t".into(), None, 115200);
    let mut rx = mux.subscribe_consonance();
    for c in chunks {
        mux.process_serial_data(c);
    }
    std::iter::from_fn(|| rx.try_recv().ok().map(|m| m.frequency)).collect()
}

#[test]
fn lines_split_between_reads_are_one_line() {
    assert_eq!(heard(&[b"F:44", b"0\n"]), [440.0]);
}

#[test]
fn only_note_on_with_velocity_is_a_note() {
    assert_eq!(heard(&["é café\n".as_bytes()]), [] as [f64; 0]);
    assert_eq!(
        heard(&[&[0x80, 69, 64], &[0x90, 69, 0], &[0xB0, 7, 100]]),
        [] as [f64; 0]
    );
    assert_eq!(
        heard(&[&[0xB0, 7, 100, 0x90], &[69, 100], b"F:220\n"]),
        [440.0, 220.0]
    );
}

#[test]
fn an_interval_scores_the_same_both_ways() {
    assert_eq!(consonance_score(880.0, 440.0), 1.0);
    for k in 1..400 {
        let f = 100.0 + 7.3 * f64::from(k);
        assert_eq!(consonance_score(f, 440.0), consonance_score(440.0, f));
    }
}

// Added after the run on the old code, where it never returned.
#[test]
fn infinity_and_nan_do_not_hang_or_count() {
    assert_eq!(heard(&[b"F:inf\nF:NaN\nF:-3\n"]), [] as [f64; 0]);
    assert_eq!(consonance_score(f64::INFINITY, 440.0), 0.0);
    let mut heat = ConsonanceHeatmap::new(0, 1.0, 2.0);
    heat.record_pair(f64::NAN, 1.5);
}

#[test]
fn pages_from_other_sites_are_refused() {
    use constraint_mux::websocket::origin_allowed;
    let host = Some("127.0.0.1:3000");
    assert!(origin_allowed(None, host));
    assert!(origin_allowed(Some("http://127.0.0.1:3000"), host));
    assert!(origin_allowed(Some("http://[::1]:3000"), host));
    assert!(!origin_allowed(Some("https://example.com"), host));
    assert!(!origin_allowed(
        Some("http://example.com:3000"),
        Some("example.com:3000")
    ));
    assert!(!origin_allowed(Some("null"), host));
}

#[test]
fn each_just_interval_maps_to_its_own_lattice_point() {
    for (p, q) in [
        (1, 1),
        (16, 15),
        (9, 8),
        (6, 5),
        (5, 4),
        (4, 3),
        (45, 32),
        (3, 2),
        (8, 5),
        (5, 3),
        (9, 5),
        (15, 8),
        (2, 1),
    ] {
        let ratio = f64::from(p) / f64::from(q);
        let point = constraint_mux::consonance::ratio_to_lattice(ratio);
        assert!(
            (point.ratio() - ratio).abs() < 1e-12,
            "{p}/{q} gave {}",
            point.ratio()
        );
    }
}

#[tokio::test]
async fn a_dashboard_client_that_falls_behind_stays_connected() {
    use constraint_mux::{dashboard::build_router, multiplexer::Multiplexer};
    use futures_util::StreamExt;
    use std::{sync::Arc, time::Duration};

    let mux = Arc::new(Multiplexer::new("t".into(), None, 115200));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/ws", listener.local_addr().unwrap());
    let app = build_router(mux.clone(), "t".into());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let (mut client, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    // The server has subscribed once the client count goes up.
    while mux.client_count() == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    // Nothing yields here, so the server cannot keep up with these.
    for _ in 0..1000 {
        mux.process_serial_data(b"x\n");
    }
    mux.process_serial_data(b"last\n");
    // base64 of "last\n"
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let message = client.next().await.expect("closed").expect("closed");
            if message.to_text().unwrap().contains("bGFzdAo=") {
                break;
            }
        }
    })
    .await
    .expect("no output after falling behind");
}
