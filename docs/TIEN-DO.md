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
| 18 | Chọn hình theo loại câu (xem dưới) | 81 đoạn, 42 phút: đúng 32, tạm 31, lệch 10, trống 8. YouTube 50 cảnh, ảnh 21, phim Pixabay 6. **Khá hơn, chưa đạt**: 10 đoạn mở đầu chỉ đúng 4 |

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
- Khâu soát có ba cửa loại thẳng: nước, tầm sự việc, ý chính của câu.
- Phim kho cùng một thứ không lặp lại; Gemini bận một bước không làm dừng cả bài; nhật ký ghi lý do nhận hay bỏ cảnh.

## Bản 18 chạy thật cho thấy

- 5 video "cùng chuyện" đều là video bình luận của kênh ưa thích; chúng gánh 19 đoạn mà chỉ đúng 2, lệch 7.
- Video tin tức của đúng buổi gặp có trên YouTube, nhưng app chỉ gặp sau khi đã chốt các đoạn mở đầu.
- Hai model Gemini lớn hết lượt ngày ngay lần hỏi đầu, nên cả bài do bản nhỏ soát: 10 cảnh lệch vẫn được 70–90 điểm.
- Nơi có tên (19 đoạn) không trống đoạn nào, ảnh báo dùng tốt. AI trên máy tải và chạy được.

## Còn phải làm

- **Bản 19, làm trước:** sửa cách gom video sự kiện (tìm cả YouTube, tin tức đúng ngày trước, bình luận sau); giữ lượt
  model lớn cho khâu soát; ghi vì sao cảnh lọt cửa mà không được đặt; xếp lại lần hai không nhân đôi track.
- Ô "AI dự phòng" nhận mọi AI theo chuẩn OpenAI, chỉ dùng khi Gemini bận hay hết lượt.
- Để dành cho bản 19 (đổi lớn, chờ số đo của bản 18): chọn cảnh YouTube trên bản 360p, chốt rồi mới tải 1080p một lần,
  gom theo video; chia cả video thành từng cú máy và lập mục lục; dò vùng chữ ngay trên máy; so hình trùng bằng AI trên máy.
- Chấm tay một bài thật làm bộ chuẩn, để mỗi lần sửa đo lại được.
- Thử 5 kịch bản khác lĩnh vực.
- Lỗi `unknown timestamp`.
- Ảnh Pixabay chỉ rộng 1280, hơi mờ ở 1080p.
- DeepSeek: chỉ tính làm nguồn nhìn hình trả phí dự phòng, chưa làm. Brave, Serper: chưa làm vì phí.
