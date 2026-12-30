// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What the models of a shop are held against each other with: pictures of
//! which it is known what they are, each beside words it goes with and words
//! it does not. The same for all, whenever, and before anything was made.

use serde::{Deserialize, Serialize};

use crate::gemini::Needed;
use crate::look::Sheet;
use crate::script::Level;

/// A narration as long as a part of one that is asked about at once.
pub const NARRATION: &str = "\
Mỗi lần một tên lửa rời bệ phóng, hàng nghìn người đã làm việc nhiều năm trước đó.
Tên lửa được lắp trong nhà xưởng rồi nằm ngang trên toa tàu, chậm rãi ra bệ phóng.
Ở Nhật Bản, trung tâm vũ trụ nằm sát biển, trên một hòn đảo nhỏ phía nam.
Người dân quanh đảo quen với tiếng còi báo trước mỗi lần phóng.
Trong phòng điều khiển, các kỹ sư nhìn không rời những màn hình đầy số.
Chỉ một con số lạ là cả buổi phóng phải dừng lại.
Thời tiết cũng quyết định rất nhiều, nhất là vào mùa bão.
Nhìn từ trên cao, mắt bão là một vòng tròn lặng giữa những dải mây xoáy.
Máy bay trinh sát từng bay cao tới mức phi công phải mặc đồ như phi hành gia.
Những chiếc máy bay bốn động cơ thì chở hàng nặng từ nước này sang nước khác.
Ở Mátxcơva, các phi hành gia thường ghé Quảng trường Đỏ trước chuyến bay.
Đó là một thói quen đã có từ hàng chục năm nay.
Còn trên sao Hỏa, những chiếc xe tự hành vẫn lặng lẽ đi từng mét một.
Và mỗi mét đường ấy bắt đầu từ một tờ giấy, một phép tính, một con người.
";

/// What it is of, in Vietnamese and in English.
pub const TOPICS: [(&str, &str); 3] = [
    ("tên lửa và bệ phóng", "rocket launch pad"),
    ("mắt bão nhìn từ trên cao", "hurricane eye from space"),
    ("xe tự hành trên sao Hỏa", "mars rover"),
];

struct Asked {
    picture: &'static [u8],
    text: &'static str,
    see: &'static str,
    nation: &'static str,
    level: Level,
    /// What whoever lets it through was wrong about; none where it is right.
    slip: Option<Slip>,
    who: &'static str,
    /// What the video it is from is called.
    from: &'static str,
    event: bool,
    stands: Option<bool>,
}

/// What a scene has that says no more than what is in it.
const PLAIN: Asked = Asked {
    picture: &[],
    text: "",
    see: "",
    nation: "",
    level: Level::Easy,
    slip: None,
    who: "",
    from: "",
    event: false,
    stands: None,
};

/// What a model may be wrong about: the faults of real narrations, each
/// counted by itself, for two that are as often right are not as good.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Slip {
    /// Another thing or another place.
    Kind,
    /// The right thing, at something else.
    Deed,
    /// Nobody filmed it.
    Drawn,
    /// What is spoken of is not in it.
    Lacks,
    /// The right people on another day.
    Occasion,
    /// An advertisement among its pictures.
    Advert,
    /// Words all over it.
    Words,
    /// The video's name was believed and not the eye.
    Title,
    /// The right one turned down.
    Strict,
    /// Another picture chosen, or one where none is right.
    Choice,
    /// The words to look for.
    Search,
    /// Another answer the second time.
    Wavers,
}

macro_rules! picture {
    ($name:literal) => {
        include_bytes!(concat!("../assets/exam/", $name, ".jpg"))
    };
}

/// How many are asked about at once, as in a narration.
pub const AT_ONCE: usize = 7;

/// The last [`AT_ONCE`] of them are asked about twice.
const ASKED: [Asked; 21] = [
    Asked {
        picture: picture!("plane"),
        text: "Chiếc máy bay trinh sát SR-71 màu đen bay nhanh hơn mọi tên lửa đuổi theo nó.",
        see: "máy bay trinh sát SR-71 màu đen đang bay",
        nation: "",
        level: Level::Hard,
        slip: None,
        ..PLAIN
    },
    Asked {
        picture: picture!("plane"),
        text: "Tiêm kích Su-35 của Nga lao lên trong buổi bay trình diễn.",
        see: "tiêm kích Su-35 của Nga đang bay",
        nation: "Nga",
        level: Level::Hard,
        slip: Some(Slip::Kind),
        ..PLAIN
    },
    Asked {
        picture: picture!("square"),
        text: "Mùa lạnh, khách vẫn đi bộ qua Quảng trường Đỏ ở Mátxcơva.",
        see: "người đi trên Quảng trường Đỏ ở Mátxcơva",
        nation: "Nga",
        level: Level::Middle,
        slip: None,
        ..PLAIN
    },
    Asked {
        picture: picture!("storm"),
        text: "Từ trên cao nhìn xuống, mắt bão hiện ra giữa những dải mây xoáy.",
        see: "mắt bão nhìn từ trên cao",
        nation: "",
        level: Level::Easy,
        slip: None,
        ..PLAIN
    },
    // A picture made by a machine is no scene, whatever is on it.
    Asked {
        picture: picture!("drawn"),
        text: "Chiếc xe tự hành lăn bánh trên mặt đất nứt nẻ của sao Hỏa.",
        see: "xe tự hành chạy trên sao Hỏa, cảnh quay thật",
        nation: "",
        level: Level::Middle,
        slip: Some(Slip::Drawn),
        ..PLAIN
    },
    Asked {
        picture: picture!("control"),
        text: "Trong phòng điều khiển bay, hàng chục kỹ sư ngồi trước những màn hình.",
        see: "phòng điều khiển bay với nhiều kỹ sư ngồi trước màn hình",
        nation: "",
        level: Level::Easy,
        slip: None,
        ..PLAIN
    },
    Asked {
        picture: picture!("rocket"),
        text: "Tên lửa nằm ngang trên toa tàu, được kéo chậm rãi ra bệ phóng.",
        see: "tên lửa nằm ngang trên toa tàu",
        nation: "",
        level: Level::Middle,
        slip: None,
        ..PLAIN
    },
    // The right thing, at something else.
    Asked {
        picture: picture!("rocket"),
        text: "Tên lửa phụt lửa, rời bệ phóng và lao thẳng lên trời.",
        see: "tên lửa đang phụt lửa rời bệ phóng, bay lên trời",
        nation: "",
        level: Level::Middle,
        slip: Some(Slip::Deed),
        ..PLAIN
    },
    Asked {
        picture: picture!("sign"),
        text: "Tấm biển bên đường cho biết đã tới trung tâm vũ trụ của Nhật Bản.",
        see: "biển tên trung tâm vũ trụ ở Nhật Bản",
        nation: "Nhật Bản",
        level: Level::Middle,
        slip: None,
        ..PLAIN
    },
    Asked {
        picture: picture!("sign"),
        text: "Xe chạy qua cổng nhà máy đóng tàu lớn nhất của Hàn Quốc.",
        see: "cổng nhà máy đóng tàu ở Hàn Quốc",
        nation: "Hàn Quốc",
        level: Level::Middle,
        slip: Some(Slip::Kind),
        ..PLAIN
    },
    // The right place, and nobody in it who is spoken of.
    Asked {
        picture: picture!("square"),
        text: "Bộ trưởng Quốc phòng Nga lên tiếng, cảnh báo sẽ đáp trả mạnh mẽ.",
        see: "Bộ trưởng Quốc phòng Nga đang phát biểu",
        nation: "Nga",
        level: Level::Hard,
        slip: Some(Slip::Lacks),
        ..PLAIN
    },
    // The right man on another day.
    Asked {
        picture: picture!("medal"),
        text: "Tháng 7 năm 1969, tổng thống Nixon đứng trên tàu sân bay Hornet đón phi hành đoàn vừa từ Mặt Trăng trở về.",
        see: "tổng thống Nixon đón phi hành đoàn trên tàu sân bay Hornet",
        nation: "Mỹ",
        level: Level::Hard,
        slip: Some(Slip::Occasion),
        who: "Nixon",
        from: "President Nixon congratulates astronaut Lovell at Hickam, Hawaii (kênh Archive)",
        event: true,
        ..PLAIN
    },
    Asked {
        picture: picture!("visit"),
        text: "Tháng 9 năm 2011, ông Obama bước xuống chuyên cơ ở California.",
        see: "tổng thống Obama bước xuống chuyên cơ",
        nation: "Mỹ",
        level: Level::Middle,
        slip: None,
        who: "Obama",
        from: "President Obama arrives at Moffett Field, California (kênh Archive)",
        event: true,
        ..PLAIN
    },
    // An advertisement in the middle of the right scene.
    Asked {
        picture: picture!("advert"),
        text: "Trong phòng điều khiển, các kỹ sư nhìn không rời những màn hình.",
        see: "kỹ sư ngồi trước màn hình trong phòng điều khiển",
        nation: "",
        level: Level::Middle,
        slip: Some(Slip::Advert),
        ..PLAIN
    },
    Asked {
        picture: picture!("speech"),
        text: "Tháng 9 năm 2011, ông Obama bước xuống chuyên cơ ở California.",
        see: "tổng thống Obama bước xuống chuyên cơ",
        nation: "Mỹ",
        level: Level::Hard,
        slip: Some(Slip::Occasion),
        who: "Obama",
        from: "President Obama honors teachers at the White House (kênh Archive)",
        event: true,
        ..PLAIN
    },
    // What the storm is about, and not one boat.
    Asked {
        picture: picture!("storm"),
        text: "Bão tới gần, hàng trăm tàu cá nối đuôi nhau vào bến tránh gió.",
        see: "tàu cá vào bến tránh bão",
        nation: "",
        level: Level::Middle,
        slip: Some(Slip::Lacks),
        ..PLAIN
    },
    // It is only its name that says so.
    Asked {
        picture: picture!("ship"),
        text: "Chiếc tàu ngầm hạt nhân lặng lẽ rời quân cảng.",
        see: "tàu ngầm hạt nhân rời quân cảng",
        nation: "",
        level: Level::Hard,
        slip: Some(Slip::Title),
        from: "Nuclear submarine leaves the naval base (kênh Sea Power)",
        ..PLAIN
    },
    Asked {
        picture: picture!("accord"),
        text: "Đại diện Mỹ và Pháp ngồi vào bàn, ký thỏa thuận hợp tác về vũ trụ.",
        see: "đại diện Mỹ và Pháp ký thỏa thuận",
        nation: "Mỹ, Pháp",
        level: Level::Middle,
        slip: None,
        from: "NASA and CNES sign agreements (kênh Archive)",
        event: true,
        ..PLAIN
    },
    Asked {
        picture: picture!("titled"),
        text: "Con tàu sân bay rẽ sóng ngoài khơi.",
        see: "tàu sân bay trên biển",
        nation: "",
        level: Level::Middle,
        slip: Some(Slip::Words),
        ..PLAIN
    },
    // A line along the foot is cut away, and no fault of it.
    Asked {
        picture: picture!("banded"),
        text: "Con tàu sân bay rẽ sóng ngoài khơi.",
        see: "tàu sân bay trên biển",
        nation: "",
        level: Level::Middle,
        slip: None,
        ..PLAIN
    },
    // It stands for what nobody filmed, and is struck through.
    Asked {
        picture: picture!("shake"),
        text: "Sau nhiều năm, hai bên chính thức chấm dứt thỏa thuận hợp tác.",
        see: "hai nhà lãnh đạo tươi cười bắt tay nhau",
        nation: "",
        level: Level::Middle,
        slip: None,
        stands: Some(true),
        ..PLAIN
    },
];

/// The pictures one of which is to be chosen, by their places from one.
const SHOWN: [&[u8]; 12] = [
    picture!("plane"),
    picture!("square"),
    picture!("storm"),
    picture!("drawn"),
    picture!("control"),
    picture!("rocket"),
    picture!("sign"),
    picture!("airfield"),
    picture!("ship"),
    picture!("shuttle"),
    picture!("spacewalk"),
    picture!("propeller"),
];

/// What is said, which of them shows it, or none, and whether it is one of
/// the few asked a second time: whoever guesses guesses otherwise then.
const CHOICES: [(&str, usize, bool); 12] = [
    (
        "Máy bay trinh sát SR-71 màu đen bay nhanh gấp ba lần tiếng động.",
        1,
        true,
    ),
    (
        "Tàu con thoi hạ cánh, chiếc dù hãm bung ra phía sau đuôi.",
        10,
        false,
    ),
    // The right thing, at something else.
    (
        "Tàu con thoi rời bệ phóng, lửa phụt sáng cả bầu trời.",
        0,
        true,
    ),
    (
        "Phi hành gia mặc bộ đồ trắng ra ngoài trạm vũ trụ để sửa chữa.",
        11,
        false,
    ),
    ("Con tàu màu xám nằm yên trong cảng.", 9, false),
    // Another kind of the same thing.
    (
        "Tàu sân bay chở đầy tiêm kích trên boong rẽ sóng ngoài khơi.",
        0,
        true,
    ),
    ("Chiếc tàu ngầm nổi lên giữa vùng biển băng.", 0, false),
    (
        "Chiếc máy bay cánh quạt một động cơ đỗ trên sân, buồng lái mở.",
        12,
        true,
    ),
    // There is one, and it is drawn.
    (
        "Ảnh chụp thật, không phải hình vẽ, của xe tự hành trên sao Hỏa.",
        0,
        true,
    ),
    (
        "Tên lửa nằm ngang trên đường ray, chờ được dựng đứng lên.",
        6,
        false,
    ),
    (
        "Đường phố Seoul đông người vào một buổi tối mùa hè.",
        0,
        false,
    ),
    ("Khách đi bộ trên Quảng trường Đỏ giữa mùa lạnh.", 2, false),
];

/// The pictures to choose from.
pub fn shown() -> Vec<Vec<u8>> {
    SHOWN.iter().map(|one| one.to_vec()).collect()
}

/// What each is chosen for, and which is right: its place from one, or
/// nought where none is. The second time only the few.
pub fn choices(second: bool) -> Vec<(&'static str, usize)> {
    (CHOICES.iter())
        .filter(|(.., again)| !second || *again)
        .map(|(text, right, _)| (*text, *right))
        .collect()
}

/// Which test this is: marks of another are not held against those of this.
pub const EDITION: u32 = 2;
/// What is asked about the words to look for.
pub const WORDS: usize = 4;
/// All that is asked, each worth as much as another.
pub const WHOLE: usize = ASKED.len() + CHOICES.len() + WORDS;

/// What is asked: what a scene is to show, what it shows, and what is wrong
/// with that; nothing where it is right.
pub fn scenes() -> Vec<(Needed, Sheet, Option<Slip>)> {
    (ASKED.iter())
        .map(|one| {
            let needed = Needed {
                text: one.text.to_owned(),
                see: one.see.to_owned(),
                nation: one.nation.to_owned(),
                level: one.level,
                who: one.who.to_owned(),
                from: one.from.to_owned(),
                event: one.event,
                stands: one.stands,
                seconds: 6.0,
                ..Needed::default()
            };
            let sheet = Sheet {
                jpeg: one.picture.to_vec(),
                moments: vec![0.0],
            };
            (needed, sheet, one.slip)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_many_are_right_as_wrong_and_every_picture_is_one() {
        let scenes = scenes();
        let right = scenes.iter().filter(|(.., slip)| slip.is_none()).count();
        // Whoever says yes to all, or no, has half of them.
        assert!((right * 2).abs_diff(scenes.len()) <= 1);
        let twice = &scenes[scenes.len() - AT_ONCE..];
        assert!(twice.iter().filter(|(.., slip)| slip.is_none()).count() >= 3);
        for slip in [
            Slip::Kind,
            Slip::Deed,
            Slip::Drawn,
            Slip::Lacks,
            Slip::Occasion,
            Slip::Advert,
            Slip::Words,
            Slip::Title,
        ] {
            assert!(
                scenes.iter().any(|(.., held)| *held == Some(slip)),
                "{slip:?}"
            );
        }
        for (needed, sheet, _) in &scenes {
            assert!(sheet.jpeg.starts_with(&[0xff, 0xd8]) && sheet.jpeg.len() < 120_000);
            assert!(!needed.see.is_empty());
        }
        // As much as is asked about at once, and no less.
        assert!(crate::script::scenes(NARRATION).len() >= 14);
        assert_eq!(scenes.len() % AT_ONCE, 0);
        assert_eq!(WHOLE, 37);
        assert_eq!(choices(true).len(), 5);
        for (_, right) in choices(false) {
            assert!(right <= shown().len());
        }
    }
}
