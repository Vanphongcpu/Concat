// SPDX-License-Identifier: AGPL-3.0-or-later
//! Copies of a project as it was: one every ten minutes while it changes,
//! and one before anything that throws much of it away.
//!
//! A copy holds the document and the narration's script, which are small.
//! The scenes themselves stay where they are, once.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How many are kept, and how long after one the next is made.
const MOST: usize = 10;
const APART: Duration = Duration::from_secs(600);

/// What a copy holds, by where it is in the project's folder.
const HELD: [&str; 2] = ["project.concat", "footage/script.json"];

/// One copy: when it was made, and where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copy {
    /// When it was made.
    pub at: SystemTime,
    /// Where it is.
    pub folder: PathBuf,
}

fn home(project: &Path) -> PathBuf {
    project.join("copies")
}

/// The copies of `project`, newest first.
pub fn list(project: &Path) -> Vec<Copy> {
    let mut all: Vec<Copy> = (std::fs::read_dir(home(project)).into_iter().flatten())
        .flatten()
        .filter_map(|entry| {
            // Named by when: whatever else is there is not ours.
            let millis: u64 = entry.file_name().to_str()?.parse().ok()?;
            let folder = entry.path();
            folder.join(HELD[0]).is_file().then(|| Copy {
                at: UNIX_EPOCH + Duration::from_millis(millis),
                folder,
            })
        })
        .collect();
    all.sort_by_key(|one| std::cmp::Reverse(one.at));
    all
}

/// Makes a copy where the last one is old enough and the project is no longer
/// as it was then.
pub fn keep(project: &Path) {
    keep_at(project, SystemTime::now(), false);
}

/// Makes one whenever the last was: much of the project is about to go.
/// False where none could be made.
pub fn keep_now(project: &Path) -> bool {
    keep_at(project, SystemTime::now(), true)
}

fn keep_at(project: &Path, now: SystemTime, anyway: bool) -> bool {
    let all = list(project);
    if let Some(last) = all.first() {
        // A clock set back is no reason to make none until it has caught up.
        let soon = now.duration_since(last.at).is_ok_and(|by| by < APART);
        if soon && !anyway {
            return true;
        }
        if same(project, &last.folder) {
            return true;
        }
    }
    let Ok(since) = now.duration_since(UNIX_EPOCH) else {
        return false;
    };
    let folder = home(project).join(since.as_millis().to_string());
    if let Err(error) = copied(project, &folder) {
        log::warn!("project: no copy of it was made: {error}");
        let _ = std::fs::remove_dir_all(&folder);
        return false;
    }
    for old in list(project).iter().skip(MOST) {
        if let Err(error) = std::fs::remove_dir_all(&old.folder) {
            log::warn!("project: an old copy stays: {error}");
        }
    }
    log::info!("project: a copy of it was made");
    true
}

fn same(project: &Path, copy: &Path) -> bool {
    (HELD.iter())
        .all(|name| std::fs::read(project.join(name)).ok() == std::fs::read(copy.join(name)).ok())
}

/// What a copy holds, from one folder to another. The document must be there.
fn copied(from: &Path, to: &Path) -> std::io::Result<()> {
    for (nth, name) in HELD.iter().enumerate() {
        let (from, to) = (from.join(name), to.join(name));
        if nth > 0 && !from.is_file() {
            continue;
        }
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder)?;
        }
        // Beside and moved over: half a file is no project.
        let part = to.with_extension("part");
        std::fs::copy(from, &part)?;
        std::fs::rename(part, to)?;
    }
    Ok(())
}

/// Has `project`, which is not open, be as it was in `copy`; how it is now is
/// kept as a copy first.
pub fn restore(project: &Path, copy: &Copy) -> Result<(), String> {
    if !keep_now(project) {
        return Err("the project as it is could not be kept".into());
    }
    copied(&copy.folder, project).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(project: &Path, text: &str) {
        std::fs::create_dir_all(project.join("footage")).expect("a folder");
        for name in HELD {
            std::fs::write(project.join(name), format!("{name} {text}")).expect("written");
        }
    }

    #[test]
    fn a_project_is_kept_now_and_then_and_comes_back_as_it_was() {
        let held = tempfile::tempdir().expect("a folder");
        let project = held.path().join("dự án của tôi");
        write(&project, "0");
        let begun = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        let after = |minutes: u64| begun + Duration::from_secs(minutes * 60);
        assert!(keep_at(&project, after(0), false));
        write(&project, "1");
        keep_at(&project, after(5), false);
        assert_eq!(list(&project).len(), 1, "too soon");
        assert!(keep_at(&project, after(6), true), "but where much is to go");
        keep_at(&project, after(20), false);
        assert_eq!(list(&project).len(), 2, "nothing changed since");
        for nth in 2..20 {
            write(&project, &nth.to_string());
            keep_at(&project, after(nth * 10 + 10), false);
        }
        let all = list(&project);
        assert_eq!(all.len(), MOST);
        assert_eq!(all[0].at, after(200), "the newest are the ones kept");
        write(&project, "now");
        restore(&project, &all[3]).expect("back");
        let read = |name: &str| std::fs::read_to_string(project.join(name)).expect("there");
        assert_eq!(read("project.concat"), "project.concat 16");
        assert_eq!(read("footage/script.json"), "footage/script.json 16");
        let kept = std::fs::read_to_string(list(&project)[0].folder.join("project.concat"));
        assert_eq!(kept.expect("there"), "project.concat now");
    }
}
