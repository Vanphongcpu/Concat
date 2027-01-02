# Bàn giao bản 44

Soạn 02/01/2027. Chat mới đọc tệp này sau ba sổ (`LOI-DA-GAP.md`, `TIEN-DO.md`, `CAN-LAM.md`), nói ngắn sẽ làm gì rồi làm tiếp.

## Đang ở đâu

- Nhánh `claude/ban-21`. **Mã bản 44 đã viết xong và đã đẩy** (commit `6aa600f`). Chưa dựng bản Windows, chưa có link.
- Đạt với đúng mã này: 420 bài kiểm tra phần lõi, 373 bài phần app, app Linux biên dịch được.
- **Chưa làm**: chạy thử app thật (`thu_app.py`), thử cài trên Windows, đo bài thật bằng AI và YouTube thật.
- Bản 43 đã bỏ theo lời người dùng, nút và mã đã gỡ.

## Bản 44 là gì

Đi tiếp cách "Chia bài theo chuyện, ba mức hình" của bản 42. Ô tích vẫn **tắt sẵn**. Lý do và số đo: dòng 42, 44 ở `TIEN-DO.md`; từng lỗi và bài kiểm tra: mục "Đo bản 42 có tích" ở `LOI-DA-GAP.md`.

| Đổi gì | Ở đâu |
|---|---|
| Biết các nước cùng trong sự kiện, thôi loại oan vì cờ nước khách | `told_together` (`auto.rs`), `Needed.beside`, `against` (`gemini.rs`) |
| Người nói, tàu, phố được lấy ngày khác; bom đạn, thương vong phải đúng vụ | câu hỏi `harm`, `verdict`, `Verdict.other_day` (`gemini.rs`) |
| Cùng người, cùng tàu trở lại sau 3 đoạn, tối đa 3 lần | `up_already`, `in_the_way`, `BREATH`, `ONE_MOMENT` (`auto.rs`) |
| Đoạn khác của video đã dùng thay tấm chữ đứng liền nhau | `films_for_words`, `words_in_a_row` (`auto.rs`) |
| Nền tấm chữ rõ, mỗi hình lót tối đa 2 đoạn; hết thì nền mờ | `ground`, `stood_behind` (`auto.rs`), `stock::clear` |
| Không ngắt giữa từ ghép; hai tấm liền nhau không lặp chữ | `one_word` (`drawn.rs`), `assets/tu-ghep.txt`, `says_again` (`auto.rs`) |

Hai dòng cuối có tác dụng cả khi không tích. Các dòng trên chỉ khi tích.

Chỗ chưa chắc:
- `ONE_MOMENT` = 0,93 là số đoán. Cảnh lặp nhìn thấy rõ thì hạ xuống, loại oan vì giống thì nâng lên.
- Nền rõ chưa ai nhìn bằng mắt: xem chữ có dễ đọc không.
- `films_for_words` mới chỉ có bài kiểm tra cho phần chọn chỗ thay. Phần cắt, soát và thay chỉ được chạy thật trong bài thử app.

## Việc còn lại, theo thứ tự

1. Chạy `scripts/ci/thu-app/thu_app.py --exe <app> --out <thư mục> --minutes 12`, rồi `--review`, `--go-on`, `--bad-day`. Bài thứ hai trong lượt thường chạy có tích. Xem các dòng mới: "mức B quay dịp khác vẫn được dùng", "video thay tấm chữ", "nền tấm chữ rõ". Mở ảnh xem tấm chữ. Mục TinyASR có thể hỏng vì bản gỡ lỗi quá chậm, như bản 39 đến 42.
2. Hỏng thì sửa và ghi vào `LOI-DA-GAP.md`. Không nới bài thử.
3. Viết đoạn "Bản 44 (ngày/tháng/năm): ..." ở mục "Soát trước mỗi lần dựng". Chưa có đoạn này thì `soat_so.py` báo thiếu và GitHub không ra file cài. Chạy `python3 scripts/ci/soat_so.py`, `python3 scripts/locales.py --check`, rồi đẩy.
4. Dựng bản thử Windows từ nhánh này:
   `gh api -X POST repos/Vanphongcpu/Concat/actions/workflows/build-app.yml/dispatches -f ref=claude/ban-21`
   Lượt tới dự kiến là số 44 (thẻ `v0.2.14-thu-44`), xem lại số thật. Mất khoảng 55 phút. Đọc việc "thu / cài và chạy thử", đếm ĐẠT và HỎNG.
5. **Đạt mới gửi link.** Ghi kết quả vào sổ, đẩy.
6. Nhờ người dùng chạy bài Cuba và bài DFEE có tích, chấm như lần trước. Hơn bản 42 ở cả hai bài thì mới bàn việc tích sẵn hay ra bản chính.

Mong ở bài Cuba có tích: không quá 20 giây liền thiếu video, video trên 72 %, tấm chữ dưới 12 %, dùng được trên 65 %, không quá 27 phút. Đây là đích, không phải lời hứa.

## Người dùng đã dặn

- Được đẩy `claude/ban-21` và dựng bản thử Windows. Không đẩy `main`, không phát hành chính thức khi chưa đồng ý.
- Trả lời ngắn, tiếng Việt, dễ hiểu. Xong bước nào báo bước đó, nói rõ phần nào chưa thử.
- Người dùng hỏi thì chỉ trả lời, chưa sửa.

## Mẹo cho máy dựng

- Máy của chat mới là máy sạch: dựng môi trường theo `.claude/skills/run-concat`.
- Crate `concat` tốn khoảng 9 GB bộ nhớ khi biên dịch: chỉ một lượt một lúc, `-j2`, chạy nền, lần đầu lâu hơn. Dùng `CARGO_INCREMENTAL=0`, tắt thông tin gỡ lỗi.
- Biên dịch hỏng thì đừng thử app cũ (đã mắc ở bản 43).
- Không chạy `cargo fmt --all`; chỉ `rustfmt --edition 2024` trên tệp mình sửa.
- Chạy bài thử app trong mạng riêng (`unshare -n`, bật `lo`, `Xvfb`). Không chạy `thu_app.py` trên máy người dùng.
