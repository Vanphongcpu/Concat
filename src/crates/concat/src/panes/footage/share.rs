// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! The shelf that sends a finished film to the user's own Drive or channel.

use concat_host::share::{self, About, Google, Place, Privacy, Sent, Trouble};

use slint::Model;

use super::*;
use crate::ui::PlaceData;

/// What a film may be, by its end, and the picture shown for one.
pub const FILMS: [&str; 5] = ["mp4", "mov", "m4v", "webm", "mkv"];
pub const PICTURES: [&str; 3] = ["jpg", "jpeg", "png"];

#[derive(Clone, Debug)]
pub enum ShareMsg {
    /// The client: the file Google gave, or what was typed.
    ClientFile(PathBuf),
    Client(String),
    ClientForgotten,
    /// One of Google's pages: the clients, Drive's switch, YouTube's.
    Page(i32),
    /// A place in `Place::ALL` signed in to, or out of.
    Connect(i32),
    Connected(i32, Result<(), Trouble>),
    Disconnect(i32),
    Film(PathBuf),
    Picture(Option<PathBuf>),
    Title(String),
    Description(String),
    Tags(String),
    Folder(String),
    Privacy(i32),
    /// Sent by itself once an export is done.
    Auto(i32, bool),
    /// An export is done.
    Exported(PathBuf),
    Send(i32),
    Progress(i32, f32),
    Sent(i32, Result<Sent, Trouble>),
    Stop(i32),
    Visit(i32),
}

/// One of `Place::ALL`, as the page has it.
#[derive(Default)]
struct Way {
    /// The browser is waited for.
    joining: Option<Arc<AtomicBool>>,
    /// A film is on its way: how far, and its stop.
    going: Option<(f32, Arc<AtomicBool>)>,
    /// Those to follow it, as each was when it was to be sent.
    after: VecDeque<(PathBuf, About)>,
    note: String,
    link: String,
}

#[derive(Default)]
pub(super) struct Share {
    film: Option<PathBuf>,
    picture: Option<PathBuf>,
    /// Empty while it is the film's own name.
    title: String,
    description: String,
    /// The three of them as last sent with a film, which are not the next
    /// one's.
    said: (String, String, Option<PathBuf>),
    ways: [Way; 2],
    /// Whether there is a client, and who is signed in: read when it may
    /// have changed, for it is in a file.
    ready: Option<(bool, [bool; 2])>,
}

impl Share {
    /// Another film: what was said of the last one is not said of it. What
    /// was typed since is meant for it, and stays.
    fn take(&mut self, film: PathBuf) {
        if self.film.as_ref() != Some(&film) {
            let (title, description, picture) = std::mem::take(&mut self.said);
            if self.title == title {
                self.title.clear();
            }
            if self.description == description {
                self.description.clear();
            }
            if self.picture == picture {
                self.picture = None;
            }
        }
        self.film = Some(film);
        for way in &mut self.ways {
            way.link.clear();
            way.note.clear();
        }
    }
}

fn nth(place: i32) -> usize {
    (place.max(0) as usize).min(1)
}

fn words(place: Place, trouble: &Trouble) -> String {
    match trouble {
        Trouble::Client => t("share.badClient"),
        Trouble::SignedOut => t("share.signedOut"),
        Trouble::NotAllowed => t("share.notAllowed"),
        Trouble::Off => tf("share.off", &[&name(place)]),
        Trouble::Spent => t("share.spent"),
        Trouble::Full => t("share.full"),
        Trouble::NoChannel => t("share.noChannel"),
        Trouble::Offline(why) => tf("share.offline", &[why]),
        Trouble::Stopped => t("share.stopped"),
        Trouble::File(why) => tf("share.badFile", &[why]),
        Trouble::Other(why) => tf("share.refused", &[why]),
    }
}

fn name(place: Place) -> &'static str {
    match place {
        Place::Drive => "Google Drive",
        Place::YouTube => "YouTube",
    }
}

fn is_film(path: &Path) -> bool {
    path.extension()
        .and_then(|end| end.to_str())
        .is_some_and(|end| FILMS.contains(&end.to_lowercase().as_str()))
}

impl FootagePane {
    pub(super) fn update_share(&mut self, msg: ShareMsg, studio: &mut Studio) {
        let google = Google::new(&studio.host.dirs);
        let save = |studio: &Studio| studio.prefs.save(&studio.host.dirs);
        match msg {
            ShareMsg::ClientFile(path) => {
                // The file Google gives is a few hundred letters.
                let small = path.metadata().is_ok_and(|about| about.len() < 64 << 10);
                let text = small.then(|| std::fs::read_to_string(&path).ok()).flatten();
                self.update_share(ShareMsg::Client(text.unwrap_or_default()), studio);
            }
            ShareMsg::Client(text) => {
                match google.keep_client(&text) {
                    Ok(()) => studio.notify(&t("share.clientKept"), false),
                    Err(why) => studio.notify(&words(Place::Drive, &why), true),
                }
                self.share.ready = None;
            }
            ShareMsg::ClientForgotten => {
                google.forget_client();
                self.share.ready = None;
            }
            ShareMsg::Page(page) => visit(
                [share::CLIENT_PAGE, share::DRIVE_PAGE, share::YOUTUBE_PAGE]
                    [(page.max(0) as usize).min(2)],
                studio,
            ),
            ShareMsg::Connect(place) => {
                let way = &mut self.share.ways[nth(place)];
                if way.joining.is_some() {
                    return;
                }
                let stop = Arc::new(AtomicBool::new(false));
                way.joining = Some(Arc::clone(&stop));
                way.note = t("share.joining");
                apart(
                    move || {
                        google.sign_in(Place::ALL[nth(place)], crate::platform::open_link, &stop)
                    },
                    move |studio, result| {
                        let msg = ShareMsg::Connected(place, result);
                        studio.handle(Msg::Footage(FootageMsg::Share(msg)));
                    },
                );
            }
            ShareMsg::Connected(place, result) => {
                let way = &mut self.share.ways[nth(place)];
                way.joining = None;
                way.note = match &result {
                    Ok(()) => String::new(),
                    Err(why) => words(Place::ALL[nth(place)], why),
                };
                self.share.ready = None;
            }
            ShareMsg::Disconnect(place) => {
                google.sign_out(Place::ALL[nth(place)]);
                self.share.ready = None;
            }
            ShareMsg::Film(path) => self.share.take(path),
            ShareMsg::Picture(path) => self.share.picture = path,
            ShareMsg::Title(text) => self.share.title = text,
            ShareMsg::Description(text) => self.share.description = text,
            ShareMsg::Tags(text) => {
                studio.prefs.share_tags = text;
                save(studio);
            }
            ShareMsg::Folder(text) => {
                studio.prefs.share_folder = Some(text.trim().to_owned());
                save(studio);
            }
            ShareMsg::Privacy(privacy) => {
                studio.prefs.share_privacy = privacy.clamp(0, 2) as u8;
                save(studio);
            }
            ShareMsg::Auto(place, on) => {
                studio.prefs.share_auto[nth(place)] = on;
                save(studio);
            }
            ShareMsg::Exported(path) => {
                if !is_film(&path) {
                    return;
                }
                self.update_share(ShareMsg::Film(path), studio);
                for place in 0..2 {
                    if studio.prefs.share_auto[place] {
                        self.update_share(ShareMsg::Send(place as i32), studio);
                    }
                }
            }
            ShareMsg::Send(place) => self.send_film(place, &google, studio),
            ShareMsg::Progress(place, far) => {
                if let Some((held, _)) = &mut self.share.ways[nth(place)].going {
                    *held = far;
                }
            }
            ShareMsg::Sent(place, result) => {
                let at = Place::ALL[nth(place)];
                let way = &mut self.share.ways[nth(place)];
                way.going = None;
                match result {
                    Ok(sent) => {
                        way.note = if sent.pictureless {
                            t("share.pictureless")
                        } else {
                            t("share.sent")
                        };
                        way.link = sent.link;
                        studio.notify(&tf("share.sentTo", &[&name(at)]), false);
                    }
                    Err(why) => {
                        way.note = words(at, &why);
                        if why != Trouble::Stopped {
                            studio.notify(&format!("{}: {}", name(at), way.note), true);
                        }
                    }
                }
                self.share.ready = None;
                if let Some((film, about)) = self.share.ways[nth(place)].after.pop_front() {
                    self.send_this(place, film, about, &google);
                }
            }
            ShareMsg::Stop(place) => {
                let way = &mut self.share.ways[nth(place)];
                way.after.clear();
                for stop in [
                    way.joining.as_ref(),
                    way.going.as_ref().map(|(_, stop)| stop),
                ]
                .into_iter()
                .flatten()
                {
                    stop.store(true, Ordering::Relaxed);
                }
            }
            ShareMsg::Visit(place) => {
                let link = self.share.ways[nth(place)].link.clone();
                if !link.is_empty() {
                    visit(&link, studio);
                }
            }
        }
    }

    fn send_film(&mut self, place: i32, google: &Google, studio: &mut Studio) {
        let Some(film) = self.share.film.clone() else {
            return;
        };
        let about = About {
            title: self.share.title.clone(),
            description: self.share.description.clone(),
            tags: studio.prefs.share_tags.clone(),
            privacy: Privacy::ALL[usize::from(studio.prefs.share_privacy.min(2))],
            picture: self.share.picture.clone(),
            folder: folder_of(studio),
        };
        self.share.said = (
            self.share.title.clone(),
            self.share.description.clone(),
            self.share.picture.clone(),
        );
        let way = &mut self.share.ways[nth(place)];
        if way.going.is_none() {
            self.send_this(place, film, about, google);
        } else if way.after.iter().all(|(other, _)| *other != film) {
            way.after.push_back((film, about));
        }
    }

    fn send_this(&mut self, place: i32, film: PathBuf, about: About, google: &Google) {
        let stop = Arc::new(AtomicBool::new(false));
        let way = &mut self.share.ways[nth(place)];
        way.going = Some((0.0, Arc::clone(&stop)));
        way.note.clear();
        way.link.clear();
        let google = google.clone();
        apart(
            move || {
                // One film may take an hour: the machine is not to sleep on it.
                let _awake = concat_host::awake::Awake::hold();
                let told = |far: f32| {
                    crate::host::on_ui(move |studio, _, _| {
                        let msg = ShareMsg::Progress(place, far);
                        studio.handle(Msg::Footage(FootageMsg::Share(msg)));
                    });
                };
                google.send(Place::ALL[nth(place)], &film, &about, &told, &stop)
            },
            move |studio, result| {
                let msg = ShareMsg::Sent(place, result);
                studio.handle(Msg::Footage(FootageMsg::Share(msg)));
            },
        );
    }

    /// Who is signed in, read anew where it may have changed.
    pub(super) fn look_at_share(&mut self, studio: &Studio) {
        if self.share.ready.is_none() {
            self.share.ready = Some(Google::new(&studio.host.dirs).ready());
        }
    }

    pub(super) fn publish_share(&self, page: &crate::ui::Footage<'_>, studio: &Studio) {
        let share = &self.share;
        let (client, ready) = share.ready.unwrap_or_default();
        page.set_share_client(client);
        let places: Vec<PlaceData> = (share.ways.iter().enumerate())
            .map(|(nth, way)| PlaceData {
                name: name(Place::ALL[nth]).into(),
                ready: ready[nth],
                joining: way.joining.is_some(),
                progress: way.going.as_ref().map_or(-1.0, |(far, _)| *far),
                note: way.note.as_str().into(),
                link: way.link.as_str().into(),
                auto: studio.prefs.share_auto[nth],
            })
            .collect();
        // The rows stay who they are: a field in one is typed in while a film
        // goes up.
        let held = page.get_share_places();
        if held.row_count() == places.len() {
            for (nth, place) in places.into_iter().enumerate() {
                if held.row_data(nth).as_ref() != Some(&place) {
                    held.set_row_data(nth, place);
                }
            }
        } else {
            page.set_share_places(slint::ModelRc::new(slint::VecModel::from(places)));
        }
        let shown = |path: &Option<PathBuf>| -> SharedString {
            (path.as_ref().and_then(|path| path.file_name()))
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default()
                .into()
        };
        page.set_share_film(shown(&share.film));
        page.set_share_picture(shown(&share.picture));
        page.set_share_title(share.title.as_str().into());
        page.set_share_stem(
            (share.film.as_ref().and_then(|film| film.file_stem()))
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default()
                .into(),
        );
        page.set_share_tags(studio.prefs.share_tags.as_str().into());
        page.set_share_folder(folder_of(studio).into());
        page.set_share_privacy(i32::from(studio.prefs.share_privacy.min(2)));
    }
}

fn folder_of(studio: &Studio) -> String {
    (studio.prefs.share_folder.clone()).unwrap_or_else(|| "Concat".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_film_does_not_go_by_the_last_ones_name() {
        let mut share = Share::default();
        share.title = "One".into();
        share.take("one.mp4".into());
        assert_eq!(share.title, "One", "typed before it was there");
        share.description = "Of one".into();
        share.said = (share.title.clone(), share.description.clone(), None);
        share.take("one.mp4".into());
        assert_eq!(share.title, "One", "the same one again");
        share.description = "Of two".into();
        share.take("two.mp4".into());
        assert_eq!(
            (share.title.as_str(), share.description.as_str()),
            ("", "Of two")
        );
    }
}
