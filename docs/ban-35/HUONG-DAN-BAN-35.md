# Bàn giao: tấm chữ cho bản 35

Chỉ sửa **phần tấm chữ**. Không viết lại app, không đụng khâu tìm phim, giọng đọc hay bộ cài.
Đưa cả thư mục này cho Claude hoặc người làm bản 35, kèm câu: *"Làm theo HUONG-DAN-BAN-35.md, từng bước một, chưa đẩy lên GitHub."*

Số dòng dưới đây là của **mã bản 32**. Nếu làm trên bản 33, 34 thì tìm theo **tên hàm**, và xem chỗ đó đã được sửa chưa trước khi sửa tiếp.

| Tệp trong gói | Là gì | Đã thử chưa |
|---|---|---|
| `5-kieu.mp4` | Video mẫu, dựng bằng đúng mã trong gói | Đã xem từng kiểu |
| `ma-nguon/tam-chu.html` | Hình dáng và chuyển động của 5 kiểu | Đã chạy, cả chữ dài tối đa và ảnh dọc |
| `ma-nguon/to-khung.html` | Xếp 8 khung hình vào một lần chụp | Đã chạy |
| `ma-nguon/thu.py` | Vẽ thử ngoài app bằng Edge và ffmpeg | Đã chạy |
| `ma-nguon/mau/*.json` | Chữ của 5 mẫu | Đã chạy |
| `ma-nguon/motion.rs` | Mã Rust đưa vào app | **Chưa biên dịch**: máy viết gói này không có Rust |
| Các đoạn Rust trong tài liệu này | Chỗ nối vào mã cũ | **Chưa biên dịch**, có thể phải chỉnh nhỏ |

---

## 1. Vì sao bản 32 ra như vậy

Số đo từ nhật ký một bài thật của bản 32: **13/13 đoạn tấm chữ không có ảnh** (`over None`), chữ chiếm **39,7 %** thời lượng, trong khi mức đã chốt là 10 %. App **có** tìm ra ảnh, mỗi lượt 5 đến 15 tấm, rồi bỏ hết.

| Thấy gì | Vì sao | Ở đâu |
|---|---|---|
| Có ảnh mà bị bỏ | App đặt ảnh lên khung đen 16:9 trước khi đưa AI soi, nên ảnh không phải 16:9 có viền đen hai bên. AI lại được dặn: thấy viền đen hai bên thì báo `boxed`, và `boxed` là loại. Trong 5 ảnh bị loại có ghi lý do, 4 ảnh ghi "a narrow picture". *Suy ra từ mã và nhật ký, chưa chạy thử riêng để chứng minh.* | `look.rs` `strip`, `fitted` (111–165); `gemini.rs` `verdict` (4630) |
| Đoạn trên 7 giây luôn mất ảnh | Mã chia đoạn thành nhiều phần rồi gọi `carded(card, None)`: chữ không bao giờ được kèm ảnh, kể cả khi đã có ảnh đạt | `auto.rs` `laid_out` (1542) |
| Chân dung đúng người vẫn bị bỏ | Có ảnh 95 điểm bị loại vì "another country": cảnh cần ở nước này, ảnh chụp người đó ở nước khác | `gemini.rs` `against` |
| Không biết vì sao mất ảnh | Ảnh dưới 60 điểm bị bỏ mà không ghi nhật ký | `auto.rs` `under` (`fit.fit >= FITS + 15`) |
| Chữ cụt, vô nghĩa | Tấm chữ AI viết bị loại (quá dài, danh sách thiếu ý, hoặc khâu `true_to` lỗi mạng thì **mọi** tấm bị bỏ) là app lấy lời đọc cắt vụn thay vào | `auto.rs` `trued` (2523), `carded` (2565) |
| Có 3 kiểu mà chỉ ra 1 | Kiểu danh sách cần có `head`; lời đọc cắt vụn không bao giờ có `head`. Kiểu con số cần chữ chính từ 18 ký tự trở xuống và có số. Còn lại rơi hết vào `Over` | `drawn.rs` `Shape::of` (864) |
| Nền xanh trống | `Over` mà không có ảnh thì tô nền tối | `drawn.rs` `written` |

**Tóm lại:** kiểu chữ không phải lỗi chính. Thêm 5 kiểu mới mà không sửa các chỗ trên thì vẫn ra nền trống. Vì vậy phải làm **bước 1 trước**.

---

## 2. Bước 1: cho ảnh quay lại

### 1a. Không tự thêm viền đen (`look.rs`)

Thêm hàm này cạnh `strip`:

```rust
/// One photograph as it is, its own shape kept and nothing put around it.
pub fn still(picture: &Frame) -> Option<Sheet> {
    const LONG: f64 = 640.0;
    let (wide, high) = (f64::from(picture.width()), f64::from(picture.height()));
    let scale = LONG / wide.max(high);
    let even = |side: f64| ((side * scale / 2.0).round() as u32 * 2).max(2);
    let small = fitted(picture, even(wide), even(high))?;
    Some(Sheet {
        jpeg: concat_media::jpeg(&small, 5).ok()?,
        moments: vec![0.0],
    })
}
```

Trong `auto.rs`, hàm `under` (khoảng dòng 2690), đổi:

```rust
&& let Some(sheet) = look::strip(&[(0.0, frame)])   // cũ
&& let Some(sheet) = look::still(&frame)            // mới
```

Hai chỗ gọi `strip` khác (2058, 4396) soi cảnh phim, giữ nguyên. Nếu ở đó có ảnh tĩnh đi qua (`spare.still()`) thì ảnh tĩnh cũng dùng `still`.

Ảnh dọc không cần loại nữa: `tam-chu.html` tự đặt cả ảnh ở một bên và lấy chính ảnh đó làm mờ làm nền.

### 1b. Đoạn dài vẫn giữ ảnh (`auto.rs`, `laid_out`)

Chỉ phần đầu là chữ, các phần sau là ảnh. Vừa có ảnh, vừa bớt chữ, vừa hết cảnh lời đọc bị cắt vụn.

```rust
fn laid_out(card: Card, said: Option<Card>, photos: &[Video], seconds: f64) -> Vec<Details> {
    let count = parts(seconds);
    let each = seconds / count as f64;
    if count == 1 {
        return vec![carded(card, photos)];
    }
    if photos.is_empty() {
        // Như cũ: không có ảnh nào thì mọi phần là chữ. Bước 4 làm cho việc này hiếm đi.
        let words = said.unwrap_or_else(|| card.clone()).split(count);
        return words.into_iter().map(|card| carded(card, &[])).collect();
    }
    let first = (card.fitted(each))
        .or_else(|| said.and_then(|said| said.split(count).into_iter().next()))
        .unwrap_or(card);
    let mut laid = vec![carded(first, photos)];
    // Ảnh khác trước, hết mới dùng lại ảnh đầu.
    laid.extend((1..count).map(|nth| Details::kept(photos[nth % photos.len()].clone())));
    laid
}
```

`of_words` phải đổi theo, vì có ảnh thì chỉ một phần là chữ: `seconds / parts(seconds) as f64`. Soát lại chỗ trừ và cộng `self.words()` trong `carded`.

### 1c. Chân dung không bị loại vì nơi chụp (`gemini.rs`, `against`)

```rust
let portrait = !scene.event && !scene.who.is_empty();
if !portrait && (!place.is_empty() && !ours(&place) || place.is_empty() && far) {
    wrong.push("another country");
}
```

Khâu soát đúng người, đúng sự kiện vẫn giữ nguyên. Ảnh khác dịp chỉ dùng làm chân dung, không để người xem tưởng là lúc họ đang nói câu đó.

### 1d. Ghi lý do bỏ ảnh (`auto.rs`, `under`)

Khi một đoạn không còn ảnh nào, ghi điểm cao nhất và lý do. Không có dòng này thì lần sau lại phải đoán.

---

## 3. Bước 2: thêm 5 kiểu mới

### Cách chạy

App đã dùng Edge để chụp trang báo, nên không cần cài thêm gì:

1. Ghi chữ và ảnh vào `tam-chu.html`.
2. Edge chụp 8 khung một lần, 4 cửa sổ ẩn cùng lúc.
3. ffmpeg tách ra bằng `untile=1x8` thành phim 30 khung/giây.

### 2a. Chép tệp

```
ma-nguon/motion.rs       → src/crates/concat-host/src/motion.rs
ma-nguon/tam-chu.html    → src/crates/concat-host/src/motion/tam-chu.html
ma-nguon/to-khung.html   → src/crates/concat-host/src/motion/to-khung.html
```

Thêm `pub mod motion;` vào `lib.rs` của `concat-host`. Phông Anton và Be Vietnam Pro đã có trong `concat-text/fonts`.

### 2b. Nối vào `drawn.rs`

Thêm một loại tấm vào `enum Card`:

```rust
/// One that moves, over photographs; see motion.rs.
Moving(crate::motion::Moving),
```

Rồi thêm nhánh ở những hàm sau (trình biên dịch sẽ chỉ ra chỗ còn thiếu):

```rust
// fitted: quá dài thì bỏ cả tấm, không cắt chữ
Card::Moving(card) => (card.whole() && read(&card.read()) <= seconds + 0.6).then(|| self.clone()),
// told
Card::Moving(card) => card.told(),
// screens
Card::Page { .. } | Card::Struck {} | Card::Moving(_) => Vec::new(),
```

Hàm `film` nhận nhiều ảnh (`photos: &[PathBuf]`) thay cho `photo: Option<&Path>`. Các kiểu cũ dùng `photos.first().map(PathBuf::as_path)`. Nhánh mới:

```rust
Card::Moving(card) => {
    let with = browser().ok_or("there is no browser on this machine")?;
    let (inputs, filter) =
        crate::motion::film(&film.folder, &with, card, photos, seconds, lines, stop)?;
    film.inputs = inputs;
    film.filter = filter;
}
```

Mở rộng `photographed` có sẵn, đừng viết hàm chụp thứ hai:

```rust
fn photographed(with: &Path, html: &Path, to: &Path, stop: &AtomicBool) -> Result<(), String> {
    photographed_at(with, html, "", PAGE, DENSE, to, stop)
}

pub(crate) fn photographed_at(
    with: &Path, html: &Path, part: &str, size: (u32, u32), dense: u32,
    to: &Path, stop: &AtomicBool,
) -> Result<(), String> {
    // Thân hàm cũ, đổi đúng bốn chỗ:
    //  1. DENSE thành dense
    //  2. PAGE.0, PAGE.1 thành size.0, size.1
    //  3. ngay trước args.push(address.into()): address.push_str(part);
    //     (part bắt đầu bằng '#', phải nối SAU bước đổi '#' thành %23)
    //  4. `whole` hiện chỉ nhận đuôi PNG. Nhận thêm đuôi JPG:
    //     told.ends_with(&[0xff, 0xd9]) || told.ends_with(&[b'I', b'E', b'N', b'D', 0xae, 0x42, 0x60, 0x82])
}
```

Quên chỗ 4 thì app chờ đủ 45 giây mỗi lần chụp rồi báo lỗi.

### 2c. Một tấm giữ được nhiều ảnh (`footage.rs`)

Kiểu 7 cần 2 ảnh, kiểu 9 dùng 1 đến 4. Trong `struct Still`:

```rust
/// More photographs under the same words, after `url`.
#[serde(default)]
pub more: Vec<String>,
```

- `carded(card, photos: &[Video])` trong `auto.rs`: ảnh đầu vào `url`, các ảnh sau vào `more`, tính cả `more` vào mã `video.id`.
- `drawn(...)` trong `footage.rs`: tải `url` và `more` bằng `stock::kept`, bỏ tấm nào tải lỗi.
- Không đủ `card.least()` ảnh thì dùng kiểu thay thế ở mục 2e, không vẽ nền trống.
- Dự án cũ vẫn mở được nhờ `serde(default)`. App bản cũ sẽ không mở được dự án có tấm kiểu mới.

### 2d. Dặn AI chọn kiểu (`gemini.rs`, `planned_at`)

Thêm vào phần mô tả `"card"`:

```
- "card" còn có 5 kiểu dưới đây. Ưu tiên chúng khi đoạn hợp, không hợp thì dùng said, lines, dates như trên. Hai tấm gần nhau
  không cùng một kiểu.
  "place": đoạn mở ra một NƠI. "word" tên nơi (tối đa 14 ký tự), "main" chuyện gì ở đó (tối đa 60), "mark" cụm quan trọng, chép y từ main.
  "speaker": một người CÓ TÊN phát biểu, tóm ý. "word" tên (tối đa 30), "lead" chức vụ (tối đa 40), "main" ý họ nói (tối đa 80).
  "sides": HAI BÊN trái ngược nhau trong chính đoạn này. "sides": đúng hai mục {"name" tối đa 14, "says" tối đa 44}. Chỉ so sánh
  hay cùng làm một việc thì KHÔNG dùng. Không dùng khi một bên là Việt Nam.
  "beats": 2 đến 4 thứ kể dồn dập. "beats": từng mục {"lead" tối đa 18, có thể trống; "main" tối đa 22}.
  "quote": lời nói NGUYÊN VĂN. "main" chép đúng từng chữ trong lời đọc (tối đa 130), "mark" cụm quan trọng chép y từ main,
  "word" người nói, "tail" nói ở đâu, ngày nào. Lời đọc chỉ tường thuật lại thì dùng speaker, không dùng quote.
  Mỗi trường phải là câu hay cụm trọn nghĩa. Không vừa số ký tự thì viết lại cho ngắn, không cắt ngang.
```

Trong lược đồ JSON thêm `word`, `mark` (chuỗi), `sides`, `beats` (danh sách), **không bắt buộc**. Chỗ đọc câu trả lời, thêm trước nhánh `_ => None`:

```rust
"place" => Some(Card::Moving(Moving::Place {
    word: line(&entry, "word", 40),
    under: line(&entry, "main", 120),
    mark: line(&entry, "mark", 80),
})),
"speaker" => Some(Card::Moving(Moving::Speaker {
    name: line(&entry, "word", 60),
    role: line(&entry, "lead", 80),
    says: line(&entry, "main", 160),
    day: String::new(),
    news: Vec::new(),
})),
"sides" => {
    let side = |nth: usize| {
        let one = &entry["sides"][nth];
        (line(one, "name", 40), line(one, "says", 90))
    };
    Some(Card::Moving(Moving::Sides { left: side(0), right: side(1) }))
}
"beats" => Some(Card::Moving(Moving::Beats {
    beats: (entry["beats"].as_array().into_iter().flatten())
        .map(|one| (line(one, "lead", 40), line(one, "main", 50)))
        .collect(),
})),
"quote" => Some(Card::Moving(Moving::Quote {
    says: line(&entry, "main", 260),
    mark: line(&entry, "mark", 120),
    by: line(&entry, "word", 80),
    source: line(&entry, "tail", 80),
})),
```

Giới hạn trong `line(...)` cố ý rộng hơn lời dặn, để `whole()` thấy được là quá dài và bỏ, thay vì lặng lẽ cắt.

Riêng `quote`, kiểm bằng mã: `footage::heard(says)` phải nằm liền một mạch trong `footage::heard(lời đọc)`. Không khớp thì chuyển thành `speaker`.

**Dải tin chạy của kiểu 6:** để trống lúc AI viết. App tự điền sau, chỉ từ những tấm đã qua `true_to` ở đầu bài. Đừng cho AI viết, vì số và ngày ở đó không có trong đoạn nên không soát được. Để trống thì mẫu tự ẩn dải.

### 2e. Tìm ảnh cho từng kiểu và kiểu thay thế

| Kiểu | Cần ảnh gì | Thiếu ảnh thì |
|---|---|---|
| 5 Ảnh trong chữ | 1 ảnh ngang của đúng nơi đó, nhiều chi tiết, sáng | Tấm `Said` cũ trên ảnh khác |
| 6 Bản tin | 1 ảnh đúng người nói | Kiểu 11 nếu là lời nguyên văn, không thì `Said` |
| 7 Hai phe | 2 ảnh, mỗi bên một ảnh | Kiểu 11, không thì `Said` |
| 9 Dồn dập | Tốt nhất mỗi ý một ảnh | Dùng chung một ảnh cho cả tấm |
| 11 Lời nói | 1 ảnh của người nói hoặc nơi được nói tới | Khung hình lấy từ phim của bài |

Kiểu 7 và 9: gọi `under` riêng cho từng bên hay từng ý, với bản sao của `Open` đã đổi `task.see` và `task.who`. Gọi một lần chung thì dễ ra ảnh của cùng một bên.

---

## 4. Bước 3: không để chữ cụt, không để nền trống

1. `trued`: khi `true_to` **lỗi mạng**, hỏi lại một lần. Hiện giờ lỗi là coi mọi tấm đều sai.
2. Khi tấm chữ của AI bị loại, hỏi lại riêng đoạn đó một lần kèm lý do ("dài 52 ký tự, tối đa 44"), rồi mới tính đến lời đọc cắt sẵn.
3. Không có ảnh nào đạt thì lấy một khung từ phim đã đặt trong bài, làm mờ, làm nền. Nền trống là cách cuối cùng.
4. Giữ các mức đã chốt: chữ tối đa 10 % thời lượng, mỗi tấm tối đa 7 giây, không có tấm chữ trong 45 giây đầu, không quá hai tấm vẽ liền nhau. Đếm trên cả dãy cảnh cuối cùng, không đếm riêng từng đoạn.

---

## 5. Thử thế nào

**Ngoài app**, cần Windows có Edge, Python và ffmpeg. Bỏ 7 ảnh của bạn vào một thư mục, đặt tên như trong tệp `.json`, chép ba phông từ `src/crates/concat-text/fonts` vào thư mục khác, rồi:

```powershell
python thu.py mau/kieu-07.json thu-muc-anh thu-muc-phong ra.mp4
```

Đo trên một máy 8 nhân: tấm 4,4 giây (132 khung) vẽ mất **khoảng 11 đến 17 giây**, chậm hơn khi máy đang bận. Bài 5 phút có chừng 7 tấm thì thêm khoảng 1 đến 2 phút, nên vẽ song song lúc đang tải phim.

**Trong app:** thêm 5 kiểu vào bài kiểm tra sẵn có `cards_are_drawn` (`footage.rs`), và viết thêm các bài này:

- [ ] Ảnh dọc và ảnh 4:3 qua `look::still` không có viền đen.
- [ ] Đoạn 20 giây có ảnh: phần đầu là chữ **có ảnh**, các phần sau là ảnh.
- [ ] Chân dung chụp ở nước khác được nhận; ảnh sự kiện ở nước khác vẫn bị loại.
- [ ] Kiểu 7 chỉ có 1 ảnh thì đổi kiểu, không vẽ nền trống.
- [ ] Chữ quá dài thì bỏ cả tấm, không cắt.
- [ ] `quote` không đúng nguyên văn thì thành `speaker`.
- [ ] Bấm dừng lúc đang chụp: Edge tắt, thư mục tạm được xóa.
- [ ] Dự án làm bằng bản 32 vẫn mở được.

**Đạt khi**, trên đúng bài đã đo ở bản 32: mọi tấm chữ có ảnh (bản 32 là 0/13), chữ tối đa 10 % (bản 32 là 39,7 %), có từ 3 kiểu trở lên, không tấm nào cụt câu.

---

## 6. Chép vào `docs/LOI-DA-GAP.md`

| Thấy gì | Vì sao | Cách làm đúng |
|---|---|---|
| 13/13 tấm chữ không có ảnh (bản 32) | Ảnh bị app thêm viền đen lúc soi rồi bị loại vì viền đen; đoạn trên 7 giây luôn vẽ chữ không ảnh | Soi ảnh đúng khổ của nó (`look::still`); chữ luôn được đưa kèm ảnh |
| Có 3 kiểu mà chỉ ra 1 (bản 32) | Tấm AI viết bị loại, lời đọc cắt vụn thay vào không có tiêu đề nên luôn rơi vào một kiểu | Hỏi lại AI kèm lý do; lời đọc cắt sẵn là cách cuối |
| Chữ đo ra quá nhỏ (lúc làm mẫu) | Đo bề rộng khi chữ đang phóng to | Tắt chuyển động rồi mới đo |

Cập nhật thêm `docs/TIEN-DO.md`. **Chưa đẩy lên `main`** khi chưa soát hết mục "Soát trước mỗi lần dựng" và chưa được đồng ý. Kho công khai: không đưa `5-kieu.mp4` và ảnh báo lên đó.
