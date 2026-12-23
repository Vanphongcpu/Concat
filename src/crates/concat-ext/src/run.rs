// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! An extension run: over a copy of the project, on a thread of its own,
//! for so long and no longer. What comes out is the edits it made, for the
//! caller to make on the project as one step.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::panic::AssertUnwindSafe;
use std::rc::Rc;
use std::time::{Duration, Instant};

use concat_api::Command;
use concat_api::wire::{Cover, to_doc};
use concat_doc::Document;
use concat_doc::commands::{self, Command as Edit};
use concat_doc::model::{Content, Item, MediaKind, Model, Take};
use concat_effects::Catalogue;
use concat_effects::manifest::Kind;
use rhai::{Array, Dynamic, Engine, EvalAltResult, INT, Map, Scope};

use crate::file::{Answers, Head, Value};

/// How long one may take.
const LONGEST: Duration = Duration::from_secs(20);
/// How many steps of the script: a loop that never ends reaches it within
/// some seconds.
const STEPS: u64 = 200_000_000;
/// How many edits in one run.
const EDITS: usize = 20_000;

/// What an extension is shown: the project, and what of the window's it
/// may go by.
#[derive(Clone, Debug)]
pub struct Scene {
    /// The project.
    pub document: Document<Model>,
    /// The clips that are selected, by id.
    pub selected: HashSet<String>,
    /// The lanes that are locked, by id.
    pub locked: HashSet<String>,
    /// Where the playhead is, in seconds.
    pub playhead: f64,
    /// What the window calls the transitions, by id, where not as their
    /// packages do.
    pub names: HashMap<String, String>,
}

/// What a run came to.
#[derive(Clone, Debug, Default)]
pub struct Done {
    /// The edits, in order: made as one batch they give what the script
    /// saw at its end.
    pub edits: Vec<Edit>,
    /// What it had to say.
    pub said: Vec<String>,
}

/// Why a run came to nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failed {
    /// The script says so itself, to the user.
    Said(String),
    /// It went on too long, or took too much.
    Endless,
    /// It is wrong somewhere: what and where.
    Fault(String),
}

/// Whether a script reads, short of running it.
pub fn check(script: &str) -> Result<(), String> {
    guarded(|| {
        (engine().compile(script))
            .map(drop)
            .map_err(|error| error.to_string())
    })
    .unwrap_or_else(|| Err("the script could not be read".to_owned()))
}

/// `work` on a thread with room for a deep script, and nothing of its
/// panics let out.
fn guarded<T: Send>(work: impl FnOnce() -> T + Send) -> Option<T> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("extension".into())
            .stack_size(16 << 20)
            .spawn_scoped(scope, || {
                std::panic::catch_unwind(AssertUnwindSafe(work)).ok()
            })
            .ok()?
            .join()
            .ok()?
    })
}

/// The language, with what would reach past the project shut and every
/// size held.
fn engine() -> Engine {
    let mut engine = Engine::new();
    engine
        .set_max_operations(STEPS)
        .set_max_call_levels(48)
        .set_max_expr_depths(64, 32)
        .set_max_variables(2_000)
        .set_max_functions(500)
        .set_max_string_size(1 << 20)
        .set_max_array_size(200_000)
        .set_max_map_size(5_000)
        .disable_symbol("eval");
    engine.on_print(|_| {}).on_debug(|_, _, _| {});
    // The clock is only looked at between steps: none may last.
    engine.register_fn("sleep", |_: INT| {});
    engine.register_fn("sleep", |_: f64| {});
    engine
}

type Fallible<T> = Result<T, Box<EvalAltResult>>;

/// The project as the script has made it so far.
struct Bench {
    scene: Scene,
    edits: Vec<Edit>,
    said: Vec<String>,
}

/// Runs an extension over `scene` with these answers. Nothing of `scene`
/// is changed: the edits are the caller's to make.
pub fn run(head: &Head, script: &str, answers: &Answers, scene: &Scene) -> Result<Done, Failed> {
    guarded(|| inside(head, script, answers, scene))
        .unwrap_or_else(|| Err(Failed::Fault("the script broke off".to_owned())))
}

fn inside(head: &Head, script: &str, answers: &Answers, scene: &Scene) -> Result<Done, Failed> {
    let bench = Rc::new(RefCell::new(Bench {
        scene: scene.clone(),
        edits: Vec::new(),
        said: Vec::new(),
    }));
    let mut engine = engine();
    let begun = Instant::now();
    engine.on_progress(move |step| {
        // The clock is asked now and then: it costs more than a step does.
        (step % 512 == 0 && begun.elapsed() > LONGEST).then(|| Dynamic::from("time"))
    });
    give(&mut engine, &bench, head, answers, begun);
    let ended = engine.run_with_scope(&mut Scope::new(), script);
    drop(engine);
    if let Err(error) = ended {
        return Err(failure(*error));
    }
    let bench = Rc::try_unwrap(bench)
        .map_err(|_| Failed::Fault("the script is still running".to_owned()))?
        .into_inner();
    // What the user gets is the batch, not the steps: the two agree, or
    // nothing is done.
    if !bench.edits.is_empty() {
        let batch = Edit::Batch {
            commands: bench.edits.clone(),
        };
        let made = commands::made(&scene.document, &batch)
            .map_err(|error| Failed::Fault(error.to_string()))?;
        if !made.0.same_content(&bench.scene.document) {
            return Err(Failed::Fault(
                "the edits do not come out the same as one step".to_owned(),
            ));
        }
    }
    Ok(Done {
        edits: bench.edits,
        said: bench.said,
    })
}

fn failure(error: EvalAltResult) -> Failed {
    match error {
        EvalAltResult::ErrorTerminated(..)
        | EvalAltResult::ErrorTooManyOperations(..)
        | EvalAltResult::ErrorDataTooLarge(..)
        | EvalAltResult::ErrorStackOverflow(..) => Failed::Endless,
        EvalAltResult::ErrorRuntime(said, _) if said.is_string() => {
            Failed::Said(said.into_string().unwrap_or_default())
        }
        EvalAltResult::ErrorInFunctionCall(_, _, inner, _) => failure(*inner),
        other => Failed::Fault(other.to_string()),
    }
}

/// Everything a script can call beyond the language itself.
fn give(
    engine: &mut Engine,
    bench: &Rc<RefCell<Bench>>,
    head: &Head,
    answers: &Answers,
    begun: Instant,
) {
    let with = |bench: &Rc<RefCell<Bench>>| Rc::clone(bench);

    let held = with(bench);
    engine.register_fn("clips", move || -> Array { clips(&held.borrow().scene) });
    let held = with(bench);
    engine.register_fn("tracks", move || -> Array { tracks(&held.borrow().scene) });
    let held = with(bench);
    engine.register_fn("playhead", move || held.borrow().scene.playhead);
    let held = with(bench);
    engine.register_fn("frame", move || -> f64 {
        let bench = held.borrow();
        let doc: &Model = &bench.scene.document;
        let rate = (doc.view.showing)
            .and_then(|id| doc.sequences.get(id))
            .map_or(concat_doc::Rate::FPS_30, |sequence| sequence.frame.rate);
        rate.den() as f64 / rate.num() as f64
    });
    let held = with(bench);
    engine.register_fn("transitions", move || -> Array {
        let names = &held.borrow().scene.names;
        (transitions().into_iter())
            .map(|(id, name)| {
                let name = names.get(&id).cloned().unwrap_or(name);
                let mut map = Map::new();
                map.insert("id".into(), id.into());
                map.insert("name".into(), name.into());
                map.into()
            })
            .collect()
    });

    let asked: HashMap<String, Dynamic> = (head.asks.iter())
        .map(|ask| {
            let value = match ask.answer(answers.get(&ask.name)) {
                Value::Switch(on) => on.into(),
                Value::Number(number) => number.into(),
                Value::Choice(key) => key.into(),
            };
            (ask.name.clone(), value)
        })
        .collect();
    engine.register_fn("answer", move |name: &str| -> Fallible<Dynamic> {
        (asked.get(name).cloned()).ok_or_else(|| wrong(format!("nothing is asked as {name:?}")))
    });

    let held = with(bench);
    engine.register_fn("say", move |text: &str| {
        let said = &mut held.borrow_mut().said;
        if said.len() < 20 {
            said.push(text.chars().take(400).collect());
        }
    });

    let held = with(bench);
    engine.register_fn("edit", move |command: Map| -> Fallible<Dynamic> {
        if begun.elapsed() > LONGEST {
            return Err(EvalAltResult::ErrorTerminated("time".into(), rhai::Position::NONE).into());
        }
        let command: Command = serde_json::to_value(Dynamic::from_map(command))
            .and_then(serde_json::from_value)
            .map_err(|error| wrong(format!("edit: {error}")))?;
        if !allowed(&command) {
            return Err(wrong(
                "edit: an extension may not bring files into the project".to_owned(),
            ));
        }
        let mut bench = held.borrow_mut();
        if bench.edits.len() >= EDITS {
            return Err(wrong(format!("edit: more than {EDITS} edits")));
        }
        let document = &bench.scene.document;
        let edit = to_doc(document, &command).map_err(|error| wrong(format!("edit: {error}")))?;
        let (after, applied) =
            commands::made(document, &edit).map_err(|error| wrong(format!("edit: {error}")))?;
        bench.scene.document = after;
        bench.edits.push(edit);
        let created = applied.created.map(|id| id.to_string());
        Ok(created.map_or(Dynamic::UNIT, Into::into))
    });
}

fn wrong(why: String) -> Box<EvalAltResult> {
    // A kind of its own, so it is not taken for the script's own words.
    EvalAltResult::ErrorSystem(why, "".into()).into()
}

/// The transitions there are, by id, in the order of their names.
pub fn transitions() -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Catalogue::builtin()
        .of_kind(Kind::Transition)
        .map(|package| {
            (
                package.id().to_owned(),
                package.manifest.effect.name.clone(),
            )
        })
        .collect();
    found.sort_by(|a, b| a.1.cmp(&b.1));
    found
}

/// Whether an extension may make this edit: every one that works on what
/// the project already has. Those that name a file of the machine are the
/// user's to make. Each command is named, so a new one is decided on.
fn allowed(command: &Command) -> bool {
    use Command as C;
    match command {
        C::Batch { commands } => commands.iter().all(allowed),
        C::AddMedia { .. }
        | C::FillSlot { .. }
        | C::ReplaceClipMedia { .. }
        | C::ConsolidateClips { .. }
        | C::AddFont { .. }
        | C::UpdateMediaPath { .. } => false,
        C::FreezeFrame { still, .. } => still.is_none(),
        C::SetCover { cover } => !matches!(cover, Some(Cover::Picture { .. })),
        C::RemoveMedia { .. }
        | C::SetMediaPlaceholder { .. }
        | C::AddClip { .. }
        | C::AddClipAtFirstFree { .. }
        | C::AddClipsInSequence { .. }
        | C::AddTextClip { .. }
        | C::AddShapeClip { .. }
        | C::PlaceCaptions { .. }
        | C::SetCaptionLook { .. }
        | C::AddLayerClip { .. }
        | C::AddTransitionClip { .. }
        | C::SetClipSpeedCurve { .. }
        | C::SetClipKey { .. }
        | C::ClearClipKey { .. }
        | C::ClearClipKeys { .. }
        | C::SetEffectKey { .. }
        | C::ClearEffectKey { .. }
        | C::ClearEffectKeys { .. }
        | C::SetMaskKey { .. }
        | C::ClearMaskKey { .. }
        | C::ClearMaskKeys { .. }
        | C::SetClipCutout { .. }
        | C::SetClipStabilize { .. }
        | C::SetClipVoice { .. }
        | C::AddCutoutStroke { .. }
        | C::MoveClips { .. }
        | C::MoveClipsToNewTrack { .. }
        | C::TrimClip { .. }
        | C::SplitClips { .. }
        | C::DuplicateClips { .. }
        | C::SetClipEnhanced { .. }
        | C::MergeClips { .. }
        | C::RemoveClips { .. }
        | C::UpdateClip { .. }
        | C::StyleTextRange { .. }
        | C::ClearTextStyles { .. }
        | C::SetClipSpeed { .. }
        | C::SetClipTransform { .. }
        | C::FrameClip { .. }
        | C::DetachAudio { .. }
        | C::ReattachAudio { .. }
        | C::AddTrack { .. }
        | C::RemoveTrack { .. }
        | C::SetTrackFlag { .. }
        | C::AddTimeline
        | C::RemoveTimeline { .. }
        | C::SetTimelineVideo { .. }
        | C::SetTimelineBackground { .. }
        | C::SetTimelineLinkage { .. }
        | C::RenameTimeline { .. }
        | C::SelectTimeline { .. }
        | C::MoveTimeline { .. }
        | C::RemoveFont { .. }
        | C::SetMediaColorRange { .. }
        | C::SetMediaBeats { .. } => true,
    }
}

fn kind(doc: &Model, item: &Item) -> &'static str {
    match &item.content {
        Content::Media(cut) => match doc.media.get(cut.media).map(|media| &media.kind) {
            Some(MediaKind::Video) if cut.take == Take::Sound => "audio",
            Some(MediaKind::Video) => "video",
            Some(MediaKind::Audio) => "audio",
            Some(MediaKind::Image) => "image",
            Some(MediaKind::Unknown(_)) | None => "other",
        },
        Content::Title(_) => "text",
        Content::Shape(_) => "shape",
        Content::Layer => "layer",
        Content::SoundLayer => "soundLayer",
        Content::Transition(_) => "transition",
        Content::Nest(_) | Content::Unknown { .. } => "other",
    }
}

/// The lanes of the timeline showing, the bottom one first.
fn tracks(scene: &Scene) -> Array {
    let doc: &Model = &scene.document;
    let Some(showing) = doc.view.showing else {
        return Array::new();
    };
    (doc.lanes.index().of(showing))
        .enumerate()
        .map(|(nth, (id, _))| {
            let name = id.to_string();
            let mut map = Map::new();
            if let Some(lane) = doc.lanes.get(id) {
                map.insert("visible".into(), lane.visible.into());
                map.insert("muted".into(), lane.muted.into());
                map.insert("captions".into(), lane.captions.is_some().into());
            }
            map.insert("index".into(), (nth as INT).into());
            map.insert("locked".into(), scene.locked.contains(&name).into());
            map.insert("id".into(), name.into());
            map.into()
        })
        .collect()
}

/// The clips of the timeline showing, lane by lane from the bottom, each
/// lane in time order. Of a file only its name is told.
fn clips(scene: &Scene) -> Array {
    let doc: &Model = &scene.document;
    let Some(showing) = doc.view.showing else {
        return Array::new();
    };
    let mut found = Array::new();
    for (lane, _) in doc.lanes.index().of(showing) {
        for (id, _, _) in doc.items.index().on_lane(lane) {
            let Some(item) = doc.items.get(id) else {
                continue;
            };
            let name = id.to_string();
            let start = item.start.display_seconds();
            let length = item.len.dur().display_seconds();
            let mut map = Map::new();
            map.insert("kind".into(), kind(doc, item).into());
            map.insert("track".into(), lane.to_string().into());
            map.insert("start".into(), start.into());
            map.insert(
                "end".into(),
                (item.start + item.len).display_seconds().into(),
            );
            map.insert("duration".into(), length.into());
            map.insert("name".into(), item.name.clone().into());
            map.insert("selected".into(), scene.selected.contains(&name).into());
            map.insert("cutIn".into(), item.cut_in.is_some().into());
            if let Content::Media(cut) = &item.content {
                map.insert("media".into(), cut.media.to_string().into());
            }
            if let Content::Title(title) = &item.content {
                map.insert("text".into(), title.content.clone().into());
            }
            map.insert("id".into(), name.into());
            found.push(map.into());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use concat_doc::model::{ItemId, LaneId, Media, Size};
    use concat_doc::{Tick, TickDur};

    use super::*;

    const AUTO: &str = include_str!("../extensions/auto-transitions.concatx");

    /// Clips of these lengths end to end on one lane, each of a file of its
    /// own unless `one`, with captions over them.
    fn scene(lengths: &[f64], one: bool) -> (Scene, LaneId) {
        let mut scene = Scene {
            document: Document::new(),
            selected: HashSet::new(),
            locked: HashSet::new(),
            playhead: 0.0,
            names: HashMap::new(),
        };
        let make = |scene: &mut Scene, edit: Edit| {
            let (after, applied) = commands::made(&scene.document, &edit).expect("is taken");
            scene.document = after;
            applied.created
        };
        make(&mut scene, Edit::AddTimeline);
        let doc: &Model = &scene.document;
        let lanes: Vec<LaneId> = (doc.lanes.index().of(doc.view.showing.expect("one shows")))
            .map(|(id, _)| id)
            .collect();
        let mut at = 0.0;
        let mut media = None;
        for (nth, length) in lengths.iter().enumerate() {
            if media.is_none() || !one {
                let file = Media {
                    path: format!("/media/{nth}.mp4"),
                    name: format!("{nth}.mp4"),
                    size: Size::new(1920, 1080),
                    kind: MediaKind::Video,
                    length: TickDur::from_display_seconds(60.0).and_then(TickDur::to_len),
                    has_sound: true,
                    ..Media::default()
                };
                let id = make(&mut scene, Edit::AddMedia { media: file });
                media = id.and_then(|id| id.typed());
            }
            make(
                &mut scene,
                Edit::LayClip {
                    media: media.expect("a file"),
                    lane: lanes[0],
                    start: Tick::from_display_seconds(at).expect("a time"),
                    len: TickDur::from_display_seconds(*length)
                        .and_then(TickDur::to_len)
                        .expect("a length"),
                },
            );
            at += length;
        }
        make(
            &mut scene,
            Edit::AddTextClip {
                start: Tick::ZERO,
                len: TickDur::from_display_seconds(at).and_then(TickDur::to_len),
                title: None,
                lane: Some(lanes[1]),
                above: false,
                offset_y: None,
            },
        );
        (scene, lanes[0])
    }

    fn head() -> Head {
        Head {
            id: "a".into(),
            name: "A".into(),
            version: "1".into(),
            about: String::new(),
            asks: Vec::new(),
        }
    }

    fn try_it(script: &str) -> Result<Done, Failed> {
        run(
            &head(),
            script,
            &Answers::new(),
            &scene(&[4.0, 4.0], false).0,
        )
    }

    fn auto(scene: &Scene, answers: &[(&str, Value)]) -> Result<Done, Failed> {
        let answers = (answers.iter())
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect();
        run(&Head::read(AUTO).expect("reads"), AUTO, &answers, scene)
    }

    /// The transitions of what `done` makes of `scene`: start, end, lane's
    /// place in the stack, package.
    fn laid(scene: &Scene, done: &Done) -> Vec<(f64, f64, usize, String)> {
        let batch = Edit::Batch {
            commands: done.edits.clone(),
        };
        let (after, _) = commands::made(&scene.document, &batch).expect("is taken");
        let doc: &Model = &after;
        let lanes: Vec<LaneId> = (doc.lanes.index().of(doc.view.showing.expect("one shows")))
            .map(|(id, _)| id)
            .collect();
        let mut found: Vec<_> = (doc.items.iter())
            .filter_map(|(_, item): (ItemId, _)| match &item.content {
                Content::Transition(effect) => Some((
                    item.start.display_seconds(),
                    (item.start + item.len).display_seconds(),
                    lanes.iter().position(|lane| *lane == item.lane)?,
                    effect.package.to_string(),
                )),
                _ => None,
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found
    }

    #[test]
    fn transitions_are_laid_over_every_cut_and_under_the_captions() {
        let (scene, _) = scene(&[4.0, 3.0, 5.0], false);
        let done = auto(&scene, &[]).expect("runs");
        let found = laid(&scene, &done);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!((found[0].0 - 3.75).abs() < 0.02 && (found[0].1 - 4.25).abs() < 0.02);
        assert!((found[1].0 - 6.75).abs() < 0.02);
        // On one lane, right over the pictures: the captions, a lane up,
        // are not wiped with them.
        assert!(found.iter().all(|one| one.2 == 1), "{found:?}");
        assert_eq!(done.said.len(), 1);

        // Again: the cuts have theirs.
        let batch = Edit::Batch {
            commands: done.edits,
        };
        let mut again = scene.clone();
        again.document = commands::made(&scene.document, &batch).expect("taken").0;
        assert!(auto(&again, &[]).expect("runs").edits.is_empty());
    }

    #[test]
    fn a_cut_within_one_recording_and_a_clip_too_short_are_minded() {
        let (cut, _) = scene(&[4.0, 4.0], true);
        assert!(auto(&cut, &[]).expect("runs").edits.is_empty());
        let all = [("same", Value::Switch(false))];
        assert_eq!(laid(&cut, &auto(&cut, &all).expect("runs")).len(), 1);

        // Never longer than half of a clip on each side.
        let (short, _) = scene(&[4.0, 0.4, 4.0], false);
        let long = [("seconds", Value::Number(2.0))];
        let found = laid(&short, &auto(&short, &long).expect("runs"));
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|one| one.1 - one.0 <= 0.41), "{found:?}");
        assert!(
            found[0].1 <= found[1].0 + 1e-6,
            "they do not run into each other"
        );
    }

    #[test]
    fn the_answers_are_followed() {
        let (mut scene, lane) = scene(&[4.0; 5], false);
        let kind = |id: &str| ("kind", Value::Choice(id.into()));
        let each = [kind("concat.push"), ("every", Value::Number(2.0))];
        let found = laid(&scene, &auto(&scene, &each).expect("runs"));
        assert_eq!(found.len(), 2);
        assert!(found.iter().all(|one| one.3 == "concat.push"));

        let turns = laid(&scene, &auto(&scene, &[kind("*")]).expect("runs"));
        assert_ne!(turns[0].3, turns[1].3, "a different one each time");

        let chosen = [("where", Value::Choice("selected".into()))];
        assert!(matches!(auto(&scene, &chosen), Err(Failed::Said(_))));
        let doc: &Model = &scene.document;
        scene.selected = (doc.items.index().on_lane(lane))
            .skip(1)
            .take(2)
            .map(|(id, _, _)| id.to_string())
            .collect();
        let found = laid(&scene, &auto(&scene, &chosen).expect("runs"));
        assert_eq!(found.len(), 1);
        assert!((found[0].0 - 7.75).abs() < 0.02);
    }

    #[test]
    fn a_script_that_goes_wrong_is_a_message() {
        for endless in [
            "loop {}",
            "let a = []; loop { a.push(a); }",
            "let s = \"x\"; loop { s += s; }",
            "fn f(n) { f(n + 1) } f(0)",
        ] {
            assert_eq!(try_it(endless).unwrap_err(), Failed::Endless, "{endless}");
        }
        assert_eq!(
            try_it("fn f() { throw \"chưa chọn gì\"; } f();").unwrap_err(),
            Failed::Said("chưa chọn gì".into())
        );
        for fault in [
            "let x = 1 / 0;",
            "nothing_here();",
            "answer(\"what\");",
            "edit(#{op: \"noSuch\"});",
            "edit(#{op: \"removeTrack\", trackId: \"zz\"});",
            "let a = [1]; a[9];",
        ] {
            assert!(matches!(try_it(fault), Err(Failed::Fault(_))), "{fault}");
        }
        assert!(check("let x = ;").is_err());
        assert!(check(AUTO).is_ok());
    }

    #[test]
    fn nothing_past_the_project_can_be_reached() {
        for script in [
            "import \"/etc/passwd\" as p;",
            "open_file(\"/etc/passwd\");",
            "eval(\"1\");",
        ] {
            assert!(
                try_it(script).is_err() || check(script).is_err(),
                "{script}"
            );
        }
        for command in [
            "#{op: \"addMedia\", item: #{path: \"/etc/passwd\", name: \"p\", kind: \"image\", hasAudio: false}}",
            "#{op: \"addFont\", family: \"F\", path: \"/f.ttf\"}",
            "#{op: \"setCover\", cover: #{kind: \"picture\", path: \"/p.png\"}}",
            "#{op: \"batch\", commands: [#{op: \"addFont\", family: \"F\", path: \"/f.ttf\"}]}",
        ] {
            let Err(Failed::Fault(why)) = try_it(&format!("edit({command});")) else {
                panic!("{command}");
            };
            assert!(why.contains("may not"), "{command}: {why}");
        }
        // Where a file is on the machine is not told.
        assert!(try_it("for c in clips() { if \"path\" in c { throw \"told\"; } }").is_ok());
    }

    #[test]
    fn what_a_script_makes_it_sees_and_is_one_batch() {
        let done = try_it(
            "let id = edit(#{op: \"addTextClip\", start: 1.0, duration: 2.0});\n\
             let all = clips().filter(|c| c.id == id);\n\
             if all.len() != 1 { throw \"not there\"; }\n\
             edit(#{op: \"updateClip\", clipId: id, patch: #{name: \"mine\"}});\n\
             edit(#{op: \"removeClips\", clipIds: [clips()[0].id]});\n\
             say(\"xong\");",
        )
        .expect("runs");
        assert_eq!((done.edits.len(), done.said), (3, vec!["xong".to_owned()]));
    }
}
