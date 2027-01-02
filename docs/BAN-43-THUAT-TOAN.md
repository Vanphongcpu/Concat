# Bản 43: chọn hình theo câu chuyện

Soạn 01/01/2027, sau buổi trao đổi với người dùng. Bản 42 đã đo: 53 %.
**Người dùng bảo bỏ bản 43 ngày 02/01/2027**: nấc 1 đã gỡ ở bản 44, tài liệu giữ để tham khảo.
Mục nào ghi "đề nghị" là ý của người soạn, người dùng chưa chốt từng con số.

## Nguyên tắc

> Câu cốt lõi phải đúng hình. Câu còn lại chỉ cần hợp. Tìm theo câu chuyện, kiểm theo từng câu.

Vì sao đổi: app đang tả một hình thật cụ thể cho từng đoạn rồi đi tìm đúng hình đó. Bản 40 loại 84 % cảnh đã chấm, tìm đi tìm lại rồi ra tấm chữ. Người dựng thì gom các câu
cùng một chuyện, lấy ít video đúng chuyện, cắt mỗi video nhiều lần.

Lời người dùng, giữ nguyên ý:
- Hai câu dài hai ý hơi liên quan thì để một video chạy qua cả hai cũng được.
- Câu nói Mỹ đánh thuế Việt Nam mà hình là Trump vẫn đúng, vì ông ấy là người ra lệnh.
- Nhưng cốt lõi phải đúng chính xác: nhắc Trump nói thì không được đưa bộ trưởng vào; sự kiện thì hình hay trang báo phải đúng sự kiện.
- Trump nói tại Liên Hợp Quốc hôm nay mà không có thì lấy Trump nói tại Liên Hợp Quốc hôm khác.
- Ném bom Iran mà không có cảnh thì tìm ảnh, video Iran đổ nát vì bom Mỹ. Không bao giờ lấy ném bom Việt Nam.

## Số đo bài dựng tay (665 giây, 56 lần cắt, mới một bài)

| Loại | Tỷ lệ | Trung bình | Dài nhất |
|---|---|---|---|
| Phiên họp, người phát biểu | 57 % | 14,0 giây | 32,4 giây |
| Cảnh kho | 24 % | 9,8 giây | 14,8 giây |
| Video tin tức | 18 % | 11,8 giây | 29,6 giây |
| Ảnh | 1 % | 6,2 giây | 6,2 giây |

- Một video phiên họp dài 3 giờ 18 phút được cắt 20 lần, ở 12 chỗ khác nhau, chiếm 45 % bài. Một video Tổng thư ký chạy liền 80 giây.
- 42 lần đổi hình thật, trung vị khoảng 10 giây; 10 cảnh dài từ 20 giây trở lên; không cảnh nào cố ý dưới 3 giây.
- 30 trong 40 lần đổi hình là vì **thứ cần thấy thay đổi**: sang người khác 9, sang nơi khác 7, sang vật hay việc cụ thể 6, sang ý mới 6, sang thời điểm khác 2. 10 lần còn lại chỉ đổi góc.
  Chỉ 13 trong 40 lần trùng chỗ hết câu: **đừng cắt theo dấu chấm**.
- Khoảng 41 giây trong phút đầu là cảnh kho: lời mở bài là lời dẫn chung.
- 7 hộp trích dẫn đè lên người đang nói. Không có tấm chữ đứng riêng, không có trang báo.

Đây là bài có phiên họp. Bài không có phiên họp thì tỷ lệ sẽ khác: không lấy các số này làm chỉ tiêu cho mọi bài.

## Các bước

### 1. Chia chuyện
- Model việc khó đọc cả bài, gom các câu liền nhau cùng một chuyện. Ghi: chuyện gì xảy ra, ai, nước nào, khi nào.
- Câu tìm là **chuyện gì xảy ra** ("Cuba bị tấn công"), không phải tả hình ("toàn cảnh bến cảng Cuba có tàu neo").
- Có sẵn để dùng lại: cách chia khối của bản 39 (`Block`, mức A/B/C, `asker.story`). Xem "Vì sao bản 39 hỏng" bên dưới.

### 2. Phân loại câu, máy kiểm lại
| Loại câu | Hình bắt buộc | Không bao giờ |
|---|---|---|
| Ai đó nói hay làm | Đúng người đó | Người khác, dù cùng chuyện |
| Sự kiện có thật | Đúng sự kiện, hoặc trang báo về nó | Sự kiện khác trông giống |
| Số liệu, lệnh, quyết định | Trang báo, hoặc người ra quyết định | Cảnh chung chung |
| Vật hay nơi được gọi tên | Đúng vật, đúng nơi | Loại khác, nước khác |
| Giải thích, bình luận, câu nối (**câu tự do**) | Hợp ý chuyện, đúng nước | Ngược ý, gây hiểu sai |

- Bốn loại đầu là **cốt lõi**. AI không chắc thì coi là cốt lõi.
- Máy kiểm lại, không tin AI một mình: câu có tên người, tên sự kiện hay con số mà AI xếp là tự do thì đổi thành cốt lõi.
- Câu có nhiều tên: lấy **người làm việc đó**, không phải người hay nước được nhắc tới.

### 3. Viết sẵn các bậc trước khi tìm
Mỗi câu cốt lõi có `bắt buộc` (người, nước, sự kiện, vật) và 3 đến 4 bậc thay thế. App tìm các bậc cùng lúc, lấy bậc cao nhất có hình. Không đợi trượt rồi mới nghĩ lại.

"Trump nói tại Liên Hợp Quốc hôm nay":
1. Đúng buổi đó. 2. Trump nói tại Liên Hợp Quốc hôm khác. 3. Trump phát biểu nơi khác. 4. Trang báo về bài phát biểu.

"Mỹ ném bom Iran":
1. Cảnh ném bom của đúng vụ. 2. Hậu quả của đúng vụ: nhà sập, khói, ảnh vệ tinh. 3. Trang báo. 4. Bên ra tay: máy bay ném bom Mỹ, Trump tuyên bố đánh Iran.

Luật nới:
- **Nới được**: ngày trước tiên, rồi địa điểm phát biểu, góc quay. Chọn hình gần ngày nhất, vì người già đi trông khác.
- **Không nới**: người, nước, cuộc chiến hay sự kiện nào.
- **Ngày cũng không nới** khi: bom đạn, thương vong, thiên tai, biểu tình (lấy vụ khác là đưa tin sai); câu có "lần đầu", "lần trước khác lần này", "sau khi bị thương".
- Cảnh chiến sự từ game, mô phỏng, hay do AI làm: loại. Máy khó bắt hết, nên cảnh ném bom luôn mang dấu "nên xem lại".

### 4. Tìm video xương sống trước
- Việc đầu tiên: tìm **bản ghi đầy đủ** của sự kiện chính (phiên họp, họp báo, diễn văn, bản tin dài). Nó có thể nuôi hơn nửa bài.
- Không có thì thôi, đừng ép: chuyện ném bom không có phiên họp 3 giờ.
- Sau đó mỗi chuyện tìm vài video. Kênh yêu thích trước (A2, bản 42). Câu cốt lõi nào còn thiếu mới tìm riêng.
- Câu nào cũng có số lượt tìm tối đa. Hết lượt thì lấy bậc tốt nhất đang có.

### 5. Lập kho cảnh
- Xem hết video đã chọn một lần, ghi từng cảnh: ai, ở đâu, việc gì, ngày nào, mấy giây, có logo hay chữ đè không, mấy người trong hình.
- Video dài thì lập **mục lục người nói**: ai, từ phút nào tới phút nào. Đọc biển tên trên bàn chỉ là phụ, không cần đúng hết.
  Không xem 3 giờ hình ở mỗi giây: dò thưa trước, dày ở chỗ đổi người. Phải đo thời gian bước này.
- Cắt được **một cảnh bên trong** đoạn ghép nhiều cảnh (A3, chuyển từ bản 42 sang).
- Chọn bằng nhìn hình. Phụ đề chỉ giúp tìm chỗ. Hình không cần trùng lúc người đó nói câu ấy: tiếng gốc đã tắt.

### 6. Chia cảnh cho lời đọc
- Câu cốt lõi chọn trước, câu tự do dùng cảnh còn lại.
- **Đổi hình khi thứ cần thấy thay đổi.** Câu tự do chạy tiếp cảnh trước. Câu cốt lõi có người hay sự kiện khác thì phải đổi.
- Một video cắt nhiều lần là bình thường; **không lặp lại cùng một cảnh**.
- Được rời hình người đang nói khi họ kể một quãng dài về thứ quay được.
- Vật được nhắc trong lời (tấm ảnh, UAV) thì tìm đúng lúc người đó giơ nó lên.
- Độ dài một lần hiện:

| Loại | Trần | Nguồn |
|---|---|---|
| Người phát biểu | Không trần cứng | Người dùng chốt |
| Video tin tức | Không trần cứng, quá 20 giây thì nhắc | Người dùng chốt; mức nhắc là đề nghị |
| Cảnh kho | 15 giây | Đề nghị, theo bài dựng tay |
| Ảnh, trang báo | 10 giây | Người dùng chốt |
| Cảnh ngắn nhất | 3 giây | Đề nghị, theo bài dựng tay |

### 7. Khi thiếu hình
- **Phút đầu**: chỉ video và trang báo (A1, bản 42). Cảnh kho là video nên được dùng cho lời dẫn chung. Thiếu thì để trống và báo.
- **Sau phút đầu, câu cốt lõi**: video, trang báo, ảnh đúng, rồi tấm chữ.
- **Sau phút đầu, câu tự do**: cảnh cùng chuyện, cảnh không khí đúng nước (phố, cờ, tòa nhà), rồi mới tấm chữ. Cảnh không khí là đáp án ngang hàng, không phải điểm trừ.
- Ảnh không được quá nhiều. Vẫn dùng trang báo để có uy tín.
- Trích dẫn nguyên văn: **hộp chữ đè lên người đang nói**, thay cho tấm chữ đứng riêng.

### 8. Chỉ loại vì thiếu thứ bắt buộc
- Loại khi: sai người, sai nước, sai sự kiện, ngược ý, hình xấu (mất đầu, chữ phủ, logo trên mặt), cảnh giả.
- Không loại vì: khác góc quay, khác màu áo, thiếu bục, ngày khác (khi được nới).
- Câu hỏi cho AI phải tách hai việc: "có đủ thứ bắt buộc không" và "có lỗi hình không". Đừng gộp thành một điểm số.
- Hình không kể sai chuyện: A cáo buộc B thì không chiếu như B đã nhận tội; chuyện chưa xảy ra thì không chiếu như đang xảy ra. Lời cáo buộc, phủ định thì chiếu người nói.

### 9. Soát cả bài, báo cáo, học
- Báo cáo ghi từng câu dùng bậc mấy, câu nào còn thiếu. Bậc 2 trở xuống mang dấu "nên xem lại".
- Nhắc (không chặn) khi lấy nhiều từ một video của hãng tin ngoài kênh yêu thích.
- Ghi lại cảnh người dùng tự thay: app chọn gì, đổi thành gì. Chỉ lưu trên máy người dùng.

## Vì sao bản 39 hỏng, đừng lặp lại
Bản 39 cũng chia theo chuyện và có ba mức hình, mà chỉ 32 % dùng được, kém nhất từ trước tới nay: khối dài tới 28 giây chỉ có một hình.
Khác ở bản 43: **gom để tìm, không gom để xếp**. Một khối có nhiều cảnh từ kho, đổi khi thứ cần thấy đổi; bậc viết sẵn theo từng câu chứ không theo khối.

## Thử từng nấc
(02/01/2027: nấc 1 đã viết mã, ở `gemini/needs.rs` và `gemini/cau-can-gi.txt`, chờ người dùng xem bảng.)

1. Chỉ làm bước 1 đến 3, chạy trên kịch bản Cuba, in bảng: câu, loại, bắt buộc, các bậc. **Người dùng xem bảng trước.** Xếp nhầm nhiều thì sửa câu hỏi, chưa viết bước 4.
2. Bước 4, 5: in danh sách video và kho cảnh, đo thời gian.
3. Bước 6 đến 9, sau một công tắc trong cài đặt. Cách của bản 42 vẫn là mặc định cho tới khi cách mới đo tốt hơn.

## Đo
- Mong: dùng được ngay hơn bản 42; loại dưới 50 % cảnh đã chấm (bản 40: 84 %); tấm chữ đứng riêng dưới 5 %; không lâu hơn bản 42.
- Chấm thêm một cột: "bạn có giữ cảnh này không?". Bản 41 được chấm 57 % mà người dùng nói đăng được, nên cách chấm cũ chặt hơn mắt người dùng.
- So công bằng thì cần người dùng dựng tay khoảng 2 phút đầu của đúng kịch bản đem đo.

## Còn chờ người dùng
- [ ] Chữ nhỏ "Hình tư liệu" ở góc khi cảnh lấy từ ngày khác. Tạm định: có, kèm nút tắt.
- [ ] Lời vừa sang người mới mà hình người cũ kéo thêm vài giây (bài dựng tay có ở 3:38 và khoảng 8:22). Tạm định: cho kéo tối đa 2 giây, vì người dùng dặn nhắc ai thì đúng người đó.
- [ ] Tệp `BAN-GIAO-THUAT-TOAN-TIM-CANH.md` (có phần đọc biển tên) chưa nằm trong kho này.
- [ ] Cảnh kho miễn phí (Pixabay) có đủ cảnh đúng nước không: bài dựng tay dùng kho trả phí.
