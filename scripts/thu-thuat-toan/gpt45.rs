// SPDX-License-Identifier: AGPL-3.0-or-later
// Copied as it is from Vanphongcpu/HBHstuido-GPT, 283bd1ca0de9, to be held
// against the others. The app does not use it.
//! Timed storyboard allocator. No UI, network, model or media dependencies.
//! The offline replay compiles this exact module.
use std::collections::HashMap;

pub type Occupied = HashMap<String, Vec<(f64, f64)>>;

#[derive(Clone, Debug)]
pub struct Clip {
    pub source: String,
    pub start: f64,
    /// Physical or inspected end. Never extend an inspected range.
    pub end: f64,
    pub score: i32,
    pub timed: bool,
    pub photo: bool,
    pub solo: bool,
}

pub struct Need {
    pub seconds: f64,
    pub priority: i32,
    pub max_uses: usize,
    pub options: Vec<Clip>,
}

#[derive(Clone, Default)]
struct Path {
    // The first two components preserve speakers and dated evidence.
    value: [i64; 4],
    picks: Vec<Vec<usize>>,
    ranges: Vec<(usize, usize, f64)>,
    photos: f64,
}

fn clear(a: f64, b: f64, x: f64, y: f64) -> bool {
    b <= x + 0.000001 || y <= a + 0.000001
}

fn available(needs: &[Need], used: &Occupied, path: &Path, n: usize, index: usize, d: f64) -> bool {
    let need = &needs[n];
    let c = &need.options[index];
    let end = c.start + d;
    let mut count = 0;
    for &(x, y) in used.get(&c.source).into_iter().flatten() {
        count += 1;
        if c.photo || !clear(c.start, end, x, y) {
            return false;
        }
    }
    for &(m, i, len) in &path.ranges {
        let old = &needs[m].options[i];
        if old.source != c.source {
            continue;
        }
        count += 1;
        if c.photo || !clear(c.start, end, old.start, old.start + len) {
            return false;
        }
    }
    count < need.max_uses
}

fn best(paths: &mut Vec<Path>, keep: usize) {
    paths.sort_by_key(|p| std::cmp::Reverse(p.value));
    paths.truncate(keep);
}

/// At most five competing plans. An incomplete layout is a gap, never a
/// license to pad the tail with text or stretch the remaining photograph.
pub fn assign(needs: &[Need], used: &Occupied, budget: f64, vetted_only: bool) -> Vec<Vec<usize>> {
    let mut order: Vec<_> = (0..needs.len()).collect();
    order.sort_by_key(|&i| {
        (
            std::cmp::Reverse(needs[i].priority),
            needs[i].options.len(),
            i,
        )
    });
    let mut beam = vec![Path {
        picks: vec![vec![]; needs.len()],
        ..Path::default()
    }];
    for n in order {
        let need = &needs[n];
        let total = need.seconds;
        if total <= 0.0 || !total.is_finite() || need.options.is_empty() {
            continue;
        }
        let mut next = beam.clone();
        let max = (total / 7.0).ceil().clamp(1.0, 6.0) as usize;
        for slots in 1..=max.min(need.options.len()).max(1) {
            let d = total / slots as f64;
            if slots > 1 && d < 4.5 {
                continue;
            }
            let mut ranked: Vec<_> = need
                .options
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    c.start >= 0.0
                        && c.end >= c.start + d - 0.000001
                        && !c.source.is_empty()
                        && c.score >= 0
                        && (!c.photo || d <= 10.0)
                        && (!c.solo || slots == 1)
                        && (!vetted_only || (c.timed && !c.photo && c.score >= 74))
                        && (d <= 16.0 || c.timed || (c.score >= 78 && slots == 1 && d <= 40.0))
                })
                .map(|(i, c)| {
                    let quality = c.score + if c.timed { 5 } else { 0 }
                        - if c.photo && total > 10.0 { 14 } else { 0 }
                        - if d > 16.0 && !c.timed { 12 } else { 0 };
                    (quality, i)
                })
                .collect();
            if ranked.len() < slots {
                continue;
            }
            ranked.sort_by_key(|&(q, i)| (std::cmp::Reverse(q), i));
            for base in &beam {
                let mut partial = vec![base.clone()];
                for _ in 0..slots {
                    let mut expanded = Vec::new();
                    for path in &partial {
                        let mut distinct: Vec<&Clip> = vec![];
                        for &(q, i) in &ranked {
                            let c = &need.options[i];
                            // Avoid spending every beam position on permutations of one set.
                            if let Some(&prev) = path.picks[n].last() {
                                let previous = &need.options[prev];
                                if previous.source == c.source && previous.start > c.start {
                                    continue;
                                }
                            }
                            if c.photo && path.photos + d > budget + 0.001 {
                                continue;
                            }
                            if !available(needs, used, path, n, i, d) {
                                continue;
                            }
                            if distinct.iter().any(|p| {
                                p.source == c.source && (p.start - c.start).abs() < d * 0.5
                            }) {
                                continue;
                            }
                            distinct.push(c);
                            let mut trial = path.clone();
                            trial.ranges.push((n, i, d));
                            trial.picks[n].push(i);
                            if c.photo {
                                trial.photos += d;
                            }
                            let reused = used.contains_key(&c.source)
                                || path
                                    .ranges
                                    .iter()
                                    .any(|&(m, j, _)| needs[m].options[j].source == c.source);
                            let bonus = if reused && !c.photo { 3 } else { 0 };
                            trial.value[3] += ((q + bonus) as f64 * d * 10.0).round() as i64;
                            expanded.push(trial);
                            if distinct.len() == 3 {
                                break;
                            }
                        }
                    }
                    best(&mut expanded, 5);
                    partial = expanded;
                    if partial.is_empty() {
                        break;
                    }
                }
                for mut trial in partial {
                    let ms = (total * 1000.0).round() as i64;
                    if need.priority >= 1000 {
                        trial.value[0] += 1;
                    }
                    if need.priority > 0 {
                        trial.value[1] += 1;
                    }
                    trial.value[2] += ms;
                    trial.value[3] -= 120 * (slots - 1) as i64;
                    // Preserve relevance order across sources; same-source picks run forward.
                    next.push(trial);
                }
            }
        }
        best(&mut next, 5);
        beam = next;
    }
    beam.remove(0).picks
}

#[cfg(test)]
mod tests {
    use super::*;
    fn clip(id: &str, start: f64, end: f64, score: i32) -> Clip {
        Clip {
            source: id.into(),
            start,
            end,
            score,
            timed: true,
            photo: false,
            solo: false,
        }
    }
    fn need(seconds: f64, options: Vec<Clip>) -> Need {
        Need {
            seconds,
            options,
            max_uses: 20,
            priority: 0,
        }
    }
    #[test]
    fn duplicate_ranges_cannot_cover_a_story() {
        let a = clip("one", 0., 12., 95);
        let group = [need(35., vec![a.clone(), a.clone(), a])];
        assert!(assign(&group, &Occupied::new(), 0., true)[0].is_empty());
        let long = need(35., vec![clip("one", 1., 37., 94)]);
        assert_eq!(assign(&[long], &Occupied::new(), 0., true)[0], [0]);
    }
    #[test]
    fn touching_intervals_are_legal_but_overlap_is_not() {
        for (start, expected) in [(10., 2), (9.5, 1)] {
            let group = [
                need(10., vec![clip("one", 0., 10., 80)]),
                need(10., vec![clip("one", start, 20., 90)]),
            ];
            assert_eq!(
                assign(&group, &Occupied::new(), 0., true)
                    .iter()
                    .flatten()
                    .count(),
                expected
            );
        }
    }
    #[test]
    fn scarce_speaker_and_counterfactual() {
        let a = clip("podium", 0., 14., 98);
        let mut talk = need(12., vec![a.clone()]);
        talk.priority = 1300;
        let intro = need(8., vec![a, clip("room", 0., 15., 80)]);
        assert_eq!(
            assign(&[intro, talk], &Occupied::new(), 0., false),
            [vec![1], vec![0]]
        );
    }
    #[test]
    fn replans_with_two_angles_or_declares_gap() {
        let a = clip("podium", 0., 12., 98);
        let b = clip("podium", 12., 24., 90);
        let mut photo = clip("still", 0., 45., 100);
        photo.photo = true;
        for d in [10.0, 10.01, 40.7] {
            assert_eq!(
                !assign(
                    &[need(d, vec![photo.clone()])],
                    &Occupied::new(),
                    50.,
                    false
                )[0]
                .is_empty(),
                d <= 10.
            );
        }
        let mut second = photo.clone();
        second.source = "other".to_string();
        assert_eq!(
            assign(
                &[need(10.01, vec![photo.clone(), second])],
                &Occupied::new(),
                12.,
                false
            )[0]
            .len(),
            2
        );
        assert_eq!(
            assign(&[need(24., vec![a, b, photo])], &Occupied::new(), 0., false)[0],
            [0, 1]
        );
    }

    #[test]
    fn previews_are_not_evidence_for_stopping() {
        let mut preview = clip("a", 0., 45., 98);
        preview.timed = false;
        let needs = [need(32., vec![preview])];
        assert!(assign(&needs, &Occupied::new(), 0., true)[0].is_empty());
        assert_eq!(assign(&needs, &Occupied::new(), 0., false)[0], [0]);
    }

    #[test]
    fn respects_existing_ranges_and_photo_budget() {
        let mut still = clip("p", 0., 10., 99);
        still.photo = true;
        let held = Occupied::from([("a".into(), vec![(7., 10.)])]);
        let needs = [need(8., vec![clip("a", 0., 10., 95), still])];
        assert!(assign(&needs, &held, 7., false)[0].is_empty());
        assert_eq!(assign(&needs, &held, 8., false)[0], [1]);
    }
}
