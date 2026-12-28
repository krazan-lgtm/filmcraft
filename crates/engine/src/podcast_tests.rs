use serde_json::json;

use super::*;
use crate::essential_sound_tests::{Rng, add, clip_out, db, item, lufs, rms, secs, session_with, speech};

/// Speech for the first two seconds of every four, over a steady hiss.
fn noisy(seconds: f64) -> Vec<f32> {
    let mut rng = Rng(7);
    let hiss: Vec<f32> = speech(seconds, 0.0, |_| false).iter().map(|_| rng.next() * 0.01).collect();
    add(&speech(seconds, 0.12, |t| t % 4.0 < 2.0), &hiss)
}

#[test]
fn a_preset_quiets_the_room_and_reaches_the_loudness_asked_for() {
    let (mut s, clips) = session_with(&[(noisy(12.0), 0.0)]);
    let clip = clips[0];
    let gap = |x: &[Vec<f32>; 2]| db(rms(&x[0][secs(6.5, 7.5)])) - db(rms(&x[0][secs(4.5, 5.5)]));
    let before = clip_out(&s, clip);
    s.execute("podcast.apply", json!({"preset": "noisyRoom", "clips": [clip.0], "target": -20.0})).unwrap();
    let after = clip_out(&s, clip);
    assert!(gap(&after) < gap(&before) - 6.0, "the pauses are quieter against the voice: {} then {}", gap(&before), gap(&after));
    assert!((lufs(&after) + 20.0).abs() < 1.0, "loudness {}", lufs(&after));
    let peak = after.iter().flatten().fold(0.0f32, |peak, v| peak.max(v.abs()));
    assert!(peak < 1.0, "the gain does not clip: {peak}");
}

#[test]
fn every_preset_is_worn_swapped_compared_and_removed_with_undo() {
    let (mut s, clips) = session_with(&[(noisy(3.0), 0.0)]);
    let clip = clips[0];
    let plain = item(&s, clip);
    for preset in &PRESETS {
        s.execute("podcast.apply", json!({"preset": preset.id, "strength": 60, "clips": [clip.0]})).unwrap();
        let w = worn(&item(&s, clip)).unwrap();
        assert_eq!((w.preset.id, w.strength, w.on), (preset.id, 60.0, true));
        assert!(item(&s, clip).effects.iter().any(|e| e.essential));
    }
    let dressed = item(&s, clip);
    s.execute("podcast.compare", json!({"on": false, "clips": [clip.0]})).unwrap();
    let off = item(&s, clip);
    assert!(!worn(&off).unwrap().on && off.effects.iter().filter(|e| e.essential).all(|e| !e.enabled));
    s.execute("podcast.compare", json!({"on": true, "clips": [clip.0]})).unwrap();
    assert_eq!(item(&s, clip), dressed);
    s.execute("podcast.remove", json!({"clips": [clip.0]})).unwrap();
    assert_eq!(item(&s, clip), plain, "nothing of it stays, its gain included");
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(item(&s, clip), dressed);
    // changed by hand, it is the user's own setting, which Remove must not take away
    s.execute("essentialSound.set", json!({"clips": [clip.0], "key": "repair.noise.amount", "value": 9.0})).unwrap();
    assert!(worn(&item(&s, clip)).is_none());
    assert!(s.execute("podcast.remove", json!({"clips": [clip.0]})).is_err());
}

#[test]
fn strength_scales_the_treatment_and_a_silent_clip_gets_no_gain() {
    let (mut s, clips) = session_with(&[(noisy(3.0), 0.0), (vec![0.0; 96_000], 0.0)]);
    let amount = |s: &Session| item(s, clips[0]).essential.unwrap().repair.noise.amount;
    s.execute("podcast.apply", json!({"preset": "studio", "strength": 50, "clips": [clips[0].0]})).unwrap();
    let half = amount(&s);
    s.execute("podcast.apply", json!({"preset": "studio", "strength": 9999, "clips": [clips[0].0]})).unwrap();
    assert!(half < amount(&s) && amount(&s) <= 10.0);
    let r = s.execute("podcast.apply", json!({"preset": "studio", "clips": [clips[1].0]})).unwrap();
    assert_eq!(r["clips"][0]["silent"], json!(true));
    assert!(item(&s, clips[1]).gain_db.abs() < 1e-9);
}

#[test]
fn with_nothing_selected_music_and_locked_tracks_are_left_alone() {
    let (mut s, clips) = session_with(&[(noisy(3.0), 0.0), (noisy(3.0), 0.0)]);
    assert_eq!(targets(&s, &Value::Null), [clips[0]]);
    s.execute("essentialSound.setType", json!({"clips": [clips[0].0], "type": "music"})).unwrap();
    assert_eq!(targets(&s, &Value::Null), [clips[1]]);
    s.execute("podcast.apply", json!({"preset": "studio"})).unwrap();
    assert!(worn(&item(&s, clips[0])).is_none() && worn(&item(&s, clips[1])).is_some());
}
