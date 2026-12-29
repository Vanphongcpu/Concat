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

**Nhanh hơn**: đo từ nhật ký bài thật bản 27 (20 phút, 25 đoạn). Chờ lệnh tìm YouTube và tìm ảnh cộng lại khoảng 7,7 phút, xếp hàng nối nhau:

| Việc | Chặng `Same` | Chặng `Akin` | Chặng `Kind` và cuối |
|---|---|---|---|
| Tìm video (chưa mở trang nào) | 64 và 21 giây | 81 giây | 49 giây |
| Tìm ảnh, hỏi từng từ khóa một | 118 và 25 giây | 76 giây | 30 giây |
| Mở trang video (6,5 giây mỗi trang, 5 trang một lúc) | 44 giây | bị chặn | bị chặn |
| Tải, cắt, soát | 90 giây | | |

- [ ] Tìm ảnh cùng lúc với tìm và mở video, đừng chờ video xong mới tìm ảnh
- [ ] Hỏi ảnh nhiều từ khóa một lúc ở nguồn cho phép; nguồn báo chậm hay bận thì không giữ cả lô chờ
- [ ] Từ khóa ảnh đã hỏi thì nhớ kết quả: một câu bị hỏi ba lần, hai lần sau ra 0 ảnh mới mà vẫn chờ 14 đến 30 giây
- [ ] Tìm video của nhiều chủ đề cùng lúc hơn (có kênh ưa thích thì đang làm từng chủ đề một), nhưng không để YouTube chặn sớm hơn
- [ ] Ghi giây từng bước trong `lot()`: tìm, đọc trang, tìm ảnh, AI chọn, tải, cắt, soát
- [ ] Giữ mẩu video vừa tải tới khi cảnh được duyệt: cắt lại vì logo hay dải chữ đang phải tải lại. Lợi ít hơn hai việc trên
- [ ] Mở ít trang hơn (`Topic::most` 3 đến 5): lợi nhiều nhất 20 giây mỗi lô và mất bớt hình để chọn, nên làm sau cùng, có số mới làm

Đã đo, không đáng làm vì tốc độ: `unknown timestamp` chỉ mất thêm 2 đến 8 giây mỗi lần, sáu lần cả bài.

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
