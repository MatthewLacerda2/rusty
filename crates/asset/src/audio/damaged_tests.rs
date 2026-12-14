//! A clip with damaged packets: a run plays what decodes and warns; the import keeps the MP3.

use super::*;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/audio/fixtures/loop.mp3");
/// The fixture's frames: MPEG-1 Layer III, 64 kbps, 44.1 kHz, mono, no CRC.
const FRAME_SAMPLES: usize = 1152;

/// Where each MPEG audio frame of `bytes` starts, walking frame lengths from the first sync.
fn frames(bytes: &[u8]) -> Vec<usize> {
    let mut at = bytes
        .windows(2)
        .position(|w| w == [0xFF, 0xFB])
        .expect("an MPEG-1 Layer III sync");
    let mut starts = Vec::new();
    while at + 4 <= bytes.len() && bytes[at] == 0xFF && bytes[at + 1] == 0xFB {
        starts.push(at);
        let padding = usize::from(bytes[at + 2] >> 1 & 1);
        at += 144 * 64_000 / 44_100 + padding;
    }
    starts
}

/// Frame `k`'s granule 0 says `big_values` = 511, over the 288 a granule holds: the
/// decoder refuses that packet with a `DecodeError`.
fn damage(bytes: &mut [u8], k: usize) {
    let side_info = frames(bytes)[k] + 4;
    bytes[side_info + 3] = 0xFF;
    bytes[side_info + 4] = 0xFF;
}

/// `bytes` written as `<name>` in a fresh folder of its own.
fn written(folder: &str, name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let dir = rusty_test_support::temp::dir().join(folder);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(name), bytes).unwrap();
    dir.join(name)
}

fn broken() -> Vec<u8> {
    let mut bytes = std::fs::read(FIXTURE).unwrap();
    damage(&mut bytes, 8);
    bytes
}

#[test]
fn a_damaged_packet_is_left_out_with_a_warning_and_the_rest_decodes() {
    let whole = decode_file(FIXTURE).unwrap();
    let path = written("rusty_audio_damaged_run", "broken.mp3", &broken());
    let mut audio = None;
    let said = rusty_test_support::logs::during(|| {
        audio = Some(decode_file(path.to_str().unwrap()).expect("the rest decodes"));
    });
    let audio = audio.unwrap();
    // Symphonia warns too (the frames after it miss their bit reservoir): keep ours.
    let said: Vec<_> = said.iter().filter(|s| s.starts_with("[Asset]")).collect();
    assert_eq!(
        audio.frames(),
        whole.frames() - FRAME_SAMPLES,
        "one frame left out"
    );
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("broken.mp3: the file is damaged: 1 packet"),
        "{said:?}"
    );
}

#[test]
fn a_clip_where_nothing_decodes_is_still_an_error() {
    let mut bytes = std::fs::read(FIXTURE).unwrap();
    for k in 0..frames(&bytes).len() {
        damage(&mut bytes, k);
    }
    let path = written("rusty_audio_ruined", "ruined.mp3", &bytes);
    let error = decode_file(path.to_str().unwrap()).unwrap_err();
    assert!(error.starts_with("no packet decodes"), "{error}");
}

#[test]
fn the_import_keeps_a_damaged_mp3_and_says_why() {
    let mp3 = written("rusty_audio_damaged_import", "broken.mp3", &broken());
    let report = refresh(mp3.parent().unwrap());
    assert!(report.converted.is_empty(), "{report:?}");
    let [(kept, why)] = report.skipped.as_slice() else {
        panic!("{report:?}")
    };
    assert_eq!(kept, &mp3);
    assert!(
        why.starts_with("damaged: 1 packet(s) do not decode"),
        "{why}"
    );
    assert!(mp3.exists() && !mp3.with_extension("wav").exists());
}
