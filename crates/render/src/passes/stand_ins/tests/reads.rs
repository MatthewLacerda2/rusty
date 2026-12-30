//! The files' reads: off the frame in a window, and what a bad file costs.

use super::super::object::fits;
use super::super::read::Reads;
use super::*;
use rusty_test_support::logs;

fn street(n: usize) -> Vec<Block> {
    let at = |i| Vec3::new(i as f32 * 0.01, 0.0, -20.0);
    (0..n).map(|i| block(at(i))).collect()
}

#[test]
fn gpu_a_window_s_stand_ins_come_a_few_a_frame() {
    let Some(mut r) = renderer() else { return };
    r.stand_ins.read_in_line(false);
    let town = Town::new(&street(20));
    let mut most = 0;
    let mut frames = 0;
    let mut last = 0;
    while last < 20 {
        let now = shot(&mut r, &town.scene, &eye()).1;
        assert!(now.stand_ins >= last, "one read stays");
        most = most.max(now.stand_ins - last);
        last = now.stand_ins;
        frames += 1;
        assert!(frames < 1000, "{last} of 20 came");
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(most <= 8, "a few a frame, not the whole street: {most}");
}

#[test]
fn gpu_a_file_still_being_read_is_no_stand_in_yet() {
    let Some(mut r) = renderer() else { return };
    r.stand_ins.read_in_line(false);
    let town = Town::new(&street(2));
    drawn(&mut r, &town.scene);
    // A disk that has answered nothing.
    let (disk, inbox) = std::sync::mpsc::sync_channel(2);
    let world = r.stand_ins.world.as_mut().expect("open");
    world.reads = Reads::Thread(inbox);
    world.objects = vec![None, None];
    assert_eq!(drawn(&mut r, &town.scene), 0);
    disk.send((1, Ok(stand_in(block(AHEAD)))))
        .expect("waited for");
    assert_eq!(drawn(&mut r, &town.scene), 1);
}

#[test]
fn gpu_a_world_closed_while_its_files_are_read_ends_the_reads() {
    let Some(mut r) = renderer() else { return };
    r.stand_ins.read_in_line(false);
    let mut town = Town::new(&street(20));
    drawn(&mut r, &town.scene);
    Streaming::close(&mut town.scene).expect("closed");
    assert_eq!(drawn(&mut r, &town.scene), 0);
    town.open();
    let all = (0..1000).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(1));
        drawn(&mut r, &town.scene) == 20
    });
    assert!(all, "the next opening reads them all");
}

#[test]
fn gpu_a_refused_file_is_one_warning_and_the_others_draw() {
    let Some(mut r) = renderer() else { return };
    let blocks = street(3);
    let broken = |name: &str, dir: &std::path::Path| {
        let file = dir.join(name);
        let bytes = std::fs::read(&file).expect("a stand-in");
        std::fs::write(&file, &bytes[..bytes.len() / 2]).expect("cut short");
    };
    let town = Town::spoilt(dark(), &blocks, |dir| broken("1.scene.hlod", dir));
    let said = logs::during(|| {
        for _ in 0..3 {
            assert_eq!(drawn(&mut r, &town.scene), 2);
        }
    });
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("1.scene.hlod"), "{said:?}");
}

#[test]
fn a_stand_in_past_the_gpu_s_limits_is_refused() {
    let whole = stand_in(block(AHEAD));
    let limits = wgpu::Limits::default();
    assert_eq!(fits(&limits, &whole), Ok(()));
    let small = wgpu::Limits {
        max_buffer_size: 24 * 32 - 1,
        ..limits.clone()
    };
    assert!(fits(&small, &whole).is_err_and(|why| why.contains("768")));
    let narrow = wgpu::Limits {
        max_texture_dimension_2d: 2,
        ..limits
    };
    assert!(fits(&narrow, &whole).is_err_and(|why| why.contains("4²")));
}
