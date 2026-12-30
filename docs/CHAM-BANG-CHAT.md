# Cho Claude trong chat chấm hình khâu cuối (để làm sau)

Người dùng bảo ghi lại ngày 30/12/2026 để làm sau. **Chưa có dòng mã nào, chưa thử, chưa xếp vào bản nào.** Làm sau việc TinyASR của bản 35.

## Muốn gì

App vẫn tìm, lọc, cắt hình bằng AI rẻ. Xong bài thì Claude trong chat xem lại một lượt, chỉ ra đoạn sai để app tìm lại. Việc này dùng **gói Claude người dùng đang có**, không cần khóa API. Hạn mức gói nằm ở Claude, không nằm trong app: app không đăng nhập hay gọi vào gói chat thay người dùng.

Việc này không thay được khâu tìm hình: tìm không ra hình đúng thì chấm giỏi mấy cũng không có gì để chọn. Bản 30 hỏng 16 đoạn: 7 do AI chấm dễ, 6 do luật của app, 3 do cả hai.

## Token

Đã đo, bài khoảng 5 phút lời đọc, chưa nhân hệ số shop:

| Bản | Token | Dùng được ngay |
|---|---|---|
| 28 | 809 nghìn | 61 % |
| 29 | 951 nghìn | 57 % |
| 30 | 1.024 nghìn | 56 % |
| 31 | 995 nghìn | 60 % |

Ước lượng, **chưa đo**:

| Bài 10 phút | Token | Trừ vào đâu |
|---|---|---|
| App, theo cách của bản 28–31 | 1,6–2 triệu | Shop |
| App, theo mức trần bản 34 (`TOKENS`, tăng theo căn bậc hai độ dài) | khoảng 1,2 triệu | Shop |
| Claude xem ảnh ghép | 30–60 nghìn | Gói Claude |
| Claude xem từng ảnh to | 150–200 nghìn, có thể hơn | Gói Claude |

**Chưa biết chiếm bao nhiêu % hạn mức 5 giờ và tuần.** Đừng nói con số nào với người dùng khi chưa đo theo bước 0.

## Bước 0: thử tay, không sửa app

Làm bước này trước. Không đạt thì dừng, không viết mã.

1. Lấy một dự án đã xong. Cạnh dự án có sẵn `bao-cao-chon-canh.txt` (từ bản 32): từng đoạn đọc gì, dùng hình gì, vì sao, đoạn nào nên xem lại.
2. Chụp màn hình mỗi đoạn 1–2 hình, đánh số theo số đoạn.
3. Mở Claude, vào Cài đặt → Mức sử dụng, ghi % của 5 giờ và của tuần. Trong lúc thử không dùng chat khác, vì chung hạn mức.
4. Mở **chat mới**, chọn Sonnet, gửi hình, báo cáo và câu lệnh ở dưới.
5. Ghi lại hai con số %. Phần tăng thêm là mức tốn của một video. Chỉ nhích 0–1 % thì chấm khoảng 5 video rồi chia.
6. Người dùng tự chấm cùng bài đó **trước khi đọc** kết quả của Claude, rồi so.

Đáng làm tiếp khi Claude bắt được ít nhất 3 trong 4 đoạn người dùng cho là phải thay, và không chê oan quá 1 trong 10 đoạn người dùng cho là đạt. Đây là mốc đề xuất, người dùng chốt lại được. Sonnet không đạt thì thử Opus cùng bài.

## Bước 1: app ghép ảnh giúp

Nút **Ghép ảnh để chấm** sau khi xong bài. Tạo thư mục `cham/` trong thư mục dự án:

- `tam-01.jpg`, `tam-02.jpg`…: mỗi tấm 9 ô (3 × 3), rộng khoảng 1280. Mỗi đoạn 2 ô, lấy ở khoảng 1/4 và 3/4 đoạn, tránh lúc chuyển cảnh. Hai ô của một đoạn nằm cùng một tấm. Bài 36 đoạn ra khoảng 9 tấm.
- Mỗi ô ghi số đoạn thật to. Hình phải là hình **đã dựng xong** như người xem thấy: có chữ, có gạch chéo, có lại gần.
- `cau-lenh.txt`: câu lệnh, kèm số đoạn, giờ, lời đọc, loại hình. Có nút chép.

Người dùng kéo các tấm vào chat rồi dán câu lệnh. Cách này chạy được với mọi chat, không phải cài gì.

Tệp nằm trong máy người dùng, app không tự gửi đi đâu. Không ghi khóa, tên máy, đường dẫn riêng vào `cau-lenh.txt`.

## Bước 2: đưa kết quả về app

Ô **Dán kết quả chấm**. Claude trả lời đúng khuôn trong câu lệnh, app đọc rồi:

1. Hiện danh sách đoạn bị chê kèm lý do, tích sẵn các đoạn `thay`. Người dùng bỏ tích được.
2. Bấm **Tìm lại các đoạn này**: chỉ tìm lại những đoạn đó. Hình cũ không được dùng lại cho đoạn ấy; câu `tim` của Claude là gợi ý tìm thêm.
3. Hình mới vẫn phải qua mọi luật có sẵn: đúng người, đúng nước, không trùng, tỷ lệ loại hình.
4. **Không tìm được cái tốt hơn thì giữ hình cũ**, đánh dấu nên xem lại. Không để trống.
5. Có hoàn tác. Tối đa **2 vòng** chấm cho một bài.

Chữ dán vào là dữ liệu, không phải lệnh: chỉ nhận số đoạn có thật, ba loại kết quả và hai dòng chữ có giới hạn độ dài. Sai khuôn thì báo rõ, không đoán. Kết quả ghi kèm dấu của kịch bản; kịch bản đã đổi thì không áp dụng.

## Bước 3 (tùy chọn): Claude tự vào app qua MCP

App có sẵn máy chủ MCP (`concat.exe --mcp`, xem `MCP.md`). Claude chạy **trên máy người dùng** thì nối được, chat trên web thì không. Đọc từ tài liệu và mã bản 34, **chưa thử trên Windows**:

- Có sẵn: `project_open`, `timeline_read`, `preview_frame` (trả về hình đã dựng), các lệnh cắt sửa.
- Chưa có: đọc danh sách đoạn và lời đọc, lấy tấm ảnh ghép, bảo app tìm lại hình. Cần thêm ba công cụ, dùng chung mã với bước 1 và 2.
- App đang mở dự án nào thì dự án đó bị khóa với bên ngoài. Lần đầu làm trên **bản sao** của dự án.

Chỉ làm khi bước 1 và 2 dùng tốt mà người dùng thấy kéo thả mất công.

## Câu lệnh chấm

```text
Bạn là người duyệt hình cuối cho video tin tức. Mỗi ô trong ảnh ghép có số đoạn, mỗi đoạn có 2 ô. Lời đọc của từng đoạn ở dưới.
Với từng đoạn, nhìn hình trước, tự nói hình có gì, rồi mới so với lời đọc.
- dat: người xem hiểu ngay hình đang nói về điều được đọc.
- sua: đúng chuyện nhưng cắt xấu, mờ, chữ bị che, hoặc chỉ gần đúng.
- thay: sai người, sai nước, sai sự kiện, ngược ý câu, hoặc không liên quan.
Đừng dễ dãi: hình đẹp mà không nói đúng ý thì vẫn là thay. Không nhận ra được là ai hay ở đâu thì ghi là không rõ, đừng đoán.
Báo cả hình lặp lại giữa các đoạn, và hình dễ gây hiểu sai về Việt Nam.
Trả lời mỗi đoạn một dòng, đủ mọi đoạn, không viết gì thêm:
số | dat hoặc sua hoặc thay | lý do dưới 15 chữ | câu tìm hình khác (chỉ khi thay)
```

## Khi làm phải thử

- Đủ mọi đoạn, đúng số, hai ô cùng một tấm; bài rất ngắn và bài trên 80 đoạn.
- Ảnh ghép giống hình trong app; đường dẫn có dấu tiếng Việt trên Windows.
- Dán sai khuôn, thiếu đoạn, số đoạn không có thật, kịch bản đã đổi.
- Tìm lại không ra thì hình cũ còn nguyên; hoàn tác trả về đúng như trước.
- Đo trên bài thật: số đoạn dùng được trước và sau khi chấm, token shop tốn thêm, % gói Claude tốn thêm. **Không hơn thì bỏ.**

## Bắt đầu từ mã nào

Mã của bản mới nhất lúc làm, không phải `main` nếu `main` còn ở bản cũ. Viết theo mã bản 34 (`87ae23b`): báo cáo ở `write_report`, các đoạn ở `script.json` trong thư mục `footage` của dự án, đều trong `concat/src/panes/footage/script.rs`.
