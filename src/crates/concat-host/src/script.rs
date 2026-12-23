// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A narration cut into passages, each with the words to look for a
//! picture by and about how long it takes to say.
//!
//! The libraries of footage answer to English, and to things that can be
//! seen: "aircraft carrier", not "tension rises". A Vietnamese passage is
//! read against a glossary of what narrations are about - armies, seas,
//! cities, animals, money - which is plain and works with no key and no
//! network. Someone who wants better has [`request`], which asks any
//! assistant for the same passages with words of its own, in the shape
//! [`passages`] reads back.

use serde::{Deserialize, Serialize};

/// A piece of the narration.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Passage {
    pub text: String,
    /// What to look for.
    pub words: String,
    /// About how long it is said for.
    pub seconds: f64,
}

/// Fewer words than this join the sentence after.
const LEAST: usize = 12;
/// More than this is cut at a comma.
const MOST: usize = 34;
/// The most passages one narration gives.
pub const PASSAGES: usize = 200;

/// The passages of `script`. Lines of `what is said | what to look for`
/// are taken as they are; anything else is cut at its sentences.
pub fn passages(script: &str) -> Vec<Passage> {
    let lines = script.lines().map(plain).filter(|line| !line.is_empty());
    let written = script.lines().filter(|line| line.contains('|')).count();
    let mut found = Vec::new();
    if written > 0 {
        for line in lines {
            let line = line.trim_matches('|').trim();
            let (text, words) = line.rsplit_once('|').unwrap_or((line, ""));
            let (text, words) = (text.trim(), words.trim());
            // The head of a table, and the rule under it.
            let rule = |part: &str| part.chars().all(|c| "-: |".contains(c));
            if text.is_empty() || (rule(text) && rule(words)) {
                continue;
            }
            found.push(passage(text, words));
        }
    } else {
        for line in lines {
            for text in sentences(line) {
                found.push(passage(&text, ""));
            }
        }
    }
    found.truncate(PASSAGES);
    found
}

fn passage(text: &str, words: &str) -> Passage {
    Passage {
        text: text.to_owned(),
        words: if words.is_empty() {
            looked_for(text)
        } else {
            words
                .trim_matches(['"', '[', ']', '`', '*', ' '])
                .to_owned()
        },
        seconds: seconds(text),
    }
}

/// A line without a list's mark or number before it.
fn plain(line: &str) -> &str {
    let line = line
        .trim()
        .trim_start_matches(['-', '•', '*', '#', '>'])
        .trim_start();
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    match line[digits..].strip_prefix(['.', ')']) {
        Some(rest) if (1..=3).contains(&digits) && rest.starts_with(' ') => rest.trim_start(),
        _ => line,
    }
}

fn count(text: &str) -> usize {
    text.split_whitespace().count()
}

/// How long `text` is said for: a Vietnamese word is one syllable, an
/// English one two or so.
fn seconds(text: &str) -> f64 {
    let pace = if text.is_ascii() { 2.6 } else { 3.6 };
    (count(text) as f64 / pace).max(1.5)
}

/// `line` as passages: its sentences, short ones joined and long ones cut.
fn sentences(line: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut from = 0;
    let letters: Vec<(usize, char)> = line.char_indices().collect();
    for (nth, (at, letter)) in letters.iter().enumerate() {
        let next = letters.get(nth + 1).map(|(_, next)| *next);
        // `3.5` and `v.v` are not ends; a mark followed by a space is.
        let ends = matches!(letter, '.' | '!' | '?' | '…') && next.is_none_or(char::is_whitespace);
        if ends || next.is_none() {
            let end = at + letter.len_utf8();
            let text = line[from..end].trim();
            if !text.is_empty() {
                parts.push(text.to_owned());
            }
            from = end;
        }
    }
    let mut joined: Vec<String> = Vec::new();
    for part in parts {
        match joined.last_mut() {
            Some(last) if count(last) < LEAST && count(last) + count(&part) <= MOST => {
                last.push(' ');
                last.push_str(&part);
            }
            _ => joined.push(part),
        }
    }
    joined.iter().flat_map(|text| halved(text)).collect()
}

/// `text` in pieces of [`MOST`] words or fewer where it has commas to be
/// cut at.
fn halved(text: &str) -> Vec<String> {
    let all = count(text);
    if all <= MOST {
        return vec![text.to_owned()];
    }
    let middle = (text.match_indices([',', ';', ':']))
        .map(|(at, mark)| at + mark.len())
        .filter(|at| text[*at..].starts_with(' '))
        .filter(|at| count(&text[..*at]) >= 6 && count(&text[*at..]) >= 6)
        .min_by_key(|at| count(&text[..*at]).abs_diff(all / 2));
    match middle {
        Some(at) => {
            let mut parts = halved(text[..at].trim());
            parts.extend(halved(text[at..].trim()));
            parts
        }
        None => vec![text.to_owned()],
    }
}

/// The words to look for `text` by: what the glossary knows of it, in its
/// order, a place last; an English text's own; or its names.
pub fn looked_for(text: &str) -> String {
    let lower = text.to_lowercase();
    let mut taken = vec![false; lower.len()];
    let mut found: Vec<(usize, &str, bool)> = Vec::new();
    let mut entries: Vec<(&str, &str, bool)> = THINGS
        .iter()
        .map(|(vi, en)| (*vi, *en, false))
        .chain(PLACES.iter().map(|(vi, en)| (*vi, *en, true)))
        .collect();
    // The longest first: "tàu sân bay" before "sân bay".
    entries.sort_by_key(|(vi, ..)| std::cmp::Reverse(vi.len()));
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    // A country is written with a capital: "thẩm mỹ" is not the States, nor
    // "thiên nga" Russia.
    let small = |at: usize| {
        text.len() == lower.len()
            && text
                .get(at..)
                .and_then(|rest| rest.chars().next())
                .is_some_and(char::is_lowercase)
    };
    for (vi, en, place) in entries {
        for (at, _) in lower.match_indices(vi) {
            let end = at + vi.len();
            if edge(lower[..at].chars().next_back())
                && edge(lower[end..].chars().next())
                && !taken[at..end].contains(&true)
                && !(place && small(at))
            {
                taken[at..end].fill(true);
                if !found.iter().any(|(_, held, _)| *held == en) {
                    found.push((at, en, place));
                }
            }
        }
    }
    // By their place in the text, a water before a country: it is what the
    // picture is of.
    let water = |en: &str| {
        ["sea", "strait", "canal", "gulf", "ocean"]
            .iter()
            .any(|w| en.contains(w))
    };
    found.sort_unstable_by_key(|(at, en, place)| (*place && !water(en), *at));
    let some = |place: bool, most: usize| -> Vec<&str> {
        let mut held = found.iter().filter(move |entry| entry.2 == place);
        held.by_ref().take(most).map(|(_, en, _)| *en).collect()
    };
    let (things, places) = (some(false, 2), some(true, 1));
    if !things.is_empty() || !places.is_empty() {
        let mut words = things;
        words.extend(places);
        return words.join(" ");
    }
    if text.is_ascii() {
        let words: Vec<&str> = text
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|word| word.len() > 3 && !COMMON.contains(&word.to_lowercase().as_str()))
            .take(4)
            .collect();
        return words.join(" ");
    }
    // Names: words with a capital that do not open a sentence.
    let mut names: Vec<&str> = Vec::new();
    let mut opens = true;
    for word in text.split_whitespace() {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
        if !opens && bare.chars().next().is_some_and(char::is_uppercase) {
            names.push(bare);
        }
        opens = word.ends_with(['.', '!', '?', '…', ':']);
    }
    if names.is_empty() {
        text.split_whitespace()
            .take(5)
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        names.into_iter().take(4).collect::<Vec<_>>().join(" ")
    }
}

/// What to ask an assistant so that its answer can be pasted back.
pub fn request(script: &str) -> String {
    format!(
        "Chia kịch bản dưới đây thành từng đoạn ngắn 1 đến 2 câu, giữ nguyên từng chữ, không bỏ câu nào. \
         Mỗi đoạn viết trên một dòng theo đúng mẫu:\n\
         lời của đoạn | từ khóa tiếng Anh\n\n\
         Từ khóa gồm 2 đến 4 từ tiếng Anh, tả thứ nhìn thấy được trong cảnh quay hợp với đoạn đó \
         (ví dụ: aircraft carrier at sea), không dùng ý trừu tượng, không lặp lại liên tục một cụm. \
         Chỉ trả về các dòng đó, không thêm lời dẫn hay đánh số.\n\n\
         KỊCH BẢN:\n{}",
        script.trim()
    )
}

/// English words that say nothing of a picture.
const COMMON: [&str; 40] = [
    "about", "after", "again", "also", "because", "been", "before", "being", "could", "does",
    "even", "every", "from", "have", "here", "into", "just", "like", "many", "more", "most",
    "much", "only", "other", "over", "same", "some", "such", "than", "that", "their", "them",
    "then", "there", "they", "this", "very", "what", "when", "with",
];

/// What narrations speak of, as footage of it is labelled.
const THINGS: [(&str, &str); 248] = [
    ("tàu sân bay", "aircraft carrier"),
    ("tàu ngầm hạt nhân", "nuclear submarine"),
    ("tàu ngầm", "submarine"),
    ("tàu chiến", "warship"),
    ("chiến hạm", "warship"),
    ("tàu khu trục", "destroyer ship"),
    ("hạm đội", "naval fleet"),
    ("hải quân", "navy ships"),
    ("tàu chở dầu", "oil tanker"),
    ("tàu hàng", "cargo ship"),
    ("tàu container", "container ship"),
    ("tàu cá", "fishing boat"),
    ("con tàu", "ship at sea"),
    ("tên lửa siêu thanh", "hypersonic missile launch"),
    ("tên lửa đạn đạo", "ballistic missile launch"),
    ("tên lửa hành trình", "cruise missile launch"),
    ("tên lửa", "missile launch"),
    ("phòng không", "air defense missile"),
    ("ra-đa", "radar station"),
    ("radar", "radar station"),
    ("máy bay không người lái", "military drone"),
    ("drone", "military drone"),
    ("uav", "military drone"),
    ("máy bay ném bom", "bomber aircraft"),
    ("máy bay chiến đấu", "fighter jet"),
    ("tiêm kích", "fighter jet"),
    ("chiến đấu cơ", "fighter jet"),
    ("máy bay tàng hình", "stealth fighter jet"),
    ("trực thăng", "military helicopter"),
    ("không quân", "air force jets"),
    ("máy bay", "airplane flying"),
    ("sân bay", "airport runway"),
    ("xe tăng", "tank military"),
    ("xe bọc thép", "armored vehicle"),
    ("pháo binh", "artillery firing"),
    ("đại bác", "artillery firing"),
    ("khẩu pháo", "artillery firing"),
    ("bom hạt nhân", "nuclear explosion"),
    ("vũ khí hạt nhân", "nuclear weapon"),
    ("hạt nhân", "nuclear power plant"),
    ("bom", "bomb explosion"),
    ("vụ nổ", "explosion"),
    ("nổ tung", "explosion"),
    ("binh sĩ", "soldiers marching"),
    ("người lính", "soldier"),
    ("binh lính", "soldiers"),
    ("lính", "soldiers"),
    ("quân đội", "military parade"),
    ("duyệt binh", "military parade"),
    ("căn cứ quân sự", "military base"),
    ("chiến trường", "battlefield"),
    ("tiền tuyến", "trench frontline"),
    ("chiến tranh", "war ruins"),
    ("xung đột", "war ruins"),
    ("giao tranh", "soldiers combat"),
    ("không kích", "airstrike smoke"),
    ("đống đổ nát", "destroyed buildings"),
    ("đổ nát", "destroyed buildings"),
    ("tị nạn", "refugees walking"),
    ("biên giới", "border fence"),
    ("hàng rào", "fence"),
    ("vũ khí", "weapons"),
    ("súng", "rifle"),
    ("đạn", "ammunition"),
    ("vệ tinh", "satellite orbit"),
    ("tên lửa đẩy", "rocket launch"),
    ("tàu vũ trụ", "spacecraft"),
    ("phi hành gia", "astronaut"),
    ("vũ trụ", "space galaxy"),
    ("mặt trăng", "moon surface"),
    ("mặt trời", "sun"),
    ("trái đất", "earth from space"),
    ("hành tinh", "planet space"),
    ("ngôi sao", "stars night sky"),
    ("thiên hà", "galaxy"),
    ("hố đen", "black hole"),
    ("tổng thống", "president speech podium"),
    ("thủ tướng", "prime minister press conference"),
    ("ngoại trưởng", "diplomats meeting"),
    ("bộ trưởng", "government officials meeting"),
    ("nhà trắng", "white house washington"),
    ("lầu năm góc", "pentagon building"),
    ("điện kremlin", "kremlin moscow"),
    ("liên hợp quốc", "united nations building"),
    ("quốc hội", "parliament building"),
    ("đàm phán", "diplomats handshake"),
    ("ký kết", "signing agreement"),
    ("thỏa thuận", "handshake agreement"),
    ("hội nghị", "conference meeting"),
    ("họp báo", "press conference"),
    ("ngoại giao", "diplomats meeting"),
    ("chính phủ", "government building"),
    ("bầu cử", "people voting"),
    ("biểu tình", "protest crowd"),
    ("đám đông", "crowd of people"),
    ("quốc kỳ", "flag waving"),
    ("lá cờ", "flag waving"),
    ("trừng phạt", "shipping containers port"),
    ("cấm vận", "shipping containers port"),
    ("thuế quan", "shipping containers port"),
    ("dầu mỏ", "oil pump jack"),
    ("giếng dầu", "oil pump jack"),
    ("giá dầu", "oil barrels"),
    ("dầu khí", "oil refinery"),
    ("lọc dầu", "oil refinery"),
    ("khí đốt", "gas pipeline"),
    ("đường ống", "gas pipeline"),
    ("điện hạt nhân", "nuclear power plant"),
    ("nhà máy điện", "power plant"),
    ("nhà máy", "factory production line"),
    ("công nghiệp", "industrial factory"),
    ("chứng khoán", "stock market screen"),
    ("ngân hàng", "bank building"),
    ("đồng đô la", "dollar bills"),
    ("đô la", "dollar bills"),
    ("tiền tệ", "money banknotes"),
    ("tiền", "money banknotes"),
    ("vàng", "gold bars"),
    ("lạm phát", "supermarket prices"),
    ("kinh tế", "city skyline business"),
    ("thương mại", "cargo port"),
    ("xuất khẩu", "cargo port"),
    ("cảng biển", "cargo port"),
    ("hải cảng", "cargo port"),
    ("kênh đào", "ship canal"),
    ("eo biển", "ship strait aerial"),
    ("chip bán dẫn", "semiconductor chip"),
    ("bán dẫn", "semiconductor chip"),
    ("con chip", "semiconductor chip"),
    ("trí tuệ nhân tạo", "artificial intelligence"),
    ("robot", "robot"),
    ("máy tính", "computer screen code"),
    ("tin tặc", "hacker keyboard"),
    ("an ninh mạng", "cyber security"),
    ("điện thoại", "smartphone hand"),
    ("mạng xã hội", "smartphone social media"),
    ("đất hiếm", "mining excavator"),
    ("khai thác mỏ", "mining excavator"),
    ("mỏ than", "coal mine"),
    ("lúa mì", "wheat field"),
    ("lúa gạo", "rice field"),
    ("cánh đồng", "field aerial"),
    ("nông dân", "farmer field"),
    ("lương thực", "grain harvest"),
    ("thành phố", "city aerial"),
    ("thủ đô", "capital city aerial"),
    ("làng quê", "village countryside"),
    ("đường phố", "busy street"),
    ("tòa nhà", "buildings"),
    ("cây cầu", "bridge aerial"),
    ("đường sắt", "train railway"),
    ("tàu hỏa", "train"),
    ("ô tô", "cars traffic"),
    ("xe tải", "trucks highway"),
    ("bản đồ", "world map"),
    ("lịch sử", "old archive footage"),
    ("đế chế", "ancient ruins"),
    ("hoàng đế", "ancient palace"),
    ("lâu đài", "castle"),
    ("kim tự tháp", "pyramids egypt"),
    ("ngôi đền", "ancient temple"),
    ("chiến binh", "ancient warrior"),
    ("bệnh viện", "hospital"),
    ("bác sĩ", "doctor hospital"),
    ("vắc-xin", "vaccine"),
    ("vi-rút", "virus microscope"),
    ("virus", "virus microscope"),
    ("vi khuẩn", "bacteria microscope"),
    ("tế bào", "cells microscope"),
    ("bộ não", "human brain"),
    ("não bộ", "human brain"),
    ("trái tim", "human heart"),
    ("khoa học", "scientist laboratory"),
    ("phòng thí nghiệm", "laboratory"),
    ("thí nghiệm", "laboratory experiment"),
    ("cá mập", "shark underwater"),
    ("cá voi", "whale underwater"),
    ("cá heo", "dolphins"),
    ("bạch tuộc", "octopus underwater"),
    ("con mực", "squid underwater"),
    ("sứa", "jellyfish"),
    ("rùa biển", "sea turtle"),
    ("san hô", "coral reef"),
    ("cá", "fish underwater"),
    ("biển sâu", "deep sea"),
    ("đáy biển", "seabed underwater"),
    ("đại dương", "ocean waves"),
    ("bãi biển", "beach waves"),
    ("hòn đảo", "island aerial"),
    ("đảo", "island aerial"),
    ("con sóng", "ocean waves"),
    ("sóng thần", "tsunami wave"),
    ("bão", "storm hurricane"),
    ("lũ lụt", "flood"),
    ("động đất", "earthquake damage"),
    ("núi lửa", "volcano eruption"),
    ("cháy rừng", "wildfire"),
    ("ngọn lửa", "fire flames"),
    ("sa mạc", "desert dunes"),
    ("rừng rậm", "jungle"),
    ("khu rừng", "forest"),
    ("rừng", "forest"),
    ("ngọn núi", "mountains aerial"),
    ("dãy núi", "mountains aerial"),
    ("dòng sông", "river aerial"),
    ("hồ nước", "lake"),
    ("băng tuyết", "snow ice"),
    ("băng giá", "ice frozen"),
    ("tảng băng", "iceberg"),
    ("bắc cực", "arctic ice"),
    ("nam cực", "antarctica"),
    ("mùa đông", "winter snow"),
    ("tuyết", "snow"),
    ("mưa", "rain"),
    ("sấm sét", "lightning storm"),
    ("biến đổi khí hậu", "melting glacier"),
    ("sư tử", "lion"),
    ("con hổ", "tiger"),
    ("voi", "elephant"),
    ("gấu", "bear"),
    ("chó sói", "wolf"),
    ("đại bàng", "eagle flying"),
    ("con rắn", "snake"),
    ("cá sấu", "crocodile"),
    ("khủng long", "dinosaur skeleton"),
    ("côn trùng", "insect macro"),
    ("con kiến", "ants macro"),
    ("con ong", "bees macro"),
    ("trẻ em", "children"),
    ("người dân", "people street"),
    ("gia đình", "family"),
    ("công nhân", "workers factory"),
    ("học sinh", "students classroom"),
    ("trường học", "school classroom"),
    ("nhà tù", "prison"),
    ("tòa án", "courtroom"),
    ("cảnh sát", "police cars"),
    ("tội phạm", "police lights night"),
    ("ma túy", "police evidence"),
    ("tham nhũng", "money suitcase"),
    ("bí mật", "dark documents"),
    ("gián điệp", "surveillance camera"),
    ("tình báo", "surveillance camera"),
    ("tài liệu", "documents files"),
    ("đồng hồ", "clock ticking"),
    ("ban đêm", "city night"),
    ("bình minh", "sunrise"),
    ("hoàng hôn", "sunset"),
];

/// Where.
const PLACES: [(&str, &str); 71] = [
    ("hoa kỳ", "united states"),
    ("nước mỹ", "united states"),
    ("mỹ", "united states"),
    ("washington", "washington dc"),
    ("nước nga", "russia"),
    ("nga", "russia"),
    ("mát-xcơ-va", "moscow"),
    ("moscow", "moscow"),
    ("trung quốc", "china"),
    ("bắc kinh", "beijing"),
    ("đài loan", "taiwan"),
    ("nhật bản", "japan"),
    ("hàn quốc", "south korea"),
    ("triều tiên", "north korea"),
    ("bắc triều tiên", "north korea"),
    ("iran", "iran"),
    ("tehran", "tehran"),
    ("israel", "israel"),
    ("gaza", "gaza"),
    ("palestine", "palestine"),
    ("ukraine", "ukraine"),
    ("ukraina", "ukraine"),
    ("kiev", "kyiv"),
    ("kyiv", "kyiv"),
    ("châu âu", "europe"),
    ("nước đức", "germany"),
    ("nước pháp", "france"),
    ("nước anh", "united kingdom"),
    ("thổ nhĩ kỳ", "turkey"),
    ("ấn độ", "india"),
    ("pakistan", "pakistan"),
    ("ả rập xê út", "saudi arabia"),
    ("saudi", "saudi arabia"),
    ("yemen", "yemen"),
    ("houthi", "yemen"),
    ("syria", "syria"),
    ("iraq", "iraq"),
    ("afghanistan", "afghanistan"),
    ("ai cập", "egypt"),
    ("châu phi", "africa"),
    ("venezuela", "venezuela"),
    ("cuba", "cuba"),
    ("brazil", "brazil"),
    ("mexico", "mexico"),
    ("canada", "canada"),
    ("úc", "australia"),
    ("philippines", "philippines"),
    ("indonesia", "indonesia"),
    ("thái lan", "thailand"),
    ("lào", "laos"),
    ("campuchia", "cambodia"),
    ("việt nam", "vietnam"),
    ("hà nội", "hanoi"),
    ("sài gòn", "saigon"),
    ("thành phố hồ chí minh", "ho chi minh city"),
    ("biển đông", "south china sea"),
    ("biển đỏ", "red sea"),
    ("biển đen", "black sea"),
    ("vịnh ba tư", "persian gulf"),
    ("hormuz", "strait of hormuz"),
    ("suez", "suez canal"),
    ("panama", "panama canal"),
    ("trung đông", "middle east"),
    ("đông nam á", "southeast asia"),
    ("nato", "nato"),
    ("ba lan", "poland"),
    ("greenland", "greenland"),
    ("địa trung hải", "mediterranean sea"),
    ("thái bình dương", "pacific ocean"),
    ("đại tây dương", "atlantic ocean"),
    ("ấn độ dương", "indian ocean"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_passage_is_looked_for_by_what_can_be_seen() {
        for (text, words) in [
            (
                "Tàu sân bay Mỹ tiến vào Biển Đỏ.",
                "aircraft carrier red sea",
            ),
            ("Gu thẩm mỹ của thiên nga.", "Gu thẩm mỹ của thiên"),
            (
                "Nga phóng tên lửa siêu thanh từ một chiếc tàu ngầm.",
                "hypersonic missile launch submarine russia",
            ),
            // "nga" inside another word is not Russia.
            ("Anh ta đi ngang qua khu rừng.", "forest"),
            (
                "The old lighthouse stood against heavy waves",
                "lighthouse stood against heavy",
            ),
            (
                "Khi ấy ông Napoléon Bonaparte còn trẻ.",
                "Napoléon Bonaparte",
            ),
        ] {
            assert_eq!(looked_for(text), words, "{text}");
        }
    }

    #[test]
    fn a_narration_is_cut_at_its_sentences() {
        let script = "Đó là năm 1962. Cả thế giới nín thở chờ xem chuyện gì sẽ xảy ra tiếp theo ở vùng biển này.\n\n\
            Giá dầu tăng 3.5 phần trăm chỉ trong một đêm, các tàu chở dầu quay đầu, những hãng bảo hiểm từ chối ký hợp đồng mới, còn các nước nhập khẩu thì cuống cuồng đi tìm nguồn hàng khác thay thế.";
        let found = passages(script);
        let texts: Vec<&str> = found.iter().map(|passage| passage.text.as_str()).collect();
        assert_eq!(texts.len(), 3, "{texts:#?}");
        assert!(texts[0].starts_with("Đó là") && texts[0].ends_with("này."));
        assert!(texts[1].starts_with("Giá dầu tăng 3.5"));
        let back: String = texts.join(" ");
        assert_eq!(count(&back), count(script), "no word is lost");
        assert!(
            found
                .iter()
                .all(|passage| (1.5..12.0).contains(&passage.seconds))
        );
    }

    #[test]
    fn an_assistants_lines_are_read_back() {
        let found = passages(
            "| Lời | Từ khóa |\n|---|---|\n1. Tàu rời cảng. | cargo ship leaving port\n- Trời đổ mưa | \"heavy rain\"\nKhông có từ khóa ở dòng về cá mập",
        );
        let found: Vec<(&str, &str)> = (found.iter())
            .map(|passage| (passage.text.as_str(), passage.words.as_str()))
            .collect();
        assert_eq!(
            found[1..],
            [
                ("Tàu rời cảng.", "cargo ship leaving port"),
                ("Trời đổ mưa", "heavy rain"),
                ("Không có từ khóa ở dòng về cá mập", "shark underwater"),
            ]
        );
        assert!(request(" a ").ends_with("KỊCH BẢN:\na"));
    }
}
