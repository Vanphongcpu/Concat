# Đọc trước khi sửa

**Nhánh mới nhất là `claude/ban-21`, không phải `main`.** Lấy nhánh đó về trước (`git fetch origin claude/ban-21`). Đổi sang nhánh khác thì sửa dòng này.

Đọc ba sổ:

- [docs/LOI-DA-GAP.md](docs/LOI-DA-GAP.md): lỗi đã gặp ở Kho cảnh và cách tránh. Gặp lỗi mới thì ghi thêm.
- [docs/TIEN-DO.md](docs/TIEN-DO.md): đã làm đến bản nào, kết quả đo từng bản.
- [docs/CAN-LAM.md](docs/CAN-LAM.md): việc chưa làm và các luật dựng hình người dùng đã dặn.

Làm bản 43 thì đọc thêm [docs/BAN-43-THUAT-TOAN.md](docs/BAN-43-THUAT-TOAN.md): thuật toán chọn hình mới đã bàn với người dùng.

## Cách làm việc

1. Trước khi sửa, nói với người dùng: đang ở bản mấy, bản nào đã đo và kết quả ra sao, lỗi cũ nào liên quan, định đổi gì.
2. Người dùng hỏi thì chỉ trả lời, chưa sửa gì.
3. Mỗi bản chỉ một thay đổi chính về cách chọn hình, ghi trước mong con số nào tốt lên. Sửa lỗi nhỏ đi kèm thì được.
4. Đo xong bản này trên bài thật mới làm bản sau. Mốc so là bản 28: 61 % đoạn dùng được ngay. Kém hơn thì bàn với người dùng việc quay lại.
5. Lỗi đã sửa phải có bài kiểm tra tự động, hoặc ghi rõ vì sao không có. Không bỏ hay nới bài kiểm tra để cho đạt.
6. Báo thật: đã kiểm tra gì, chưa kiểm tra gì. Bài thử đạt chưa có nghĩa là hình chọn đúng.
7. Trước **mọi** lần dựng, kể cả bản thử: soát mục "Soát trước mỗi lần dựng" trong LOI-DA-GAP.md và cập nhật cả ba sổ. Người dùng đồng ý mới dựng bản chính thức từ `main`.

GitHub tự chặn: kiểm tra mã hỏng hoặc sổ thiếu thì không ra file cài (`.github/workflows/kiem-tra.yml`). Soát sổ trước ở máy: `python3 scripts/ci/soat_so.py`.

Kho này công khai: không ghi khóa hay thông tin riêng vào tệp nào.

Gốc Cargo là `src/`. Cách dựng và mở app: `.claude/skills/run-concat`.
