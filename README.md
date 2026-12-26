# constraint-mux

Async serial port multiplexer with real-time consonance analysis — fan out serial data to multiple clients with live harmonic lattice scoring (read-only) and a WebSocket dashboard.

## What This Gives You

- **Serial → WebSocket fan-out** — one serial port, many clients (a client that falls behind misses messages)
- **Live consonance scoring** — harmonic lattice (2^a × 3^b × 5^c) score for each pair of successive notes
- **HTTP dashboard** — events and heatmap at `localhost:3000`
- **Demo mode** — test without hardware using simulated musical data
- **Read-only** — client input is answered with an error and never written to the port
- **This machine by default** — browser pages from other sites are refused

## Install

```bash
cargo install constraint-mux
```

## Usage

```bash
constraint-mux start /dev/ttyUSB0 --baud 115200 --alias synth-1
constraint-mux demo      # no hardware needed
```

This starts a WebSocket server on `127.0.0.1:8080` and a dashboard on `127.0.0.1:3000`. Change them with `--ws-addr` and `--dashboard-addr`. There is no password: think before listening beyond this machine.

## What it reads

- Lines: `F:<hz>` or `NOTE:<name>:<hz>`
- MIDI note-on with velocity above 0 (no running status; recognised between lines)
- Framed `ConsonanceMessage`: `[u32 length = 24][bincode: timestamp_ns u64, frequency f64, lattice i8 i8 i8, consonance f32, voice_id u8]`

## As a Library

```rust
use constraint_mux::consonance::{consonance_score, LatticePoint};
use constraint_mux::multiplexer::Multiplexer;

let mux = Multiplexer::new("synth-1".into(), None, 115200);
let mut rx = mux.subscribe_consonance();
mux.process_serial_data(b"F:440\n");
let msg = rx.try_recv().unwrap();
println!("Voice {} @ {:.1} Hz, consonance={:.3}", msg.voice_id, msg.frequency, msg.consonance);

let fifth = LatticePoint::new(-1, 1, 0); // 3/2
let third = LatticePoint::new(-2, 0, 1); // 5/4
assert!(fifth.distance(&third) > 0.0);   // lower = closer
assert_eq!(consonance_score(880.0, 440.0), 1.0);
```

## How It Fits

The **hardware bridge** in the constraint theory ecosystem:

- [constraint-audio](https://github.com/SuperInstance/constraint-audio) — Rust audio DSP with lattice oscillators
- [constraint-theory-core](https://github.com/SuperInstance/constraint-theory-core) — the constraint math
- [flux-tensor-midi](https://github.com/SuperInstance/flux-tensor-midi) — 4D MIDI tensor representation

## License

MIT

## Documentation

📚 [OpenConstruct Docs](https://github.com/SuperInstance/openconstruct-docs)
