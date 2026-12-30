# Chạy bộ đo

Trong một thư mục ngoài repo, gọi là `$T`:

1. `git clone --depth 1 https://github.com/dkaraush/tinyasr $T/tiny/src`, rồi `gzip -dk` cho `vi.tzf.gz` và `silero_vad.onnx.gz` trong `models/`. Kho nặng khoảng 2,6 GB.
2. `$T/nha/data/whisper-models/ggml-small.bin`: tải từ kho `ggerganov/whisper.cpp` trên Hugging Face.
3. `$T/data/`: `dev.tsv` và `audio/dev.tar.gz` (bung ra `dev/`) của `google/fleurs`, thư mục `data/vi_vn`.
4. Chép `docs/tinyasr/` vào `$T/may/`. Trong `cham/Cargo.toml` đổi `CONCAT` và `TINYASR` thành đường dẫn thật.
5. `mkdir $T/dai $T/kq`, rồi `python3 $T/may/ghep.py` (cần numpy): ghép 5 bài khoảng 5 phút, biết đúng giây mỗi câu bắt đầu.
6. Dựng `cham` bản release, với biến môi trường FFmpeg và ONNX Runtime như khi dựng app. Đặt `GGML_NATIVE=ON` để Whisper không bị chậm oan.
7. `LUONG=2 cham tiny $T $T/dai/bai*.wav`, rồi `cham whisper $T $T/dai/bai*.wav`. Whisper mất khoảng 15 phút.
8. `python3 $T/may/cham.py`: sai từ, lệch giờ, tốc độ.

Tên riêng: `GOI=ten.txt CUM=1 cham tiny …`, mỗi dòng một tên. `TEN=abc` để kết quả ra tên khác.

`cham.py` không tự đổi số thành chữ, nên xem thêm cột "cau khong so".

## Đo ngay trong app (bản 35)

Bài kiểm tra `the_readings_are_heard` của `concat-speech` (bị bỏ qua khi chạy thường) nghe 5 bài bằng đúng đường của app rồi ghi vào `$T/kq`. Để `vi.tzf.gz` và `silero_vad.onnx.gz` ở `$T`, đặt `CONCAT_TINY_HOME=$T`; thêm `CONCAT_TINY_NAMES=1` để đưa tên riêng. Xong thì chạy `cham.py`.
