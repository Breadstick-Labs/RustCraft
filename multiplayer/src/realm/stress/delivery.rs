//! Compare complete views with byte deltas against the preceding ordered
//! view. Keep all traffic in memory and print aggregate measurements only.
use super::*;
use crate::wire::{Frame, Scene, compact};
use lz4_flex::block;

#[derive(Default)]
struct Sample {
    bytes: usize,
    encode: Duration,
    decode: Duration,
}

fn views(scenario: Scenario) -> Result<Vec<Vec<u8>>> {
    let temp = tempfile::tempdir()?;
    let mut realm = open_trial(temp.path())?;
    let id = [1; 32];
    let (_, mut baseline) = realm.join(id, "Builder".into(), 2)?;
    let guest = [2; 32];
    realm.join(guest, "Guest".into(), 2)?;
    realm.install(Build::prepare(scenario, 1, 120));
    let mut frames = Vec::new();
    let mut build = Duration::ZERO;
    let mut encode = Duration::ZERO;
    let mut decode = Duration::ZERO;
    let mut actors = 0;
    let mut web = Sample::default();
    for n in 0..120 {
        if n == 50 {
            realm.leave(&guest);
        } else if n == 60 {
            realm.join(guest, "Guest".into(), 2)?;
        }
        // Refresh every per-connection cache at once, as on reconnect.
        if n == 80 {
            baseline = Baseline::default();
        }
        let start = Instant::now();
        realm.step();
        realm.record_tick([start; 3], start, None);
        let now = Instant::now();
        let frame = realm.frame(&id, &mut baseline)?;
        build += now.elapsed();
        actors = actors.max(frame.entities.len());
        let now = Instant::now();
        let bytes = postcard::to_allocvec(&frame.scene())?;
        encode += now.elapsed();
        let now = Instant::now();
        let (scene, tail) = postcard::take_from_bytes::<Scene>(&bytes)?;
        let received = Frame::from_scene(scene).expect("valid view");
        decode += now.elapsed();
        assert!(tail.is_empty());
        assert_eq!(frame.tick, received.tick);
        assert_eq!(frame.peers.len(), received.peers.len());
        assert_eq!(frame.entities.len(), received.entities.len());
        let now = Instant::now();
        let packet = frame.web_packet()?;
        web.encode += now.elapsed();
        web.bytes += packet.len();
        let now = Instant::now();
        let wire = Frame::from_web_packet(&packet)?;
        web.decode += now.elapsed();
        assert_eq!(wire.tick, frame.tick);
        assert_eq!(wire.entities.len(), frame.entities.len());
        assert_eq!(wire.peers.len(), frame.peers.len());
        frames.push(bytes);
    }
    println!(
        "{scenario:?} views={} peak_actors={actors} raw_bytes={} build_us={} encode_us={} decode_us={}",
        frames.len(),
        frames.iter().map(Vec::len).sum::<usize>(),
        build.as_micros(),
        encode.as_micros(),
        decode.as_micros()
    );
    println!(
        "{scenario:?} websocket_bytes={} encode_us={} decode_us={}",
        web.bytes,
        web.encode.as_micros(),
        web.decode.as_micros()
    );
    Ok(frames)
}

#[test]
#[ignore = "local CPU and wire measurements on a disposable two-player world"]
fn compare_recipient_snapshots_with_deltas() -> Result<()> {
    for scenario in [Scenario::Control, Scenario::Mixed] {
        let views = views(scenario)?;
        for delta in [false, true] {
            let mut sample = Sample::default();
            for (n, view) in views.iter().enumerate() {
                // At most one second between forced refreshes. Frames
                // after a baseline loss start with no dictionary.
                let previous = (delta && n % 20 != 0).then(|| &views[n - 1]);
                let now = Instant::now();
                let packed = match previous {
                    Some(prev) => Some(block::compress_prepend_size_with_dict(view, prev)),
                    None => compact::pack(view),
                };
                sample.encode += now.elapsed();
                let Some(data) = packed else {
                    sample.bytes += view.len();
                    continue;
                };
                sample.bytes += data.len();
                let now = Instant::now();
                let decoded = match previous {
                    Some(prev) => block::decompress_size_prepended_with_dict(&data, prev)?,
                    None => compact::expand(&data, crate::MAX_FRAME)?,
                };
                sample.decode += now.elapsed();
                // This compares the complete ordered payload, including all
                // owner events, removals, edits and skin cache references.
                assert_eq!(decoded.len(), view.len());
                assert!(decoded == *view);
            }
            println!(
                "{scenario:?} delta={delta} bytes={} pack_us={} expand_us={}",
                sample.bytes,
                sample.encode.as_micros(),
                sample.decode.as_micros()
            );
        }
    }
    Ok(())
}
