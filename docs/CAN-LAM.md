# Việc cần làm

Mọi việc đã trao đổi mà chưa làm nằm ở đây, kể cả lỗi chưa sửa. Làm xong thì đánh dấu `[x]` và ghi số bản. Bàn thêm việc mới thì thêm dòng ngay lúc đó.
Trước khi bắt đầu một bản và trước khi đẩy lên `main` đều đọc lại tệp này. Lỗi đã gặp và cách sửa: `LOI-DA-GAP.md`. Kết quả đo từng bản: `TIEN-DO.md`.

`[x]` là đã có trong mã và qua kiểm tra tự động. Việc cần bài thật mới biết thì ghi thêm "chờ đo thật".

## Bản 28 (đang thử, chưa phát hành)

- [x] Danh sách model của shop, chia nhóm, tích chọn, đề 30 câu, tự thi, gợi ý, dùng thử, tự về model cũ
- [x] Shop gỡ model thì chuyển sang con đã đạt; ô để trống không bị ghi đè
- [x] Gợi ý đổi model hiện ở đầu trang API, không nằm trong mục gập
- [x] Card màn hình không bị bỏ vĩnh viễn vì một video hỏng
- [x] Cảnh gần đạt giữ lại tệp đã cắt, không cắt hai lần
- [x] Khóa shop không xem được cả video thì không hỏi thử nữa
- [ ] YouTube chặn thì nhận ra trên Windows, nghỉ hỏi, làm tiếp bằng báo, ảnh, thẻ (chờ đo thật)
- [ ] Video bị loại vì sai lần thì không dùng lại cho đoạn đó
- [ ] Trần 30 % thời lượng cho trang báo và thẻ chữ, tính cả cảnh có sẵn (chờ đo thật)
- [ ] Thẻ chữ chỉ vẽ sau khi đã tìm hết video, ảnh, phim kho
- [ ] Thẻ dài quá 8 giây thì nửa sau là ảnh, nếu có ảnh đúng
- [ ] Thẻ bắt đầu giữa câu có dấu "…" ở đầu
- [ ] Loại cảnh có chữ chìm của kho phim, dòng tên người làm, khung hẹp giữa viền mờ, phim cũ cho chuyện nay (chờ đo thật)
- [ ] Loại video dọc và hình hẹp giữa hai viền đen, đo thẳng trên hình

## Bản 29

- [ ] Ghi sổ từ cảnh đã soát: khóa shop không xem cả video nên sổ luôn trống. Ghi từ lời tả của bước soát; cảnh lấy lại từ sổ vẫn soát như thường
- [ ] Kéo một cảnh dài qua đoạn sau khi cùng ý và hợp cả hai (`APART` 4 giây đang cấm). Tính là một lần dùng video
- [ ] Hết chỗ cho chữ thì kéo dài cảnh bên cạnh thay vì vẽ thẻ ở bước cuối: bản 28 thà vượt trần còn hơn để trống
- [ ] Nhìn lại cả bài ở cuối: cảnh trùng từ hai video khác nhau (đo ngưỡng trước), ba hình tĩnh liền nhau; có cảnh tốt hơn mới thay
- [ ] Chữa chấm nhầm theo cảnh sai thật, trong đó có lễ mở đại sứ quán cho câu nói về Washington (đoạn 13 bài đo bản 27)
- [ ] Trang báo mở đầu bằng mảng quảng cáo trống màu xám (đoạn 6, 15, 16), và một bài báo hiện ba lần khi có cảnh từ lượt trước
- [ ] Dải mờ ở mép phải còn nhìn thấy (đoạn 31); nguồn 720p khi có nguồn nét hơn (đoạn 13)

**Nhanh hơn** (bài đo bản 27: 48 giây mỗi đoạn, chờ model 34 %; phần lớn là tìm và tải):

- [ ] Ghi giây từng bước trong `lot()`: tìm, đọc trang, AI chọn, tải, cắt, soát
- [ ] Giữ mẩu video vừa tải tới khi cảnh được duyệt xong: cắt lại vì logo hay dải chữ đang phải tải lại từ YouTube
- [ ] Mở ít trang video hơn ở `Same`: đo xem video thứ mấy trở đi hiếm khi được dùng rồi mới hạ `Topic::most` (đang 3 đến 5)
- [ ] Thử nhiều chủ đề cùng lúc hơn, nhưng không để YouTube chặn sớm hơn

- [ ] App đứng 21 giây khi mở hộp chọn thư mục

## Lỗi chưa sửa xong

- [ ] `Can't write packet with unknown timestamp` khi chép nguyên cảnh YouTube (bản 27: 6 lần). App có đường dự phòng nên cảnh vẫn ra, chỉ chậm hơn. `+igndts`
      có thể làm sai thứ tự hình, phải thử trên video bị lỗi thật
- [ ] "Nothing was written into output file" (bản 18: 4 cảnh), chưa gặp lại
- [ ] Nguồn ảnh báo hay bận (bản 27: 4 lần)
- [ ] Ảnh Pixabay chỉ rộng 1280, hơi mờ ở 1080p
- [ ] Wikimedia có lần trả 0 kết quả, chưa rõ vì sao

## Để sau, chưa hẹn bản

- [ ] Lời đọc nói số khác số trên báo thì báo cho người dùng
- [ ] Chấm tay một bài thật làm bộ chuẩn; thử 5 kịch bản khác lĩnh vực
- [ ] Kho hình dùng chung cho các đoạn cùng chuyện
- [ ] Vừa nghe giọng đọc vừa tìm cảnh

## Chỉ làm khi chủ app bảo

- [ ] Đổi tên thành HBHStudio, đổi biểu tượng, công tắc bật tắt cập nhật
- [ ] Bản đồ 2D có đủ Hoàng Sa, Trường Sa: phải duyệt mẫu trước
- [ ] Brave, Serper: tốn phí

## Đã xét và không làm

Lập mục lục cả video bằng ảnh xem trước; lọc tên video bằng đếm chữ; bắt xen kẽ video và báo ở mở đầu; bỏ một video cho cả bài chỉ vì sai lần ở một đoạn (đoạn khác
có thể đang kể chuyện cũ); chặn theo cỡ tệp dọc (người dùng vẫn cắt Shorts bằng tay được); hạ `SHEETS`; ép `response_format`; `Arc` thay `Box::leak`; dừng ngay ở đường
đầu tiên báo sai khóa. Lý do từng cái ở `LOI-DA-GAP.md`.
