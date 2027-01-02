# Tiến độ nâng cấp Kho cảnh

Mở tệp này để biết đang đến đâu. **Trước khi sửa, đọc [LOI-DA-GAP.md](LOI-DA-GAP.md).** Mỗi bản phát hành phải
cập nhật cả hai tệp.

Số bản là số lượt chạy của "Build app", nên lượt hỏng cũng làm nhảy số.

Mỗi lần dựng phải có một dòng mới. Dòng trước còn "Chờ đo" thì GitHub không cho ra file cài; cố ý không đo thì ghi "Không đo: lý do".

| Bản | Có gì mới | Kết quả với bài thật |
|---|---|---|
| 7–9 | Kho cảnh, tìm theo kịch bản, Gemini chia câu | |
| 10–12 | Tự tìm và cắt; Gemini nhìn khung hình; bỏ logo | |
| 13–14 | Gom theo sự kiện, so phụ đề; Gemini xem thẳng video | |
| 15 | Ảnh báo, ảnh kho; nhớ video đã xem | Lượt 1: 55 đoạn, trống 23. Lượt 2: 51 đoạn, trống 8 nhưng lệch |
| 16 | Không phát hành, hỏng bài chạy thử | |
| 17 | Mỗi câu một từ khóa, Pixabay trước cho vật và nước | 75 đoạn, trống 19; Pixabay 43/57 cảnh; hơn nửa lệch. **Không đạt** |
| 18 | Chọn hình theo loại câu (xem dưới) | 81 đoạn, 42 phút: đúng 32, tạm 31, lệch 10, trống 8. YouTube 50 cảnh, ảnh 21, phim Pixabay 6. **Khá hơn, chưa đạt**: 10 đoạn mở đầu chỉ đúng 4 |
| 19 | Trang báo bôi vàng, tấm chữ, bản tin đúng sự kiện trước (xem dưới) | 81 đoạn, 36 phút: đúng 44 (13 là tấm chữ), tạm 27, lệch 8, trống 2; 10 đoạn đầu đúng 7. **Khá hơn, chưa đạt**: không có trang báo nào |
| 20 | Hỏi báo chậm rãi, đúng lần của sự kiện, model lớn soát mọi cảnh, tấm chữ trên ảnh, cắt dải chữ (xem dưới) | 81 đoạn, 37,5 phút: đúng 48 (23 là tấm chữ), tạm 25, lệch 8, trống 0; 10 đoạn đầu đúng 7. **Khá hơn, chưa đạt**: 1 trang báo, 53 đoạn bị ghi "nên xem lại" |
| 21 | Khóa Gemini trả tiền và khóa trung gian, chia việc dễ khó, soát bằng câu hỏi cụ thể, tìm báo qua tít, làm mờ dải chữ (xem dưới) | Chờ đo trên bài thật |
| 22 | Khóa trung gian gọi đúng từng chữ theo địa chỉ shop đưa, có ô tên model, lỗi nói rõ phải làm gì | Chờ thử với khóa thật của shop |
| 23 | Mục API riêng, xóa nhiều trong kho, đăng lên Drive và YouTube, bớt chờ Gemini và YouTube (xem dưới) | 85 đoạn, khóa trung gian, 79 phút, 127 câu hỏi, 1,71 triệu token (shop tính gấp đôi: 3,42 triệu). Ước tính đúng 57, tạm 12, lệch 7, trống 9 (mạng đứt một lần là dừng); 10 đoạn đầu đúng 4 |
| 24 | Đạo diễn đọc cả bài, mở đầu cho thấy nhân vật chính, soát riêng vật - việc - tên, nhiều việc chạy cùng lúc, tốn ít token hơn (xem dưới) | Mới đo một lượt dở: 31 phút xong 22/78 đoạn thì dừng, 625 nghìn token; chừng 28 phút nằm ở chặng video cùng chuyện. **Quá chậm** |
| 25 | Flash trả lời chậm một câu không còn bị bỏ 10 phút, cắt và soát cùng lúc, hai ô model việc thường và việc khó, nút so thử model, Thử khóa hiện các model khóa mở được (xem dưới) | Bài 39 đoạn trên máy thật dừng giữa chừng sau 21 phút: 14 đoạn có cảnh (9 báo, 5 YouTube), 422 nghìn token (shop tính 844 nghìn). Chưa đo được cả bài |
| 26 | Chia lời đọc theo phần 14 câu, 4 phần cùng lúc; phần quá lâu thì tự chia đôi; model chậm hay mất thì sang ngay model sau (model đã ghi, 3.8 Flash, gpt-6-luna); xem lại cảnh ở mức nghĩ nhẹ; So thử đo cả câu dài | Không phát hành: đã dựng xong rồi bỏ theo ý người dùng, gộp hết vào bản 27 |
| 27 | Mọi thứ của bản 26; So thử model bằng đề có sẵn, chưa cần có bài; model chậm nhiều lần thì nghỉ lâu dần, hiện tên model làm thay; đoạn bị chia lúc AI im được hỏi lại; bớt báo trước khi tìm video; cảnh bị loại không còn làm hết lượt của video; không chờ chấm đi chấm lại; cảnh đúng có chữ đè được giữ, ghi "nên xem lại"; tìm ảnh không hỏi trùng | Bài thử "ngày xấu" (80 đoạn, shop im liên tục): 80/80 đoạn sau 18 phút, mã bản 26 được 17/80 sau 25 phút. Chờ đo trên bài thật |
| 28 | Danh sách model của shop chia mục, tự đọc mỗi ngày, tích chọn con nào đem thi; đề 30 câu; tự thi model mới trong mức trần; gợi ý rồi mới đổi, có nút quay về; model bị gỡ thì sang con đã đạt đề (xem dưới) | 36 đoạn, 32,1 phút, 809 nghìn token: 22 đoạn dùng được ngay, 10 nên sửa, 4 nên thay; YouTube chặn 0 lần |
| 29 | Giữ cảnh đã đạt, bỏ cả video hỏng, tìm YouTube song song có trần 12 lệnh, mở đầu ưu tiên hình động, trang báo sạch, mọi lượt một hàng (xem dưới) | 35 đoạn, 24,2 phút, 951 nghìn token: 20 đoạn dùng được ngay, 11 nên sửa, 4 nên thay (1 đoạn trống 14,9 giây), không có trang báo nào vì một câu hỏi rớt mạng; YouTube chặn 0 lần |
| 30 | Mục API hai ô, tự nhận khóa Gemini, OpenAI, Claude; nhiều shop; mở đầu luôn tìm báo, báo trở lại trước video; hình giống nhau chỉ dùng một (so bằng hình); không để đoạn trống; rớt mạng giữa chừng thì hỏi model kế tiếp; biểu tượng HBH | 36 đoạn, 28,7 phút, 1,024 triệu token, chạy không có giọng đọc: 20 đoạn dùng được ngay (56 %), 12 nên sửa, 4 nên thay. Không hơn bản 28. Được: hết đoạn trống, video và ảnh trùng còn 6 cảnh (bản 28: 18). Hỏng: 9 trang báo và 5 tấm chữ chiếm 43 % bài |
| 31 | Đổi tên thành HBHStudio. Chọn hình theo gốc bản 28: trang báo chỉ 1 đến 3 tờ ở đoạn đầu và luôn lại gần câu bôi vàng; sau đó video, ảnh, ảnh nói cùng ý (gạch chéo khi điều trong ảnh đã chấm dứt), hết cách mới tới tấm chữ, mỗi tấm tối đa 7 giây; chấm hình chặt hơn khi không rõ nơi quay; nhật ký ghi tỷ lệ từng loại hình. Đề thi AI 37 câu theo lỗi thật của bản 30, cho AI thi bằng cảnh của dự án đang mở | 35 đoạn, có giọng đọc, khoảng 28 phút, 995 nghìn token: 21 đoạn dùng được ngay (60 %), 10 nên sửa, 4 nên thay. **Chưa đạt** mốc 61 %, token và tỷ lệ tấm chữ; số cảnh sai chưa giảm (xem dưới) |
| 32 | Ba kiểu tấm chữ mới, bỏ hẳn nền trắng bôi vàng; 45 giây đầu không dùng tấm chữ; câu có tên người thì tìm ảnh người đó trước khi dùng chữ; soát chữ với lời đọc; loại hình ngược ý; bỏ khúc dính chuyển cảnh; tích nhiều model liền; nút X về trang chủ. Theo phân tích của ChatGPT: khóa người và nước bắt buộc, thiếu chủ thể thì loại, model việc khó soát lại, dò chuyển cảnh, duyệt cả bài trước khi đặt, báo cáo chọn cảnh | 35 đoạn, 43,5 phút, 1.272 nghìn token: 19 đoạn dùng được ngay (54 %), 14 nên sửa, 2 nên thay; video 28,9 %, ảnh 24,1 %, trang báo 7,3 %, tấm chữ 39,7 %. **Kém bản 31** về thời gian, token và tấm chữ |
| 33 | Model việc khó tách kịch bản; "Tốt nhất" thì khóa miễn phí tự đứng dự phòng; dán cả danh sách kênh cần tránh một lần; có dòng báo đang chờ duyệt cả bài; bài thử không còn hỏi kho ảnh thật | Không phát hành riêng, gộp vào bản 34 |
| 34 | Đổi cách chọn cảnh theo yêu cầu của người dùng (xem dưới): mỗi cảnh một hình và câu tìm riêng, giữ ý gốc qua mọi vòng, tấm chữ luôn đứng trên ảnh, tư liệu đúng người, nối cảnh bên cạnh trước khi dùng chữ, hạn thời gian, tìm thêm sau lượt duyệt cả bài | 38 đoạn, khoảng 42 phút, 1,378 triệu token: 17 đoạn dùng được ngay (45 %). **Kém bản 28**, không phát hành chính thức |
| 35 | Chọn cảnh quay về cách của bản 28; model việc khó quyết các cảnh lưng chừng (50 đến 84 điểm) theo cả hai chiều; ảnh dưới chữ không còn viền đen; thêm 5 kiểu tấm chữ động; nghe giọng Việt bằng TinyASR (Whisper dự phòng, mỗi ngày quét bản mới và hỏi trước); cảnh chắc chắn được xếp xuống ngay (xem dưới) | Không đo riêng: bản 36 là cùng mã, chỉ sửa cách vẽ chữ |
| 36 | Sửa nhỏ của bản 35: chữ hai tầng dấu không bị cắt phần trên | 32 đoạn: 19 dùng được ngay (59 %), 10 nên sửa, 3 nên thay; 22,4 + 19,5 phút; 898 + 813 nghìn token. Ngang bản 28, chưa hơn |
| 37 | Nút Tiếp tục, tách hàng tải và hàng vẽ, chữ động, bản sao dự án mỗi 10 phút | Không đo: gộp vào bản 39 |
| 38 | "36A - Nhánh riêng", bản đo tốc độ của chat khác, mã bản 36 (nhánh `claude/bold-cray-mihiv2`) | Không đo ở đây: chỉ để đo tốc độ, chat đó giữ kết quả |
| 39 | Chia bài theo chuyện, mỗi khối ba mức hình A/B/C, có công tắc về cách cũ; Claude soát bài và app tự sửa; bảng tổng kết giờ; báo khi chưa bật Gemini (xem dưới) | 19 đoạn, khoảng 26 phút, 1,25 triệu token: 6 dùng được ngay (32 %), 10 nên sửa, 3 nên thay. **Kém nhất từ trước tới nay, không dùng làm bản chính**. Khối dài tới 28 giây mà chỉ có một hình |
| 40 | Giao diện và chức năng bản 39, luật chọn cảnh của bản 31 làm mặc định; chia bài theo chuyện còn trong cài đặt nhưng tắt sẵn (xem dưới) | 30 đoạn, khoảng 36 phút, 2,10 triệu token: 14 dùng được ngay (47 %), 15 nên sửa, 1 nên thay. Tấm chữ 38 %. **Chưa về được bản 31 (60 %), nhưng hai lần đo không cùng điều kiện**: lần đo bản 31 không có Gemini, lần này Gemini xem 71 video và soát một phần cảnh. Phải đo lại với Gemini tắt |
| 41 | Rớt mạng thì cả app chờ, mỗi phút tự thử lại rồi làm tiếp; bỏ dòng nhắc thiếu khóa Gemini; làm xong thì ghi giờ hoàn thành và tổng thời gian đã chạy. Luật chọn cảnh giữ nguyên như bản 40 | 30 đoạn, 25 phút 43 giây, khoảng 1 triệu token, không có Gemini: 17 dùng được ngay (57 %), 7 nên sửa, 6 nên thay. Video 56 %, ảnh 24 %, tấm chữ 17 %. **Về lại quanh bản 31 (60 %), nhanh hơn bản 40; người dùng nói đăng được**. 5 trong 13 đoạn hỏng là tấm chữ, 1 là tệp ảnh hỏng |
| 42 | Một phút đầu chỉ có video và trang báo; kênh yêu thích đi trước, ghi rõ cảnh nào từ kênh ngoài; sửa tệp cảnh hỏng, chữ cụt câu, nền tấm chữ, logo làm mờ thay vì cắt phạm đầu, ảnh không đứng quá lâu; bỏ chữ khoét ảnh; kênh không giới hạn, nút Xóa hết; nhật ký có bảng kênh. Mong: phút đầu 0 giây ảnh và chữ; dùng được trên 57 % (mong quanh 65 %); tấm chữ dưới 17 % (mong quanh 10 %); cảnh từ kênh yêu thích hơn 2 trong 19; không quá 30 phút | 30 đoạn, 27 phút 48 giây, 1,02 triệu token: 16 dùng được ngay (53 %), 13 nên sửa, 1 trống. Video 54 %, tấm chữ 29 %. **Không đạt**: dùng được và tấm chữ đều kém bản 41; chỉ phần phải thay ít hơn (1 so với 6). Loại 126 trong 152 cảnh (83 %). Không ra bản chính. **Tích "Chia bài theo chuyện", cũng bài Cuba**: 18 đoạn, 22 phút 30 giây, 0,89 triệu token: 10/18 dùng được ngay (56 %), video 63 %, tấm chữ 21 %, không đoạn trống, nhưng có 83 giây liền không video. **Tích, bài DFEE (tàu Ấn Độ thăm TP.HCM)**: 23 đoạn, 17 phút 54 giây, 714 nghìn token: chỉ 8/23 đoạn có hình đúng, video 30 %, tấm chữ 45 %; 12 cảnh đúng bị loại oan vì có cờ Ấn Độ. Chưa đo DFEE không tích |
| 43 | Nấc 1 của thuật toán mới ([BAN-43-THUAT-TOAN.md](BAN-43-THUAT-TOAN.md)): nút "Xem bảng hình cần tìm" lập bảng câu nào phải đúng hình gì, thiếu thì thay bằng gì. **Chưa đổi cách chọn hình**: bấm Tự tìm và cắt vẫn là cách của bản 42. Mong: người dùng xem bảng bài Cuba, không quá 1 trong 10 câu xếp sai loại hay sai người | Không đo: người dùng bảo bỏ bản 43 (02/01/2027) để làm tiếp cách "tích" của bản 42. Nút và mã đã gỡ ở bản 44, tài liệu giữ lại |
| 44 | Phát triển cách "Chia bài theo chuyện" (ô tích, vẫn tắt sẵn) từ bản 42: biết các nước cùng trong sự kiện; người phát biểu được lấy ngày khác, bom đạn thương vong phải đúng vụ; cùng người, cùng tàu được trở lại sau 3 đoạn nếu là khoảnh khắc khác; lấy đoạn khác của video đã dùng thay tấm chữ đứng liền nhau; nền tấm chữ rõ, hết lượt thì dùng lại hình rõ chứ không làm mờ, tấm con số không còn bị làm nhòe ảnh; không ngắt giữa từ ghép. Gỡ nút của bản 43. Mong ở bài Cuba có tích: không quá 20 giây liền thiếu video, video trên 72 %, tấm chữ dưới 12 %, dùng được trên 65 %, không quá 27 phút | Chờ đo |
| sau 44, chưa dựng | App ghi lại mọi cảnh ứng viên kể cả cái bị loại (`ban-ghi`), cách chọn **không đổi**; bộ thử thuật toán chạy ngoài app ([DOC.md](../scripts/thu-thuat-toan/DOC.md)) | Chưa chạy trên bài thật. Trên bài gieo, cách `chung-ky` hơn cách của app; xem CAN-LAM.md. Tính lại bản 42 theo thời lượng: dùng ngay 51 % (150 trên 294 giây) |

## Dựng file cài nhanh hơn (dùng từ bản 27)

- Đo trên cùng mã bản 25: bước dựng Windows 28,7 phút còn 12,3 phút; file cài không to hơn, cài và chạy thử đạt hết, xuất phim không chậm đi.
- Cách làm: bỏ lượt tối ưu cả chương trình ở cuối, phần giao diện dựng ở mức 1 và đọc bằng 4 luồng, giữ lại whisper giữa các lượt (trước đây lượt nào cũng
  dựng lại 6 phút vì ngày tệp mới). Bỏ sccache: đo thấy không giúp được gì.
- Lượt đầu tiên trên `main` chưa có gì lưu sẵn nên vẫn chừng 31 phút. Đổi `src/patches` hay `Cargo.lock` cũng vậy.

Việc chưa làm của mọi bản: xem `CAN-LAM.md`.

## Bản 40: về lại bản 31

Người dùng chốt ngày 31/12/2026: lấy bản 31 làm gốc, giữ giao diện và chức năng bản 39, có chữ động và tách hàng tải với hàng vẽ, bỏ cách lấy cảnh họp báo của bản 39.
Làm theo **mã thật** của bản 31 (thẻ `v0.2.14-audio-31`), so từng hàm, không theo mô tả như bản 35.

- **Về đúng bản 31** (`Asker::story` sai): câu hỏi và luật duyệt cảnh đã cắt (`gemini/v31.rs`, chép nguyên), loại cảnh cắt mất đầu, mỗi video chỉ được một cảnh dựa vào tên, trần tấm chữ 10 %,
  mỗi lúc hai lô, ba khung chia đều, không có vòng tìm theo tên người và vòng duyệt cả bài cuối. Câu tả hình cho câu phủ định và câu trừu tượng cũng lấy lại.
- **Giữ của bản sau 31**: AI mạnh đọc và tách kịch bản, TinyASR, trang báo cho đoạn mở đầu dài tới 24 giây (nửa sau là ảnh), khâu cắt tránh khung đen và mẩu cảnh lạc, chữ động, nút Tiếp tục,
  xếp ngay, tách hàng tải và vẽ, Claude soát bài, bảng tổng kết giờ, không gạch chéo cờ hay lãnh đạo Việt Nam.
- **Cách bản 39** (`footage_by_story`): tắt sẵn, kể cả với người đang dùng bản 39. Dự án đã chia theo cách đó thì vẫn làm nốt theo cách đó.
- Nhật ký có dòng `chosen for as version 31 did` để biết bài chạy cách nào.

## Bản 39: chia bài theo chuyện

- Một thay đổi chính về cách chọn hình. Mong: đoạn dùng được ngay từ 59 % (bản 36) lên từ 70 %.
- Lời đọc được máy cắt thành mẩu nhỏ, AI chỉ trả số mẩu nên không thể sai chữ. Khối đổi khi **thứ cần thấy** đổi. Máy kiểm bảng của AI, sai thì hỏi lại một lần, vẫn sai thì vá; không ai trả lời thì chia như cũ (`concat-host/src/gemini/story.rs`, `script.rs`: `pieces`, `Block`).
- Khối dài trên 145 chữ được tách ở cuối câu. Mỗi khối có A (đúng chuyện), B (cùng sự kiện), C (không khí). C chỉ được dùng ngay với cảnh nền; với sự kiện, nhân vật đã qua thì từ vòng hai; với lời phát biểu, trích dẫn, vật cụ thể thì không bao giờ.
- Tìm tiếng Anh kiểu tên tin ngay vòng đầu; vòng hai dùng câu rộng hơn có sẵn của sự kiện, không hỏi AI thêm.
- Khâu soát trả lời hình thuộc mức nào và có làm người xem hiểu sai không. Sai vật, sai việc, hoặc cáo buộc bị chiếu như việc thật thì loại.
- Công tắc "Chia bài theo chuyện, ba mức hình (cách mới)", mặc định bật. Bài đã chia đoạn thì giữ cách đã chia: muốn so hai cách phải làm hai dự án.
- "Lưu các hình đã soát", mặc định tắt: hình và lời chấm vào thư mục `soat-hinh` trong thư mục dữ liệu của app.
- Cuối nhật ký có bảng tổng kết giờ (1a của 36A).
- **Chưa thử:** hai câu hỏi mới với AI thật; YouTube thật; tỷ lệ chia khối đúng ý (người dùng đọc bảng, đạt khi từ 90 %).

## Sau bản 37: Claude soát bài, app tự sửa (vào bản cài kế tiếp, từ 39)

- Xếp xong thì app tự gọi Claude Code của người dùng chạy ngầm. Claude chỉ có 3 lệnh: đọc bài, xem bảng ảnh, ghi nhận xét (`concat --mcp review`, `panes/footage/script/review.rs`). Không có công cụ nào khác, không hỏi quyền, không cửa sổ đen. Dừng hay tắt app thì Claude tắt theo (`concat-host/src/claude.rs`).
- App tự tính phần trăm đúng. Dưới mức (mặc định 70 %) thì tìm lại và thay các cảnh "nên thay", sai nặng trước. Từ mức trở lên chỉ sửa cảnh sai người, sai nước, sai việc (`mend.rs`).
- Tìm đủ rồi mới thay một lần: hoàn tác một bước là về hết. Cảnh sửa tay không bị đụng. Không tìm được cảnh chắc chắn đúng thì giữ cảnh cũ, không thay bằng tấm chữ. Mỗi bài tự sửa một lượt, lượt sau phải bấm.
- Trang "Theo kịch bản" có: kết quả soát, tới chỗ đó, lấy lại cảnh cũ, nối và gỡ Claude, mức phần trăm, model, lấy lại bản sao dự án.
- Đã thử: Claude giả trong bài thử tự động (`thu_app.py --review`); chương trình Claude Code thật 2.1.358 với máy chủ giả, nhận đúng tham số và chỉ thấy 3 lệnh.
- Kết quả (31/12/2026, Linux): concat 353, concat-host 390 (hỏng 1: `crash::tests::a_crash_says_what_it_was_and_where`, hỏng từ trước ở máy ảo này, chưa rõ vì sao), concat-mcp 14; bài thử thường chỉ hỏng mục TinyASR vì bản dựng gỡ lỗi quá chậm cho hạn 300 giây.
- Tự soát chỉ chạy khi mọi đoạn đều có cảnh. Còn đoạn thiếu cảnh thì bấm "Soát ngay".
- **Chưa thử:** Claude thật soát bài thật, Windows, AI và YouTube thật khi tìm cảnh thay, bài 80 đoạn.

## Bản 35

Bản 34 đo được 45 %, kém bản 28 (61 %). Người dùng chốt ngày 30/12/2026: thuật toán bản 28, giao diện bản 34.

- **Chọn cảnh**: lấy lại các bước của bản 28. Bỏ của bản 34: trần token trong các vòng tìm, loại thẳng tay khi "thiếu chủ thể", mượn ảnh đoạn bên cạnh. Giữ những gì sinh sau bản 28 mà người
  dùng đã chốt: không nền trắng bôi vàng, không trùng hình, không đoạn trống, tối đa 3 trang báo ở đoạn đầu.
- **AI mạnh**: đọc và tách kịch bản (từ bản 33). Thêm: cảnh lưng chừng do model việc khó quyết, được cứu cả cảnh model thường đã loại. Trần 45 câu như cũ.
- **Tấm chữ**: đoạn dài thì phần đầu là chữ trên ảnh, phần sau là ảnh. Năm kiểu động: nơi chốn, người phát biểu, hai bên, dồn dập, lời nguyên văn (không đúng từng chữ thì không để trong dấu trích).
- **TinyASR** (đo trên 5 bài ghép, 25 phút, 4.251 từ, chạy thẳng trong app trên Linux): sai từ 6,0 %, đưa tên riêng thì 4,7 %; câu lệch quá 1 giây 6/144, đưa tên riêng 5/144; lệch trung bình
  +0,07 giây. `words::settle` đã đủ, không cộng thêm số bù nào.
- **Xếp ngay**: cảnh AI chắc chắn thì xuống dòng thời gian liền; duyệt cuối đổi được khi cảnh còn nguyên như lúc xếp; cảnh người dùng đã sửa thì không đụng.

### Đo bài thật "test 36" (31/12/2026, 32 đoạn, 293,3 giây lời đọc)

| Bản | Dùng được | Nên sửa | Nên thay | Phút | Token chưa nhân hệ số |
|---|---|---|---|---|---|
| 28 | 22/36 (61 %) | 10 | 4 | 32,1 | 809 nghìn |
| 34 | 17/38 (45 %) | 15 | 6 | khoảng 42 | 1.378 nghìn |
| 35 (bản cài 36) | 19/32 (59 %) | 10 | 3 | 22,4 + 19,5 | 898 + 813 nghìn |
| 38 (36A, chat khác) | 13/29 (45 %) | 13 | 3 | khoảng 34,5 | 1.020 nghìn |
| 39 | 6/19 (32 %) | 10 | 3 | khoảng 26 | 1.250 nghìn |

- Bài chạy **hai lượt** (dừng giữa chừng) nên phút và token không so ngang được. Riêng lượt 1, còn 17 đoạn chưa có hình, đã vượt cả bài của bản 28.
- Hình: video 51,9 %, ảnh 32,7 %, trang báo 4,2 %, chữ 11,2 %, trống 0.
- Chia đoạn: `gpt-6-sol` trả lời cả 4 câu, không phải Gemini.
- TinyASR chạy thật, 18 giây cho cả bài, không rơi về Whisper. Mốc đoạn kiểm được lệch tối đa 0,16 giây; 17/31 mốc nằm giữa lời nói liền, không kiểm được.
- Xếp ngay: 12/36 cảnh xuống trước, cảnh đầu sau 7,5 phút. Không cảnh nào bị đổi sau đó.
- Chữ động: AI soạn 13 lần, không tấm nào vào bài. Chỉ 3 đoạn phải dùng chữ, đều ra kiểu cũ.
- Token vòng `Same`: 429 nghìn (lượt 1), 255 nghìn (lượt 2). Lượt 2 `Akin` 156, `Kind` 142 nghìn, lấp thêm 3 đoạn.

## Bản 34

Vì sao đổi: bài thật của bản 32 chỉ có 5 cặp câu tìm cho 35 đoạn, 10 đoạn bị lượt duyệt cuối chê mà không đoạn nào được đổi, hai vòng cuối mất 21 phút cho 9 đoạn.

- **Câu tìm riêng**: người tách kịch bản ghi thêm `vi`, `en` cho từng cảnh khi nguồn chung không ra đúng hình; tìm bằng câu riêng trước, câu chung sau.
- **Một đoạn một hình** (`apart`): hai cảnh khác người hay khác nước không gộp làm một đoạn. Mệnh đề nối tiếp giữ nước của câu trước.
- **Giữ ý gốc** (`Open::own`, `come_back`, `names_its_own`): đạo diễn không được thay người mà chính câu đã nêu; hình minh họa tìm không ra thì quay về ý gốc; người, nước bắt buộc lấy từ ý gốc.
- **Đạo diễn chỉ sửa tên** thì nay được nhận (trước đây bị bỏ vì không kèm ý hình).
- **Tấm chữ luôn có ảnh** (`laid_out`, `under`, `photo_near`): ảnh của đoạn, rồi ảnh nhân vật chính, rồi ảnh đã duyệt gần nhất. Không có ảnh nào cả bài mới dùng nền tối, chữ to ở giữa.
- **Tư liệu đúng người** (`Verdict::archive`): sai dịp nhưng đúng người có tên thì được dùng khi không có gì hơn, ghi rõ là hình tư liệu và để dấu nên xem lại.
- **Nối cảnh bên cạnh** (`beside`, `goes_on`) trước khi dùng chữ; vẫn cắt và chấm lại với lời của đoạn đó.
- **Không cắt đi cắt lại một chỗ** (`was_double`); sau ba lần trùng thì nới ngưỡng giống nhau cho đoạn không đứng cạnh.
- **Hạn thời gian** (`LAST_LOT` 23, `MENDED` 26 phút cho bài 5 phút, bài dài thì thêm theo căn bậc hai): hết giờ thì sang bước dùng những gì đã có.
- **Chia token và giờ theo đoạn còn lại** (`TOKENS` 820 nghìn, `affordable`, `share`): lấy phần còn lại chia cho mức một đoạn vừa tốn, ra được bao nhiêu đoạn thì chọn đoạn trải đều cả bài, chuỗi trống dài nhất được cắt trước; hết token vẫn còn 4 suất. Lượt tìm thêm lúc duyệt cuối cũng chọn như vậy, không lấy mấy đoạn đầu.
- **Một câu hai vật** (`then`, `turned`): ngay trong lượt tách kịch bản, model ghi chỗ câu sang vật khác; app cắt lời đúng chỗ đó, mỗi nửa một hình, một câu tìm. Nửa nào dưới 7 tiếng (khoảng 2 giây) thì không tách.
- **Dành 10 % token cho duyệt cuối** (`KEPT`); vòng hai tính cả lô đang chạy (`dear_with`); đoạn mở đầu được ưu tiên gấp đôi khi chia.
- **Duyệt cuối bằng ảnh, có chọn lọc** (`seen_again`, `risk_of`): chỉ cảnh bị nghi sai, cảnh mới qua model nhỏ (ba khung) và cảnh khác mục tiêu gốc (một khung); tối đa 10 cảnh. Đúng thì thôi không tìm lại, sai thì vào danh sách tìm thêm. Cảnh từng bị loại mà phải dùng thì tìm thêm luôn, không hỏi lại.
- **Nhớ hình của chỗ đã cắt** (`known_double`): đoạn khác được giao đúng chỗ đó thì so bằng hình đã nhớ, không tải và cắt lại. Cuối nhật ký có số lượt cắt, đạt, trùng và tránh được.
- **Đầu, đuôi đen** (`black_ends`): cắt lại một lần lệch khỏi khúc đen rồi mới chấm. **Ảnh khác dịp** (`archived`): luôn ghi rõ là hình tư liệu.
- **Duyệt cả bài** (`long_words`, `sought_again`): báo chuỗi chữ quá 7 giây; đoạn bị chê mà không có cảnh dự phòng được tìm thêm một lượt, tối đa 6 đoạn, không có gì hơn thì giữ cảnh cũ.

Chưa biết cho tới khi chạy bài thật: các mốc 70 % dùng được, dưới 30 phút, dưới 900 nghìn token, chữ dưới 10 %.

## Kết quả bản 31 trên máy thật (30/12/2026)

Chấm bằng mắt trên ba khung hình mỗi cảnh, một người chấm một lần. Bản 30 chạy không có giọng đọc nên so chỉ gần đúng.

| Bản | Dùng được | Nên sửa | Nên thay | Phút | Token chưa nhân hệ số |
|---|---|---|---|---|---|
| 28 | 22/36 (61 %) | 10 | 4 | 32,1 | 809 nghìn |
| 29 | 20/35 (57 %) | 11 | 4 | 24,2 | 951 nghìn |
| 30 | 20/36 (56 %) | 12 | 4 | 28,7 | 1.024 nghìn |
| 31 | 21/35 (60 %) | 10 | 4 | khoảng 28 | 995 nghìn |

- Tỷ lệ hình: video 64,8 % (mốc 55–65, đạt), ảnh 15,4 % (mốc 25–35, thiếu), trang báo 3,1 % (1 tờ, đạt), tấm chữ 16,8 % (trần 10, vượt 20 giây), trống 0.
- Cảnh cắt ra 133, bị loại 98 (74 %, bằng bản 30). Hay gặp nhất: ghép nhiều cảnh 19, sai vật 15, sai việc 13, sai ý 11. Luật mới "nothing in it that tells of it" chỉ dùng 4 lần, 3 lần có vẻ loại oan.
- Bốn đoạn phải thay: 13 (máy bay điện mặt trời thay cho thiết bị tấn công), 14 (khách thăm bảo tàng thay cho kho vũ khí), 25 (người tập bắn súng, ngược ý câu), 26 (ngoại trưởng thay cho người đứng đầu nhà nước).
  Dấu nên xem lại bắt được 3 trong 4, sót đoạn 13.
- Gạch chéo đỏ dùng một lần, đúng.

## Kết quả bản 27 trên máy thật (29/12/2026)

Bài 39 đoạn, 14 đoạn có sẵn, tìm 25 đoạn còn lại: đủ 39/39, 20 phút, 48 giây mỗi đoạn (bản 25: 88 giây, dừng ở 14). 68 câu hỏi, 0 câu im hay bận, 490 nghìn
token chưa nhân hệ số. Việc thường `kimi-k3.2-flash` (7 giây mỗi câu), việc khó `gpt-6-sol` (11 giây). 25 đoạn mới: 11 video, 4 ảnh, 2 trang báo, 8 thẻ chữ.
Còn dở: YouTube chặn 37 lần từ phút thứ 11 mà app không nhận ra (sửa ở bản 28); video họp báo tháng 4 lọt vào đoạn 14 và 18 (sửa ở bản 28); thẻ chữ đoạn 38
bắt đầu giữa câu, cảnh lễ mở đại sứ quán ở đoạn 13, chặng `Same` mất 8,6 phút mà chỉ 21 % là chờ model (xem `CAN-LAM.md`). Soi 39 cảnh: báo và thẻ chữ 57 % thời lượng, video 36 %, ảnh 7 %; 27 cảnh dùng được
ngay, 8 nên sửa, 4 nên thay; lệch lời đọc nhiều nhất 0,04 giây, không khung đen, 38/39 cảnh 1080p.

## Bản 29

- **Soi luật mới bằng nhật ký thật** của bản 28 (30 cảnh nhận, 31 cảnh loại) trước khi viết: ba luật nghe hợp lý phải sửa hoặc bỏ, xem `CAN-LAM.md`.
- **Giữ cảnh đã đạt** (`passed` trong `cut_lot`): cùng khung giờ, cùng khung hình thì không chấm lại. Đây là lỗi làm mất cảnh 90 điểm ở đoạn 9.
- **Lỗi của cả video** (`Faults`, `spoilt`, `aged`): đoạn thấy lỗi bỏ cả video; hai đoạn cùng thấy thì bỏ cho cả bài. Sai lần thì chỉ bỏ cho đoạn kể sự kiện.
- **Tìm YouTube** (`videos`): kênh ưa thích và cả YouTube hỏi cùng lúc; kênh chỉ quét bằng cách viết đầu; kênh hai lần liền không có gì thì thôi trong lượt đó.
- **Mở đầu** (`OPENS` 20 giây): không dùng ảnh tĩnh, thẻ chữ khi còn tìm được hình động.
- **Trang báo** (`closed_up`, `column`): bỏ khoảng trống cao từ 170 điểm ảnh, phóng tới trọn cột chữ. Đã vẽ thử trên trang thật của Tuổi Trẻ, Thanh Niên, VietNamNet.
- **Một hàng** (`lay_scene`, `gathered`): lượt sau vào hàng của lượt trước, chỗ đã có cảnh thì lên hàng trên; nút gộp cho dự án cũ.
- **Chờ đo thật**: số phút, số cảnh bị loại, token; model có chấm đúng ba câu hỏi mới (`belied`, `headless`, câu phủ định) hay không.

## Đo bản 28 trên bài thật (29/12/2026, 36 đoạn làm từ đầu, 293,5 giây lời đọc)

| | Bản 27 | Bản 28 |
|---|---|---|
| Đoạn làm được | 25 đoạn còn lại | 36/36 |
| Thời gian | 20,2 phút, 48 giây một đoạn | 32,1 phút, 53 giây một đoạn |
| YouTube chặn | 37 lần từ phút 11 | 0 lần, dù đọc 91 video |
| Token đọc và viết | khoảng 566 nghìn | khoảng 809 nghìn |
| Trang báo và thẻ chữ | 57 % thời lượng | 24,5 % |
| Video YouTube | | 67,6 % (ảnh 7,9 %) |
| Bị loại khi soát | 22/40 cảnh | 32/68 cảnh |

Hai lượt không giống hẳn: bản 27 đã có sẵn 14 đoạn. Từng chặng: đọc bài 2,2 phút; tin chính 3,5; `Same` 13,4; `Akin` 7,8; `Kind` 5,0.
Model chỉ bận 617 trên 1932 giây. 34 khoảng im trên 10 giây cộng lại 929 giây; dài nhất đều ở lúc tìm YouTube đầu mỗi lô:
111, 91, 73, 61 giây. 23 lần chép nguyên hỏng ("unknown timestamp") trên 10 video.
Nhìn bằng mắt 41 cảnh của 36 đoạn: 22 đoạn dùng được, 10 nên sửa, 4 nên thay (6, 10, 24, 28). Không cảnh nào có chữ chìm (bản 27 có 3). Mọi cảnh nằm chung một hàng.
Lỗi thấy được ghi ở `LOI-DA-GAP.md`, việc cần làm ở `CAN-LAM.md`.

## Bản 28

- **Danh sách** (`shop.rs`): tên model đọc bằng khóa ở `/models`; hệ số, model xem được ảnh hay không, model làm ảnh hay tiếng thì đọc ở bảng JSON có sẵn
  trong trang chủ shop (không gửi khóa tới trang đó). Một nơi không đọc được thì dùng nơi kia; cả hai không được thì giữ bản cũ. Mỗi ngày một lần, khi mở
  Kho cảnh. Giữ trong `shop.json` cạnh cài đặt, không có khóa trong đó.
- **Đề 30 câu** (`exam.rs`, `examined`): 14 câu duyệt cảnh, 12 câu chọn đúng một trong 12 ảnh (5 câu không ảnh nào đúng), 4 điều về từ khóa. 5 câu khó hỏi lại
  lần hai, đổi ý thì trừ điểm. Đạt là từ 26 câu. Đứt mạng thì hỏi lại một lần; hết khóa, đứt mạng tiếp thì không tính là model kém.
- **Tự thi** (`due`): chỉ model mới có từ lần đọc thứ hai, của Gemini, GPT, Claude, Grok, xem được ảnh, hệ số tới ×2, không phải bản thử hay bản gắn ngày. Trần 200
  nghìn token mỗi tuần (đã nhân hệ số), 0 là tắt. Bắt đầu tìm cảnh thì việc thi nhường chỗ.
- **Gợi ý** (`weigh`): đúng ngang (kém tối đa 1 câu) mà rẻ hay nhanh hơn 30 %, hoặc đúng hơn 3 câu mà không đắt hơn. Người dùng bấm mới đổi. Nhóm Khác chỉ
  được gợi ý khi chính người dùng tích cho làm đề, và không bao giờ tự thay con khác. Câu lâu nhất quá 60 giây thì không gợi ý cho việc thường, quá 100 giây thì
  không gợi ý cho việc nào.
- **Dùng thử**: hết một bài mà model mới hỏng từ 4 lần và quá một phần tư số câu thì tự về con cũ (`gives_way`).
- **Bị gỡ** (`without_gone`): chuyển sang con đã đạt đề, báo một dòng. Thứ tự dự phòng khi đang làm bài: model đã ghi, con đã đạt đề, 3.8 Flash, gpt-6-luna.
- Chữ mới trong phần này chỉ có tiếng Việt và tiếng Anh; các thứ tiếng khác tạm hiện tiếng Anh.
- **Soát mã trước khi đẩy**: hai lượt nhận xét của người dùng, chi tiết và các ý không làm ở `LOI-DA-GAP.md`. Đáng chú ý: khóa shop bị hỏi trên 8 tấm ảnh thì chia
  đôi, ảnh tĩnh phóng 3 lần thay vì 4 (đo: nhẹ hơn khoảng 40 %, không giật hơn), cảnh gần đạt không phải cắt lại.
- **Chưa thử thật**: token thật của một lượt thi (ước 35 nghìn trước hệ số), điểm của các model thật, khóa thật với trang chủ shop.
- **Đo thật bằng đề 14 câu của bản 27** (khóa thật): kimi-k3.2-flash 14/14, câu ngắn 33 giây, câu dài 13 giây, 14,4 nghìn token; glm-5.3-flash 14/14, 127 và 32 giây, 12,3 nghìn;
  gpt-6-sol 14/14, 142 và 27 giây, 11,7 nghìn. gemini-3.8-flash 13/14 (cho lọt 1 ảnh sai), 32 và 21 giây, 23,3 nghìn;
  gpt-6-luna 12/14 (gạt nhầm 2 ảnh đúng), 49 và 23 giây, 11,9 nghìn; hy4.1-flash không trả lời vì shop bận. Ba con đúng hết nên đề 14 câu quá dễ, khác nhau là ở tốc độ.

- **Bớt chữ** (`WORDS` 30 %, `CARDS` 7 giây): thẻ chỉ vẽ sau khi tìm hết hình; thẻ dài thì nửa sau là ảnh; tính cả báo và thẻ có sẵn trong dự án.
- **Loại thêm**: chữ chìm kho phim, dòng tên người làm, khung hẹp giữa hai viền, phim cũ cho chuyện nay, cả video của lần khác.
- **YouTube chặn**: nhận ra, nghỉ 4 phút, làm tiếp bằng nguồn khác, xong bài báo một câu.

## Bản 25

- **Flash chậm** (`answered_by` trong `gemini.rs`): khóa trung gian mà một câu quá giờ thì hỏi lại chính câu đó một lần; vẫn không được thì
  model ấy chỉ nghỉ 45 giây. Chờ lâu hơn cho mỗi câu (100–120 giây). Không còn gọi gemini-3.1-pro.
- **Hai ô model**: "việc thường" (mặc định gemini-3.8-flash) và "việc khó" (để trống thì dùng chung). Việc khó là câu đạo diễn và xem lại
  cảnh còn ngờ; việc thường không bao giờ sang model việc khó. gemini-3.8-flash luôn là dự phòng.
- **So thử model** (`compared`, `held_together`): lấy tối đa 6 cảnh đã chọn của bài đang mở, mỗi cảnh hỏi một lần với lời đúng và một lần với
  lời sai; ghi nhận đúng, loại đúng, số giây, token. Cảnh đem thử là do app chọn nên chỉ là dấu hiệu, không phải bằng chứng.
  Xong thì app tự điền hai ô (`picked`): việc thường là model rẻ nhất trong nhóm gần bằng tốt nhất, việc khó là model tốt nhất; không model nào đủ
  đúng thì giữ nguyên. Cho cảnh sai lọt qua bị tính nặng gấp đôi loại nhầm cảnh đúng.
- **Thử khóa** hỏi từng model đã điền và hiện danh sách model khóa mở được, nếu shop có trả danh sách (`/models`).
- **Cắt và soát cùng lúc** (`cut`, `cut_lot` trong `auto.rs`): chia lô 6 cảnh, vài lô chạy song song; đoạn không có gì để cắt không chiếm chỗ.
- **Bỏ** việc so vật và nơi với video bình luận (50 đoạn, 10 phút, được 3 cảnh). Sự kiện vẫn so.
- **Chưa thử thật**: số phút, token, tỉ lệ đúng; model ngoài Gemini mới chỉ qua "Thử khóa" (gpt-6-luna, glm-5.3-flash xem được ảnh), chưa
  chạy cả bài; danh sách model của shop thật.

## Bản 24

- **Đạo diễn** (`directed` trong `gemini.rs`, `steer` trong `auto.rs`): một câu hỏi đọc trọn bài, tìm nhân vật chính (tên, tên khác,
  là gì, nhìn ra sao), nghĩ lại phần mở đầu và những câu không có hình riêng, chỗ nhắc lần đầu một thứ quan trọng khác. Mỗi
  đoạn được 2–3 ý; ý sau dùng khi ý đầu không tìm ra. Trang báo mở đầu phải có tên nhân vật chính trong câu bôi vàng.
- **Chia việc giữa các model**: bản Pro chỉ nhận câu đạo diễn và xem lại cảnh khó mà Flash cho qua nhưng còn ngờ (tối đa 30 cảnh một
  bài, chờ 80 giây, không trả lời thì giữ lời Flash). Việc thường không bao giờ bắt đầu bằng Pro. Pro bác cảnh nào thì nhật ký ghi
  "turned down on a second look".
- **Độ nghĩ**: việc nhẹ và xem lại "low", việc nặng và đạo diễn "medium" (`thinkingLevel`, `reasoning_effort`); bên nào không nhận thì hỏi lại không kèm.
- **Token đi đâu** (đo ở bản 23): 90% là phần model đọc, chừng 12 nghìn token một câu hỏi, đoán chủ yếu là ảnh. Bớt chữ chỉ được một phần nhỏ;
  muốn bớt nhiều phải gửi ít tấm ảnh hơn. Đo theo từng loại câu hỏi ở bản 24 rồi mới sửa.
- **Bớt token**: phần lớn câu hỏi kèm bản tóm tắt nhân vật chính và 1200 chữ đầu thay cho 5000 chữ đầu của bài; bỏ hẳn việc hỏi thêm
  model nhỏ để so sánh (`so-sanh-gemini.txt` không còn).
- **Nhanh hơn**: tìm báo, đọc video cùng chuyện, vật và nơi, tấm chữ, soát cảnh chạy cùng lúc (2 lượt với khóa miễn phí, 3 lượt khi có khóa
  mua). Khóa trung gian giãn 1,1 giây một câu tính chung mọi model, vì shop cho 60 câu một phút trên mỗi khóa.
- **Soát**: hỏi riêng có đúng vật, đúng việc không, một mục sai là bỏ; tên hay số hiệu đọc được trong hình khác lời đọc thì app tự bỏ;
  hình đứng yên thứ ba liền nhau bị trừ điểm.
- **Nhật ký**: mỗi câu trả lời ghi model, loại khóa, số giây, token đọc và viết; mỗi chặng ghi phút thứ mấy.
- **Chưa thử thật**: số phút, số token và tỉ lệ đúng trên bài thật; xem lại cả phần mở đầu một lượt cho liền mạch thì chưa làm.

## Bản 23

- Mục "API" riêng ở Kho cảnh, ngay dưới "Đã tải": gom mọi khóa, nút "Thử khóa" từng loại, chọn loại khóa và thứ tự dùng.
  "Theo kịch bản" chỉ còn một nút bấm sang.
- "Đã tải": đánh dấu nhiều mục, chọn tất cả, xóa mục đã chọn, đếm đúng số thật. Xóa ở "Phương tiện" thì xóa luôn trong kho
  (có công tắc để tắt).
- Mục "Đăng lên": đưa phim đã xuất lên Google Drive và kênh YouTube của người dùng (`share.rs`). Mặc định Riêng tư; tự đăng
  sau khi xuất là tùy chọn, mặc định tắt. Người dùng tự tạo mã ứng dụng Google, app không kèm mã nào. Mất mạng giữa chừng
  thì gửi tiếp chỗ dở; xuất phim nữa khi đang đăng thì xếp hàng.
- Bớt chờ: model nhỏ báo bận thì cho nghỉ 45 giây và hỏi model kia ngay; câu bị treo chờ 50–75 giây thay vì 100; YouTube
  chặn 4 lần liền thì để yên 4 phút, dùng nguồn khác.
- Hết tiếng rè khi kéo thanh thời gian lúc đang phát: đang kéo thì im, dừng tay thì phát lại; phát, dừng, nhảy chỗ đều có
  mép êm 5 mili giây.
- **Chưa thử thật**: đăng bằng tài khoản Google thật, số phút bớt được trên một bài thật.

## Thời gian đi đâu (đo từ nhật ký, phút, ước tính)

| | Bản 19 | Bản 20 | Bản 22, bài 93 đoạn |
|---|---|---|---|
| Tổng | 35,8 | 37,6 | **83,3** |
| Gemini bận hay hết lượt | 5,7 | 1,3 | **20,3** |
| Gemini trả lời | 10,2 | 10,8 | 22,1 |
| Báo | **7,8** | 1,4 | 3,4 |
| Ảnh, kho | 4,2 | **9,2** | 7,3 |
| YouTube | 4,2 | 8,3 | 17,8 |
| Cắt, tải | 3,2 | 5,7 | 11,0 |

Bản 22: Gemini bận 98 lần (76 của `3.5-flash-lite`); YouTube đòi "not a bot" ở 57 video, mở một video mất 18 giây (bản 20:
12,5). 56 đoạn cuối phải tìm riêng, hết 45 phút.

## Bản 22 chạy thật cho thấy (93 đoạn, bài về khí tài)

- 93/93 đoạn có hình. 77 cảnh (không tính 15 tấm chữ, 1 trang báo): đúng 42, tạm 18, sai 17. Bản 20, cùng cách tính: đúng 25,
  tạm 25, sai 8 trên 58 cảnh. Hai bài khác chủ đề và hai lượt chấm khác nhau nên chỉ so được đại khái.
- 7 trong 17 cảnh sai là nhầm loại khí tài, có cảnh chữ trong hình ghi rõ tên khác mà vẫn được 100 điểm. 5 cảnh sai hành động.
- Điểm Gemini không phân biệt được: cảnh sai trung bình 82,4, cảnh tạm 82,8. Nhãn "tương tự" chỉ đúng 4 trên 19.
- Hình tĩnh (ảnh, tấm chữ, trang báo) chiếm 45% thời lượng, có lúc 4 cảnh liền.
- Pixabay 7 trên 8 đúng; YouTube 25 trên 44; ảnh 10 trên 25.

## Hướng dẫn chọn hình: mở đầu và nhân vật chính

Chủ app yêu cầu, **chưa có trong mã**. Áp dụng cho mọi chủ đề, không ghi cứng tên hay từ nào vào mã.
Ý chính: xem vài hình đầu là người xem biết ngay bài nói về **cái gì, tên gì, hình thù ra sao**.

**Đây là cách nghĩ, không phải khuôn.** AI làm như đạo diễn: đọc cả bài, hiểu người xem đang cần thấy gì ở câu này, tự nghĩ ra vài ý hình
khác nhau, đi tìm, rồi chọn ý hay nhất trong những thứ **tìm được thật**. Thứ tự và con số bên dưới là gợi ý, AI được làm khác khi có
lý do tốt hơn; không viết thành một dãy điều kiện trong mã. Mỗi bài nên mở một kiểu.

Chỉ bốn điều là cứng, do mã giữ: không nhầm người, nước hay vật; trang báo và câu trích phải thật; không dùng kênh cần tránh;
không dùng một video quá 3 đến 4 lần.

1. **Tìm nhân vật chính trước khi tìm hình.** Đọc cả bài một lần, ghi ra: tên, các tên gọi khác, là loại gì, của nước nào, trông thế nào.
   Có thể là đồ vật, người, nơi chốn hay sự kiện.
2. **Mở đầu ưu tiên báo.** Tìm báo Việt Nam có tên nhân vật chính trong tít, chỉ cần nói về nó, không cần đúng từng ý của câu đang đọc.
   Có báo nước ngoài thì tốt, không có thì thôi. Trang báo vẫn là trang thật, bôi vàng nguyên văn, hiện tên báo.
3. **Thứ tự ở mở đầu:** trang báo có tên nó, rồi video quay đúng nó, rồi ảnh báo chụp đúng nó, rồi tấm chữ ghi tên nó.
   Trong 3 hình đầu phải có ít nhất một hình thấy rõ toàn bộ hình dáng.
4. **Câu không có hình riêng thì quay về nhân vật chính.** Ví dụ "cộng đồng mạng xôn xao", "nhiều người đặt câu hỏi", lời chào, câu
   chuyển ý: không tìm cảnh lướt điện thoại hay đám đông. Ngoại lệ: câu nói về một bài đăng cụ thể, hoặc cả bài nói về mạng xã hội.
5. **Mỗi hình một góc.** Toàn thân, cận cảnh, đang hoạt động, người dùng nó, trang báo. Không lặp một hình, không quá 2 hình tĩnh liền nhau.
6. **Nhân vật mới giữa bài cũng phải giới thiệu.** Lần đầu nhắc tới một thứ quan trọng khác thì có hình rõ của chính nó.
7. **Không lấy thứ na ná thay cho nó.** Khác tên, khác loại hay khác nước thì bỏ. Không có hình thật thì dùng trang báo hoặc tấm chữ.

Ví dụ: bài về một tên lửa mới, câu mở "Cộng đồng mạng đang xôn xao". Đúng: trang báo có tên tên lửa đó, hoặc video, ảnh của chính nó.
Sai: người lướt điện thoại, hoặc một tên lửa khác.

Chỗ phải sửa trong mã: bảng `THINGS` trong `script.rs` đang đổi "mạng xã hội" thành "smartphone social media"; lời nhờ AI chia câu
(`script::request`) mới dặn chung chung; lượt tìm báo cần có tên nhân vật chính cho các đoạn mở đầu.

## Việc sau

- Cách giao bản mới: bản cài dựng xong thì đưa người dùng tải ngay từ trang chạy của GitHub (ghi rõ là bản dùng sớm, chưa thử trên
  Windows), máy vẫn chạy thử tiếp; đạt hết mới đưa link chính thức. Lỗi thì sửa rồi báo phải cài lại.
- Dựng bản cài nhanh hơn: người dùng đã cho thử ở nhánh riêng sau khi có bản 24, chạy ổn mới đưa vào `main`.

- Đưa "Hướng dẫn chọn hình" ở trên vào app.
- **Chỉ làm khi chủ app bảo:** đổi tên app thành **HBHStudio** (đã chốt) và đổi biểu tượng (`TRADEMARK.md` của Concat gốc yêu cầu bản sửa đổi phát cho người khác phải có tên và biểu tượng
  riêng), thêm công tắc bật tắt cập nhật. Đổi tên phải giữ nguyên thư mục dữ liệu và khóa, mở được dự án cũ, bản cũ cập nhật lên được, và vẫn
  ghi rõ là dựa trên Concat, giữ giấy phép AGPL.
- Tên đọc được trong hình khác tên trong lời thì loại thẳng. Soát riêng ba câu: đúng vật, đúng việc, đúng bối cảnh; trượt một
  câu là loại, không gộp thành một điểm. "Tương tự" thì tìm thêm một lượt, không có mới dùng tấm chữ.
- Không quá 2 cảnh tĩnh liền nhau.
- Cho các khâu chạy gối nhau (vừa tìm báo, ảnh vừa mở YouTube, vừa cắt vừa soát): cách duy nhất rút hẳn thời gian.
- Nhật ký nên ghi số bản, giây từng lần hỏi Gemini, và khâu nào mất bao lâu.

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

## Bản 21

- Khóa Gemini có ba loại: miễn phí, trả tiền chính gốc Google, và mua qua trung gian (có ô địa chỉ máy chủ). Mỗi loại
  gắn bao nhiêu khóa cũng được, tích để dùng riêng hay kết hợp; thứ tự dùng có Tự động, Tiết kiệm, Tốt nhất
  (`gemini::Order`, `asked_in_turn`). Có nút thử khóa, có dòng cho biết bài này mỗi loại đã dùng bao nhiêu.
- Khóa trung gian (bản 22): gọi `địa chỉ/chat/completions` trước, đúng như shop hướng dẫn; không được mới thử thêm `/v1`
  rồi kiểu Gemini (`gemini::Road`); tên model điền tay được; hỏi thử một tấm ảnh đỏ, máy chủ nào không chuyển
  ảnh thì chỉ được hỏi việc đọc chữ; không gửi cả video qua đó.
- Mỗi đoạn có mức dễ, vừa, khó (`script::Level`), nước phải đúng và thứ không được thấy. Mức do Gemini chấm, mã nâng lên
  nếu thấp quá. Lite soát đoạn dễ và vừa, còn ngờ thì hỏi model lớn; đoạn khó và 10 đoạn đầu hỏi model lớn. Đoạn dễ
  không còn bị ghi "nên xem lại" chỉ vì Lite soát.
- Soát hỏi cờ nước nào, quay ở đâu, quay thật hay vẽ; **mã** so với nước cần có (`against`), không tin mỗi chữ "ok".
- Báo: tìm bằng hai câu ngắn, Gemini đọc các tít rồi mới mở bài (`press::heads`, `gemini::headed`); chép lệch vài chữ
  mà đúng số thì lấy đúng câu trong bài. Đoạn nào không có báo thì nhật ký ghi vì sao.
- Dải chữ: cắt; cắt mất đầu người thì lấy chỗ khác của chính video đó; không có thì làm mờ dải ấy.
- Tấm chữ: xuống dòng theo cụm từ do Gemini chia (phải đúng từng chữ), không có thì mã chia tránh cắt giữa cụm. Ảnh nền
  được soát như một cảnh, có chữ riêng thì bỏ.
- Tên người mà lời đọc không có thì bỏ, không đi tìm.
- Xóa nhiều mục bằng phím Delete hay chuột phải. Kéo được mép bảng bên phải hẹp hơn, tay nắm luôn nhìn thấy.

## Bản 20

- Báo: mỗi báo hỏi từng lượt một, nhớ kết quả, bị từ chối thì chờ rồi hỏi lại.
- Sự kiện có nhiều lần: phải đúng lần thứ mấy, đúng năm; Gemini xét và mã tự so thêm một lượt.
- Gemini 3.6 Flash chọn hình trước, 3.8 Flash để dành cho nghĩ và soát; hết lượt của mình thì dùng lượt của nhau, sau cùng
  mới tới bản Lite. Mọi cảnh, kể cả Pixabay, đều được soát. Chỉ Lite soát thì ghi "nên xem lại".
- Tấm chữ mới: chữ trắng lớn trên ảnh thật hợp ý, một câu đọc liền; không có ảnh hợp thì nền giấy, bôi vàng. Đoạn sắp trống
  cũng được một tấm.
- Dải chữ người khác chèn ở mép hình thì cắt đi, ở giữa thì lấy cảnh khác.
- Cuối nhật ký có số token và số tiền theo từng model.

## Bản 19

Đã làm:

- Video sự kiện: luôn tìm cả YouTube, tìm riêng video đăng trong tháng, Gemini chia bản tin quay đúng việc với video bình
  luận. Bản tin xem trước và lấy hình ở đâu cũng được; bình luận chỉ lấy đúng chỗ họ nói cùng ý. Mỗi video nhiều nhất 4 lần.
- Trang báo (`drawn.rs`, `press::pieces`, `gemini::quoted`): tìm bài, Gemini chọn một câu có nguyên văn trong bài, trình
  duyệt có sẵn trên máy (Edge) chụp trang, bôi vàng, lại gần. App tự so câu với bài; không khớp từng chữ thì bỏ.
- Tấm chữ, con số, mốc thời gian vẽ ngay trên máy, không cần AI vẽ. Số nào không có trong lời đọc thì bỏ tấm đó. Chữ to,
  mỗi màn một ý, đủ thời gian đọc; không kịp đọc thì bớt chữ. Không quá hai cảnh vẽ liền nhau.
- Câu có số liệu, tin chính: báo và tấm chữ trước. Câu sự kiện: video, rồi báo, rồi ảnh, rồi tấm chữ.
- Khâu soát hỏi thêm: chữ đọc được trong hình, có đồ họa không, có nhảy cảnh không. Model lớn chỉ dùng cho cảnh sự kiện.
- Cảnh cắt không tải tiếng; nhật ký ghi số đoạn khi cắt hỏng; bấm xếp lần nữa không nhân đôi track.
- Thêm RSS của Dân trí, Báo Chính phủ, Thế giới và Việt Nam, Quân đội nhân dân, VOV, VTV, VnEconomy.

Chưa làm: kho hình dùng chung cho các đoạn cùng chuyện; bản đồ 2D (phải có mẫu đủ Hoàng Sa, Trường Sa, người dùng duyệt).

## Còn phải làm

- Ô "AI dự phòng" nhận mọi AI theo chuẩn OpenAI, chỉ dùng khi Gemini bận hay hết lượt.
- Để dành cho bản 19 (đổi lớn, chờ số đo của bản 18): chọn cảnh YouTube trên bản 360p, chốt rồi mới tải 1080p một lần,
  gom theo video; chia cả video thành từng cú máy và lập mục lục; dò vùng chữ ngay trên máy; so hình trùng bằng AI trên máy.
- Lời đọc nói số khác số trên báo thì báo cho người dùng: chưa làm, mới chỉ bỏ qua bài đó.
- Chấm tay một bài thật làm bộ chuẩn, để mỗi lần sửa đo lại được.
- Thử 5 kịch bản khác lĩnh vực.
- Lỗi `unknown timestamp`.
- Ảnh Pixabay chỉ rộng 1280, hơi mờ ở 1080p.
- DeepSeek: chỉ tính làm nguồn nhìn hình trả phí dự phòng, chưa làm. Brave, Serper: chưa làm vì phí.

## Đã chốt cho bản 28

- So thử model: lấy danh sách model từ shop, người dùng **tích chọn** con nào thì chỉ so con đó (có Sonnet, Grok, GPT, Gemini…), khỏi gõ tay. Hiện số token
  ước tính, đã nhân hệ số nếu biết, trước khi chạy.
- Model của Trung Quốc (GLM, Kimi, Hunyuan, Qwen, DeepSeek…): người dùng không tin tưởng. Không tích sẵn, không tự chọn, không tự đổi sang. Chỉ dùng khi chính
  người dùng tích hoặc ghi tên.
- Bản 27 còn đo sẵn GLM, Kimi, hy4 và ưu tiên con rẻ nên có thể tự điền chúng vào ô: phải bỏ.
- Người dùng nói thêm: cứ cho model Trung Quốc vào danh sách, nhưng **chia mục rõ**: Gemini, GPT, Claude, Grok, rồi mới tới nhóm khác. Vẫn không tích sẵn,
  không tự chọn.
- Model và hệ số của shop đổi liên tục (bảng tin của shop: có model hệ số từ 0,45 xuống 0,3 rồi 0,19; có model bị gỡ, thay bằng tên mới). Vì vậy:
  - Tên model: đọc từ `GET {địa chỉ shop}/models` bằng khóa, mỗi ngày nhiều nhất một lần và khi bấm làm mới; giữ bản đọc được gần nhất.
  - Hệ số: không có trong câu trả lời đó thì đọc phần công khai trên trang shop nếu được; không đọc được thì ghi "chưa rõ", không đoán.
  - Model đang dùng biến mất: chuyển sang con đã đạt trong lần so gần nhất, báo cho người dùng một dòng.
  - Có model mới cùng nhóm: chỉ báo và gợi ý so thử. Không tự tốn token để so, không tự đổi sang con chưa đo.
  - Gợi ý: chỉ xét con đã đạt đề, rồi xếp theo giá thật một lần so (token × hệ số) và số giây.
- Hướng đề xuất sau khi nghĩ lại (người dùng muốn app tự động và gợi ý), thay cho ý "không tự tốn token để so" ở trên:
  - Tự thi: model mới thuộc bốn nhóm Gemini, GPT, Claude, Grok thì app tự cho làm đề, trong **mức trần token mỗi tuần** do người dùng đặt; đặt 0 là tắt.
    Hệ số cao hơn mức đang dùng nhiều hoặc chưa rõ thì chỉ báo, không tự thi.
  - Đề phải nhiều và khó hơn 14 câu, đổi câu mỗi lần: hiện con nào cũng có thể đạt gần hết, không phân được hơn kém.
  - Thử việc: con đạt đề chấm song song khoảng 10 cảnh của bài thật tiếp theo, chưa quyết định gì; khác ý con cũ thì ghi lại.
  - Gợi ý khi: đúng không kém con cũ, và rẻ hay nhanh hơn từ 30 %; hoặc đúng hơn hẳn mà không đắt hơn. Người dùng bấm "Dùng" mới đổi.
  - Tự đổi không hỏi chỉ khi con đang dùng bị gỡ, hết hỗ trợ hay lỗi liên tục: sang con đã đạt đề. Con mới lỗi, chậm trong bài đầu thì tự quay về con cũ.
  - Chỉ đổi giữa hai bài, trừ khi con đang dùng hỏng.
- **Chốt lại sau góp ý của người dùng (thay các ý trên chỗ nào khác nhau):**
  - Bỏ "thử việc" chấm song song. Con đạt đề thì gợi ý; bấm "Dùng thử" cho một bài. Lỗi, chậm liên tục thì tự về con cũ; chọn cảnh kém thì có nút về con cũ.
  - Danh sách và hệ số: trang chủ shop nhúng sẵn JSON công khai (id, multiplier, modalities, mediaKind, isNew, uptime, quality). Đọc phần đó, không cào giao
    diện. Shop không phải One-API/New-API: /api/pricing, /api/status đều 404. Đối chiếu với /models bằng khóa. Không đọc được hệ số thì chỉ báo, không thi.
  - Tự thi: bốn nhóm, xem được ảnh, hệ số không quá mức trần (đề xuất ×2) và tổng token đã nhân hệ số không quá trần tuần. Không lọc theo chữ flash, mini:
    gpt-6-luna, sonnet, grok không có chữ đó.
  - Lọc rác: theo mediaKind trước, theo tên sau (tts, audio, image, embedding, transcribe, uncensored, abliterated). Bản gắn ngày, preview, exp: bỏ khi đã có bản
    chính; chưa có bản chính thì chỉ báo.
  - Đề ba tầng, 25–30 câu có đáp án cứng: chọn đúng số thứ tự, bẫy, không cảnh nào hợp, trùng lặp, từ khóa đúng luật của app (tiếng Anh, 1–3 từ). Chữ bọc
    ngoài JSON mà vẫn đọc được thì không loại. Lỗi mạng của shop thì hỏi lại một lần rồi mới tính. 5 câu khó hỏi hai lần. Không ép temperature = 0, có model không
    nhận. Tốc độ lấy trung bình và câu chậm nhất; ít câu quá thì P95 không có nghĩa.
  - Con đang dùng cũng làm cùng đề để so; chênh trong 1 câu coi là ngang.
  - Ảnh trong đề chỉ lấy ảnh dùng tự do: kho mã công khai, không đưa hình cắt từ video người khác vào.
- Đã làm ở bản 28, xem mục Bản 28.
