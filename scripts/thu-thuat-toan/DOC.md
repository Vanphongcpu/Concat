# Thử thuật toán chọn cảnh không cần cài app

Chạy lại việc "đoạn nào lấy cảnh nào" trên dữ liệu đã ghi, không cần mạng, không tốn token. Công cụ dịch thẳng tệp
`src/crates/concat/src/panes/footage/auto/dealing.rs` mà app đang dùng, nên cách `app` ở đây đúng là cách của app.

```
python3 -X utf8 scripts/thu-thuat-toan/thu.py nhap BAN-GHI.jsonl         # một lần app chạy thật
python3 -X utf8 scripts/thu-thuat-toan/thu.py nhap-filmora 02-Tung-canh.csv
python3 -X utf8 scripts/thu-thuat-toan/thu.py nhap-bao-cao Kiem-tra-test-42.md
python3 -X utf8 scripts/thu-thuat-toan/thu.py chay --trang so.html       # mọi cách trên mọi bài, kèm trang chấm giấu tên
python3 -X utf8 scripts/thu-thuat-toan/thu.py gia-lap --muc nhu-ban-42   # bài gieo, để soi thuật toán
python3 -X utf8 scripts/thu-thuat-toan/thu.py ban                        # bản đã chạy thật hỏng vì đâu
```

Cần Python 3.9+ và Rust. Thử riêng bộ này: `python3 -m unittest discover -s scripts/thu-thuat-toan`.

## Kho dữ liệu

`kho-thu/` ở gốc kho mã, git bỏ qua vì có lời đọc của người dùng mà kho mã công khai. Giữ bản sao ở nơi riêng.

- App ghi mỗi lần tự chọn cảnh vào `ban-ghi/*.jsonl` trong thư mục dữ liệu của app, giữ 40 lần sau cùng. Có câu tìm, mọi ứng viên, cái bị loại kèm
  lý do, từng lần chia, từng lần soát, cảnh đã đặt, số giây và token. Không có khóa hay đường dẫn. Không gửi đi đâu.
- Nhãn khóa theo cặp (lời đọc, nguồn, khoảng giây): chấm một lần, bản sau dùng lại.

## Đọc số cho đúng

| Loại bài | Nói được gì | Không nói được gì |
|---|---|---|
| `that` (app ghi) | So các cách chia trên đúng những gì app đã tìm | Cách tìm hay câu hỏi AI mới: phải chạy thật |
| `dung-tay` (Filmora) | Luật của app có chặn cách dựng của người không | Chọn đúng hay sai: mỗi đoạn chỉ có một ứng viên |
| `gia-lap` | Cách nào chịu được thiếu hình, tranh nhau hình | **Không bao giờ** là điểm của app |

Cảnh AI đã soát và loại trong lần chạy thật thì không cách nào được lấy lại; thêm `--khong-tin-soat` để thử cả chúng. Trang báo và tấm chữ không qua khâu
chia cảnh nên các đoạn đó hiện là trống ở mọi cách; dòng đầu của mỗi bài cho biết app đã đặt gì.

Mẫu số luôn gồm cả chỗ trống và chỗ chưa chấm. Một đoạn chỉ đạt khi mọi giây của nó đều dùng ngay.

## Luật khi làm thuật toán mới

1. Viết cách mới ở `cach.rs`, mỗi cách đổi một điều; kết hợp thì thành cách riêng.
2. Chạy `chay`, rồi `gia-lap` cả ba mức với ít nhất hai hạt khác nhau. Hơn ở một mức mà kém ở mức khác thì chưa nhận.
3. Hơn thật thì chuyển vào `dealing.rs`, rồi mới dựng bản cho người dùng đo.
4. Giữ một bài chưa từng xem để đo lần cuối. Đã sửa theo bài đó thì nó hết là bài kiểm tra.
