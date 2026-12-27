# Tiến độ nâng cấp Kho cảnh

Mở tệp này để biết đang đến đâu. **Trước khi sửa, đọc [LOI-DA-GAP.md](LOI-DA-GAP.md).** Mỗi bản phát hành phải
cập nhật cả hai tệp.

Số bản là số lượt chạy của "Build app", nên lượt hỏng cũng làm nhảy số.

| Bản | Có gì mới | Kết quả với bài thật |
|---|---|---|
| 7–9 | Kho cảnh, tìm theo kịch bản, Gemini chia câu | |
| 10–12 | Tự tìm và cắt; Gemini nhìn khung hình; bỏ logo | |
| 13–14 | Gom theo sự kiện, so phụ đề; Gemini xem thẳng video | |
| 15 | Ảnh báo, ảnh kho; nhớ video đã xem | Lượt 1: 55 đoạn, trống 23. Lượt 2: 51 đoạn, trống 8 nhưng lệch |
| 16 | Không phát hành, hỏng bài chạy thử | |
| 17 | Mỗi câu một từ khóa, Pixabay trước cho vật và nước | 75 đoạn, trống 19; Pixabay 43/57 cảnh; hơn nửa lệch. **Không đạt** |
| 18 | Chọn hình theo loại câu (xem dưới) | Chưa chạy với bài thật |

## Bản 18

Đã làm:

- Ba loại câu: SỰ KIỆN (video đúng sự kiện → ảnh báo, không lấy phim kho), NƠI (ảnh trước → YouTube), VẬT (Pixabay → ảnh).
- Gom video của đúng sự kiện, xem hết hình, kể cả video không phụ đề.
- Phim kho và ảnh mỗi loại nhiều nhất khoảng một phần ba bài; đây là trần, không cố lấp cho đủ.
- Ảnh từ báo Việt Nam: ô tìm của Dân trí, RSS của VnExpress, Tuổi Trẻ, Thanh Niên, VietNamNet (`press.rs`).
- Cảnh nào cũng được nhìn lại trước khi đặt.
- AI nhỏ trên máy (SigLIP 2, `eye.rs`, tải một lần khoảng 412 MB) để loại hình lạc đề. Đo trên 200 ảnh: giữ 94% hình
  đúng, lọt 15% hình sai ở ngưỡng 0,05; chỉ hiểu tốt tiếng Anh; không phân biệt được ai với ai.
- Dán được bảng `lời | từ khóa Việt | từ khóa Anh | loại hình`.
- Giữ máy thức khi đang tìm.

## Còn phải làm

- Chạy bản 18 với bài thật, đếm: số đoạn, số trống, nguồn hình, số cảnh lệch; ghi vào bảng trên.
- Thử 5 kịch bản khác lĩnh vực.
- Lỗi `unknown timestamp`.
- Ảnh Pixabay chỉ rộng 1280, hơi mờ ở 1080p.
- DeepSeek: chỉ tính làm nguồn nhìn hình trả phí dự phòng, chưa làm. Brave, Serper: chưa làm vì phí.
