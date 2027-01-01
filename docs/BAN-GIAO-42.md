# Bàn giao bản 42

Soạn 01/01/2027. Chat mới đọc tệp này sau ba sổ (`LOI-DA-GAP.md`, `TIEN-DO.md`, `CAN-LAM.md`), rồi nói ngắn cách làm trước khi viết mã.

## Đang ở đâu

- Bản mới nhất: **41**, nhánh `claude/ban-21`. Chưa dòng mã nào của bản 42 được viết.
- Bài Cuba, 30 đoạn, không có Gemini: 17 dùng được ngay (**57 %**), 7 nên sửa, 6 nên thay; 25 phút 43 giây; video 56 %, ảnh 24 %, tấm chữ 17 %, 1 trang báo.
- Người dùng đã xem và nói đăng được. **Giữ luật chọn cảnh của bản 31/41, không quay về bản 28.** `asker.story` vẫn tắt mặc định.
- 13 đoạn chưa đạt: 5 đoạn là tấm chữ (5, 8, 11, 13, 23), đoạn 15 vừa chữ khoét ảnh vừa tệp hỏng, còn lại 1, 3, 6, 10, 12, 14, 24.

## Việc phải làm

Mã ở `src/crates/concat/src/panes/footage/` (`auto.rs`, `script.rs`) và `src/crates/concat-host/src/` (`footage.rs`, `drawn.rs`, `motion.rs`, `gemini.rs`).

### A. Chọn cảnh (mỗi phần một commit, có dòng nhật ký riêng)

**A1. Một phút đầu chỉ có video và trang báo.** Không ảnh, không tấm chữ, bắt buộc với mọi bài. Đây là việc quan trọng nhất.
- Hằng số nay ở `script.rs`: `OPENS` 20 giây, `FRONT` 45 giây, và `front` còn bị giới hạn trong `EARLY` = 10 đoạn đầu. Cần một mốc 60 giây tính theo giờ bắt đầu của đoạn, không theo số đoạn.
- Nay chỉ là ưu tiên. Những chỗ vẫn lọt ảnh hay chữ vào đầu bài: `carded` (`Cards::Last`), `beside_a_page` (thêm ảnh cạnh trang báo dài), `of_the_whole`, `sooner_alike`, `borrow`, `pictured`, `symbols`; cảnh thay khi tải hỏng (`stand_in` trong `script.rs`); cảnh thay sau khi Claude soát (`script/mend.rs`). Tìm một chỗ chặn chung, rồi thử từng đường này.
- Thiếu thì nới dần: video đúng việc, trang báo, video cùng người hoặc cùng nơi, đoạn khác của một video đã đạt. Phim Pixabay, Pexels là video nên được dùng cho vật và khái niệm.
- Không còn video nào thì để trống và báo rõ đoạn nào, **không** tự chèn ảnh hay chữ. Đoạn khác vẫn làm tiếp.
- Trang báo tối đa 3 trang cả bài (`PAGES_MOST`), đừng để phút đầu thành toàn trang báo.

**A2. Kênh yêu thích đi trước.** Người dùng chọn kênh yêu thích vì **an toàn bản quyền**, không phải vì hình đẹp.
- Có cảnh đạt từ kênh yêu thích thì lấy, thiếu mới ra ngoài. Nay chỉ tìm song song với YouTube chung (`script.rs`, đoạn `asked.extend(... self.channels ...)`).
- Không bớt lượt hỏi các kênh này, không tự bỏ kênh nào.
- Vẫn phải đạt câu soát như cảnh khác: ưu tiên không có nghĩa là lấy cảnh sai.
- Lần đo 41: 80 lượt tìm trong kênh yêu thích, chỉ 2 trong 19 cảnh YouTube được dùng.
- Giao diện đánh dấu cảnh lấy từ kênh ngoài, và cảnh hãng khác in logo trong video của kênh yêu thích.

(Chuyển sang bản 43 theo trao đổi ngày 01/01/2027, xem BAN-43-THUAT-TOAN.md.) **A3. Video ghép nhiều cảnh thì cắt một cảnh bên trong**, không bỏ cả đoạn. Nay lý do loại `mixed` làm mất nhiều video của kênh yêu thích (một video VOV bị loại 5 lượt, CBS Miami 6 lượt). Nhớ luôn: video đã bị loại nhiều lần vì cùng lý do thì đừng thử lại hoài.

### B. Hình và chữ

**B1. Bỏ kiểu chữ khoét ảnh** (`Moving::Place` trong `motion.rs`). Người dùng: khó nhìn. Bỏ khỏi câu hỏi cho AI; dự án cũ có kiểu này vẫn phải mở được.

**B2. Tấm chữ luôn có hình phía sau.** Nay `under` trong `auto.rs` đòi `FITS + 15`, cao hơn ảnh đứng riêng, rồi còn qua `looked_over` lần nữa, nên thường không còn tấm nào. Nới cho ảnh nền; vẫn thiếu thì lấy khung của cảnh đã đạt trong bài, làm mờ và tối. Ảnh sai nước vẫn không được dùng.

**B3. Chữ trọn câu.** `laid_out` chia lời đọc ra nhiều tấm bằng `Card::split`, nên ra câu cụt. Câu AI viết gọn đã có trong kế hoạch mà bị bỏ ở đoạn 11, 13: tìm vì sao (`held_true`, hay `own` khi `head` rỗng).

**B4. Không cắt mất đầu, làm mờ logo.** Nay thấy logo thì `Crop::without` phóng to để đẩy logo ra.
- Cắt mà không phạm vào người thì vẫn cắt.
- Cắt sẽ mất đầu thì giữ khung hình, làm mờ đúng ô logo. Dải chữ đã làm mờ được (`softened`, `soft` trong `footage.rs`), cần thêm cho các góc.
- Logo đè lên mặt thì lấy chỗ khác hoặc video khác. Chữ chìm phủ giữa hình vẫn loại.
- Cảnh đã làm mờ thì mang dấu "nên xem lại".
- Làm mờ chỉ để đẹp, **không** để né bản quyền: kênh bị chặn vẫn bị chặn, không lấy về rồi che logo.
- Cảnh ông Hegseth (đoạn 14, video `LnGBP9Pvp7A`, kênh FOX6 Milwaukee) mất đầu: chưa rõ có phải do cắt logo không, soi rồi hãy kết luận.

**B5. Ảnh không đứng một mình quá lâu** (đoạn 28: một ảnh 13,7 giây). Có `STILL` = 9 giây, tìm đường nào vượt qua được.

### C. Lỗi và tiện ích

**C1. Tệp cảnh hỏng vì hai lệnh cắt ghi chung tệp tạm.** `encoded_to` (`footage.rs`) đặt tên tạm là `to.with_extension("part")`. Đoạn 15 có hai cảnh liền nhau cùng mã, cùng giây bắt đầu, nên hai lệnh ghi đè nhau: một lệnh báo `os error 2`, tệp còn lại không đọc được.
- Mỗi lệnh một tệp tạm riêng, và khóa theo tệp đích: ai tới sau thì chờ rồi dùng tệp đã có.
- Bỏ cảnh trùng trong cùng một đoạn (xem `laid_out`: `photos[nth % photos.len()]`).
- Đọc thử tệp trước khi dùng lại; hỏng thì cắt lại.

**C2. Kênh không giới hạn.** `CHANNELS` = 20, `AVOIDED` = 200 trong `script.rs`, `add_channel`. Nhiều kênh yêu thích thì hỏi xoay vòng giữa các đoạn. Khi tích "chỉ lấy từ kênh ưa thích" thì hỏi hết.

**C3. Nút "Xóa hết"** riêng cho kênh yêu thích và cho kênh cần tránh. Hỏi lại trước khi xóa, có nút lấy lại.

**C4. Bảng kênh cuối bài.** Nhật ký ghi tên kênh của từng cảnh, đạt hay loại, vì sao, có phải kênh yêu thích không. Cuối bài có bảng kênh bị loại nhiều nhất. Lần đo 41 có 35 trong 52 lượt loại không biết của kênh nào.

## Mong con số nào tốt lên

- Phút đầu: 0 giây ảnh, 0 giây tấm chữ.
- Dùng được ngay: trên 57 %, mong quanh 65 %, vì 6 đoạn hỏng do chữ và tệp được sửa.
- Tấm chữ: dưới 17 %, mong quanh 10 %.
- Cảnh từ kênh yêu thích: nhiều hơn 2 trong 19.
- Thời gian: không quá 30 phút.

Đo trên bài Cuba, dự án mới, **tắt khóa Google Gemini**, cùng hai model của shop như lần đo 41. Chấm đủ 30 đoạn, mỗi cảnh xem vài khung, và ghi riêng kết quả từng phần A1, A2, A3.

## Dễ vấp

- Bản 42 có ba thay đổi về chọn cảnh cùng lúc, trái luật "mỗi bản một thay đổi chính". Người dùng biết và chấp nhận khi giao việc này. Tách commit và nhật ký để lần ra được nếu điểm tụt.
- Thêm dòng chữ nào trên trang Theo kịch bản thì các nút bị đẩy xuống, phải dời tọa độ trong `scripts/ci/thu-app/thu_app.py`.
- Chờ mạng nằm ở `gap.rs` (bản 41). Lỗi mạng không được tính là cảnh bị loại.
- Chữ giao diện có 27 thứ tiếng: `python3 scripts/locales.py --check`.
- Không chạy `cargo fmt --all`: nó sửa lan sang mã vá và tệp không liên quan. Chỉ định dạng tệp mình sửa.
- Máy 15 GB: không chạy bài thử app, `cargo test -p concat` và lượt dựng cùng lúc.
- `thu_app.py` chỉ chạy trên máy dựng hay GitHub, **không bao giờ** trên máy người dùng: nó ghi đè cài đặt và khóa.
- TinyASR hỏng vì quá 300 giây ở bản gỡ lỗi trên Linux là chuyện đã biết; Windows mới là chỗ quyết định.
- Không gắn cứng tên model của shop trong mã. Tối đa 12 lệnh YouTube cùng lúc.

## Làm xong thì

1. Kiểm tra tự động cho từng việc; bài thử thường và bài dài (`--bad-day`) đạt.
2. Trong `clock.rs` đổi `EDITION` thành "bản 42"; thêm dòng 42 vào `TIEN-DO.md`; thêm đoạn "Bản 42 (ngày/tháng/năm): ..." vào `LOI-DA-GAP.md`; `python3 scripts/ci/soat_so.py` báo đủ.
3. Đẩy lên `claude/ban-21`, chạy "Build app" trên nhánh đó. Thử cài trên Windows đạt hết mới gửi link `v0.2.14-thu-42`.
4. Không đẩy `main`, không phát hành chính thức khi người dùng chưa đồng ý.

## Để sau bản 42

Lọc tốt hơn trước khi cắt (bản 41 xem 114 cảnh, loại 88, trong đó 35 vì trùng hình); phần loại cảnh sai của bản 32; clip bắt ông Maduro bị từ chối nhầm; bộ 100 cảnh chuẩn; hỏi rõ điều khoản với Anthropic trước khi phát hành rộng phần tự gọi Claude.
