# Cho AI thi (bản 31)

Người dùng tự bấm, tự đổi model. App không tự đổi, trừ khi shop gỡ con đang dùng.

## Vòng 1: đề có sẵn, 37 câu

- 21 câu chấm cảnh (10 đúng, 11 sai), 12 câu chọn ảnh, 4 mục về từ khóa tìm.
- Các bẫy lấy từ lỗi thật của bản 30: thiếu thứ lời nhắc, đúng người sai dịp, quảng cáo lẫn vào, chữ đè lên hình, tên video nói một đằng hình một nẻo.
  Có cả câu đúng dễ bị loại nhầm: dải chữ cắt bỏ được, ảnh đứng thay có gạch chéo.
- 7 câu cuối phần chấm cảnh hỏi hai lần, lần sau đảo thứ tự. Đổi ý thì trừ điểm, và app ghi lệch bao nhiêu điểm.
- Ảnh đều của NASA, thuộc phạm vi công cộng. Chữ và quảng cáo trong ảnh là tự vẽ.
- Điểm của đề cũ (30 câu) không so với đề mới; app tự bỏ điểm cũ.

Cách bấm: Kho cảnh, mục API, danh sách model của shop. Bấm "Đọc lại danh sách của shop" để có hệ số mới, tích các con của một đợt, đọc dòng ước tính token, rồi bấm "Cho model đã tích làm đề".

| Đợt | Các con | Ước tính, đã nhân hệ số ngày 30/12 |
|---|---|---|
| 1, rẻ | kimi-k3.2-flash, deepseek-v4.1-flash-1214, glm-5.3-flash, minimax-m3.1-flash, mimo-v2.6-pro, step-5, hy4.1-flash | khoảng 80 nghìn |
| 2, GPT | gpt-6-sol, gpt-6-luna, gpt-6.1-terra, gpt-6.2-sol | khoảng 220 nghìn |
| 3, còn lại | gemini-3.8-flash, grok-4.7, claude-haiku-5-5, claude-sonnet-5-6 | khoảng 400 nghìn |

Ước tính dựa trên 55 nghìn token một con, chưa đo thật. Sau đợt 1 app tính lại theo số đo được: xem dòng ước tính trước khi bấm đợt 2.

## Vòng 2: cảnh thật của bản 30

Mở dự án "test - 30", ở mục "Thi bằng cảnh của dự án này" ghi số các đoạn có cảnh sai và các đoạn có cảnh đúng, tích 3 con khá nhất rồi bấm.
App chỉ đọc dự án, không sửa. Đoạn là trang báo hay tấm chữ thì bỏ qua vì không phải cảnh.
Các đoạn sai đã ghi được ở bản 30: 7, 14, 17, 18, 23, 24, 29. Các đoạn đúng: người dùng chọn 7 đến 10 đoạn mình ưng.

## Đọc kết quả

Bảng cần có: số câu đúng, lỗi hay mắc, tốc độ, token đã nhân hệ số. App hiện đủ bốn thứ dưới tên từng con; nhật ký có dòng `put to the test` và `put to the user's own scenes`.
Cho qua cảnh sai nặng hơn loại nhầm cảnh đúng: cảnh sai lên thẳng video, cảnh bị loại thì app tìm cái khác.

Lần đầu chạy bài thật bằng bản 31 vẫn giữ kimi-k3.2-flash và gpt-6-sol, để biết riêng luật mới tốt lên bao nhiêu. Sau đó mới thử con thắng.
