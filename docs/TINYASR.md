# Gắn TinyASR vào app (việc của bản 35)

Tệp này đủ để một chat khác làm mà không cần hỏi lại. Người dùng đã chốt ngày 30/12/2026:

- Gắn TinyASR để nghe tiếng Việt, **giữ Whisper làm dự phòng**, không làm lại app.
- App **tự quét bản mới mỗi ngày**; có bản mới thì **hỏi người dùng trước**, không tự thay.

Chưa có dòng mã nào của việc này trong app. Các số dưới đây đo bằng chương trình riêng trên máy chủ Linux 4 nhân; **chưa thử trên Windows**.

## 1. Bắt đầu từ mã nào

- Lấy mã **bản 34**: nhánh `claude/ban-21`, commit `87ae23b` (thẻ `v0.2.14-thu-34`), hoặc mới hơn trên nhánh đó.
- **Đừng bắt đầu từ `main`**: lúc viết, `main` còn ở bản 31 (`e6330a9`), thiếu mã của 32, 33, 34.
- Nhánh `claude/tinyasr` chỉ thêm tệp này và `docs/tinyasr/`, không sửa gì của app. Gộp vào nhánh làm việc là được.
- Đẩy lên `main` là phát hành cho người dùng. Chưa thử xong thì không đẩy.
- Đọc `CAN-LAM.md` và `LOI-DA-GAP.md` trước, thêm việc này vào `CAN-LAM.md`.

## 2. Vì sao làm

| | Whisper Small (bản 34) | TinyASR |
|---|---|---|
| Bài thật 11 phút của người dùng: khác kịch bản | 311/2685 từ | 49/2685 từ |
| Như trên, bỏ 29 từ hai máy cùng nghe khác y như nhau (coi là người đọc nói khác chữ) | 282 (10,5 %) | 20 (0,7 %) |
| 5 bài ghép giọng FLEURS, 144 câu, 25 phút: sai từ | 21,3 % | 6,1 % |
| Giờ bắt đầu câu lệch quá 1 giây (5 bài ghép) | 23/144 | 4/144 |
| Giờ nghe bài 11 phút, cùng 2 luồng | 348 giây | 22 giây |
| Bộ nhớ cao nhất | 1124 MB | 242 MB |
| Tải về | 488 MB | 37 MB dữ liệu + 2 MB dò tiếng nói |

Trên bài thật, giờ bắt đầu câu của hai máy chênh không quá 0,7 giây ở 45/49 câu. Vậy lợi chính là **nhanh, nhẹ, phụ đề đúng**; việc này **không làm hình chọn đúng hơn**, đừng hứa như thế.

## 3. Nguồn, và ba cái bẫy

- Mã: `https://github.com/dkaraush/tinyasr`, commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84`, Apache 2.0, Rust, không phụ thuộc gì.
- Dữ liệu: `https://huggingface.co/TelegramMessenger/TinyASR`, commit `0b8ad96c026b90e3d47e20fa2b3d7b0c87a68239`.

| Tệp (`models/…`) | Byte | SHA-256 |
|---|---|---|
| `vi.tzf.gz` | 36 794 068 | `57435cb0ccc03aabd571b15fe550dcb5474f7abc75d4e7f541aaa7d5cf6d25fe` |
| `vi.tzf` sau khi bung | 41 179 177 | `6c4f2ad58ad6444bae8c636c98d0ed6ef8305f266bac5769d948dcb366ade31f` |
| `silero_vad.onnx.gz` | 1 936 861 | `4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13` |
| `silero_vad.onnx` sau khi bung | 2 204 103 | `f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31` |

Bẫy:

1. **Đừng dùng gói trên crates.io.** Bản 0.1.0 ở đó còn giấy phép GPL-3.0 và cũ hơn. Bản Apache 2.0 là ở GitHub.
2. **Đừng khai báo phụ thuộc kiểu `git = …`.** Kho đó nặng khoảng 2,6 GB vì chứa dữ liệu mọi thứ tiếng, máy dựng sẽ phải tải hết. Chép `src/`, `Cargo.toml`, `README.md`, `LICENSE` (khoảng 0,8 MB) vào repo như các gói trong `src/patches/`, ghi rõ commit, rồi khai báo bằng `path`. Tải kho bằng `git clone --depth 1`, chép xong thì xóa.
3. **Tệp nén ở GitHub và Hugging Face có mã kiểm tra khác nhau** dù ruột giống hệt (đã bung ra so). Lấy một nguồn là Hugging Face, và so bản mới cũ bằng mã của **tệp đã bung**.

Thêm TinyASR (Apache 2.0) và dữ liệu huấn luyện YODAS v3 (CC BY 3.0) vào `THIRD_PARTY_NOTICES.md`.

## 4. Gọi nó thế nào

Đoạn này đã chạy đúng trong `docs/tinyasr/cham/src/main.rs`:

```rust
let mut models = tinyasr::Models::load_file(vi_tzf, silero_onnx)?; // tệp đã bung, không phải .gz
models.set_threads(threads);
let mut run = tinyasr::Transcription::new(&models, "vi", 4)?;      // 4 là bề rộng tìm, mặc định của họ
run.set_context_phrases(&names, 0.0);                              // tên riêng; 0.0 là điểm mặc định 1.3
run.push(&pcm_16k_mono_f32);
run.finish();
for piece in run { for word in piece { /* word.text, word.start, word.end: giây */ } }
```

- Đọc âm thanh 16 kHz một kênh thì dùng luôn `read_16k` có sẵn.
- Số luồng giữ như Whisper: chừa 2 luồng cho app.
- Cờ hủy: đẩy từng khúc (ví dụ 10 giây) rồi lấy đoạn ra, kiểm tra cờ giữa các khúc.
- Mã của họ có thể `panic` với tệp hỏng. Vẫn chạy trong tiến trình riêng (`apart.rs`) như phụ đề hiện nay để không kéo sập app.

## 5. Chỗ phải sửa trong app

Tên hàm theo bản 34.

1. `concat-speech/src/tinyasr.rs` (mới, theo khuôn `parakeet.rs`): `ID = "tinyasr-vi"`, `covers` chỉ `"vi"`, `installed`, `download`, `delete`, `sources`, `recognise`. Để sau một `feature`, bật ở `concat/Cargo.toml`.
2. `concat-speech/src/transcribe.rs`: `is_fast`, `fast_installed`, `fast_hears`, `fast_model_status`, `run_fast` đang viết riêng cho Parakeet. Mở rộng cho hai bộ. Nhớ `download_model`, `model_sources`, `delete_model` và bài thử đếm số dòng trong Cài đặt.
3. `TranscribeRequest`: thêm `#[serde(default)] pub hints: Vec<String>` cho tên riêng. Cấu trúc này đi qua tiến trình riêng và được tạo ở `captions.rs`, `footage/script.rs`, `concat-api`, `kokoro/mod.rs`.
4. `concat/src/panes/footage/script.rs`, hàm `hear`: **đang chọn bộ nghe bằng dung lượng lớn nhất** (`max_by megabytes`). TinyASR nhỏ nên sẽ **không bao giờ được chọn** nếu quên sửa. Luật mới: bài tiếng Việt và đã có TinyASR thì dùng nó; không thì như cũ.
5. Cùng tệp, hàm `listen`: đưa tên riêng của kịch bản vào `hints`. **TinyASR báo lỗi hoặc `script::timed` trả về `None` thì chạy lại bằng Whisper nếu có**, và ghi vào nhật ký.
6. `settings.rs`: tên và ghi chú của dòng TinyASR, cho mọi tệp trong `locales/`. Câu `footage.voiceNoModel` đang bảo tải "Small", sửa thành tải TinyASR.
7. Bài không phải tiếng Việt: giữ nguyên như cũ.

### Tên riêng

Đưa trước tên trong kịch bản sửa được lỗi thật: "My Walk", "Mike Wars", "Wash" về "Mike Waltz"; "Warrington" về "Washington"; "Donroy" về "Donroe"; "Đỗ Hồng Việt" về "Đỗ Hùng Việt"; "Tây Ban Cầu" về "Tây Bán Cầu". Có một lỗi mới: "lương tri" thành "lương thi".

- Cách lấy tên lúc thử: cụm từ viết hoa **không** đứng đầu câu. Đây là luật chung; **không viết cứng tên nào vào mã**.
- Cách đó còn lẫn vài từ lẻ ("Hội", "Đại", "Mọi"). Nên chỉ giữ cụm từ hai chữ trở lên, hoặc từ lẻ không phải âm tiết tiếng Việt, rồi đo lại.
- Tên chỉ giúp nghe đúng. Khi người dùng nói khác kịch bản thì phải chép theo lời nói.

### Giờ từng từ

TinyASR báo **sớm khoảng 0,25 giây** ở đầu câu. Bù xong, câu lệch quá 0,5 giây là 12/144 (Whisper 56/144).

- Thử `words::settle` có sẵn trước: nó sinh ra để sửa đúng lỗi này của Parakeet, bằng cách dời từ tới chỗ tiếng nói thật sự bắt đầu.
- Đo lại. Còn sớm đều thì mới cộng thêm một số cố định. **Đừng làm cả hai mà không đo**, dễ thành bù hai lần.

## 6. Tự quét bản mới mỗi ngày

Cập nhật **dữ liệu** không cần làm lại app. Cập nhật **mã** (thư viện Rust) thì phải ra bản app mới.

1. Mỗi ngày một lần, khi app mở và không chạy bài nào. Nhớ ngày đã quét (đã có `shop::today()`). Mất mạng thì im lặng, hôm sau quét lại.
2. Gửi yêu cầu `HEAD` tới `https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/vi.tzf.gz`, **không tự đi theo chuyển hướng**. Trả về 302 kèm `x-linked-etag` (SHA-256 của tệp), `x-linked-size`, `x-repo-commit`. Đã thử, có đủ. Trùng mã đang dùng thì thôi. Không gửi thông tin gì của người dùng hay máy.
3. Khác mã: tải ngầm về **thư mục khác**, theo đúng commit trong `x-repo-commit`, kiểm tra kích thước và SHA-256, rồi bung ra. Ruột trùng bản đang dùng thì chỉ ghi nhớ mã mới, không hỏi.
4. Mở thử. Bản mới có thể dùng khuôn tệp mà mã trong app chưa hiểu: hiện thư viện đọc `TZF1` tới `TZF7`, tệp tiếng Việt là `TZF7`. Khuôn lạ thì thư viện trả lỗi. Khi đó giữ bản cũ, báo một lần: "Có bản mới nhưng cần cập nhật app".
5. Cho cả hai bản nghe **cùng một đoạn mẫu kèm lời đúng**. Bản mới sai nhiều từ hơn hoặc lệch giờ hơn thì bỏ, không hỏi.
6. Không kém thì **hỏi người dùng**: "Có bản nghe tiếng Việt mới. Thử trên đoạn mẫu: bản đang dùng sai X từ, bản mới sai Y từ." Nút **Cập nhật** và **Để sau**. "Để sau" thì không hỏi lại về đúng bản đó.
7. Chỉ thay khi không có bài nào đang chạy. **Giữ bản cũ**, có nút quay về. Bản mới lỗi khi chạy thật thì tự quay về bản cũ và báo người dùng.
8. Trong Cài đặt: ngày của bản đang dùng, lần quét gần nhất, nút **Quét ngay**.

Đoạn mẫu: khoảng một phút giọng Việt có lời đúng, được phép phân phối. FLEURS (CC BY 4.0) dùng được, ghi nguồn. **Không đưa giọng hay kịch bản của người dùng vào repo**, repo này công khai.

Lần tải đầu thì dùng bản đã ghim ở mục 3, không lấy bản mới nhất chưa thử.

## 7. Đo lại

`docs/tinyasr/` là bộ đã dùng, cách chạy ở `docs/tinyasr/CHAY.md`. Đạt khi:

- Trong app, 5 bài ghép: sai từ không quá 6,5 %, câu lệch quá 1 giây không nhiều hơn 6/144.
- Bài tiếng Việt chọn TinyASR kể cả khi có Whisper Small; tiếng Anh chọn như cũ.
- Xóa hay làm hỏng tệp TinyASR thì tự về Whisper, có ghi nhật ký; không có cả hai thì chia giờ theo ước lượng như cũ, không treo.
- Hủy giữa chừng dừng ngay.
- Quét cập nhật, thử với máy chủ giả: không có gì mới; có bản tốt hơn; bản kém hơn; tệp hỏng; khuôn lạ; mất mạng; người dùng chọn Để sau; quay về bản cũ.
- Mọi bài kiểm tra cũ và bài thử trên Windows đạt. Trên Windows xem riêng: đường dẫn có dấu tiếng Việt, và máy không có AVX-512.
- Người dùng chạy bài thật rồi mới coi là xong.
