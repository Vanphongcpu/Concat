# Lỗi đã gặp ở Kho cảnh, đừng lặp lại

**Đọc tệp này trước khi sửa phần tìm cảnh theo kịch bản.** Mỗi lần gặp lỗi mới: ghi thêm
một mục (thấy gì, vì sao, đã sửa thế nào, lần sau tránh gì). Tiến độ từng bản ở
[TIEN-DO.md](TIEN-DO.md).

Kho này công khai: không ghi khóa, tên máy, đường dẫn máy hay nội dung riêng của ai vào đây.

## Soát trước mỗi lần dựng

Áp dụng cho **mọi lần dựng**, kể cả bản thử dựng từ nhánh. Chưa đủ các ô này thì chưa dựng và chưa đẩy lên `main`.
Soát xong thì ghi một đoạn "Bản N (ngày/tháng/năm): ..." ngay dưới đây: đạt gì, chưa thử gì. Thiếu đoạn này GitHub không cho ra file cài (`scripts/ci/soat_so.py`).

Bản 44 (02/01/2027): kiểm tra mã đạt hết trên GitHub (phần lõi và phần app). Bài thử thường với mã cuối đạt 224 mục, hỏng đúng một mục tải TinyASR vì máy dựng cắt mạng; chạy riêng có mạng thì TinyASR đạt cả hai kiểu.
Bài dài đạt hết: 62/62 đoạn có cảnh, 35 phút, 48 nền chữ mượn từ cảnh của bài đều rõ, không nền mờ hay trống (tấm chữ 42,5 % vì kho giả ít hình). Đã mở ảnh tấm chữ ra xem: nhận ra được hình, đọc được chữ.
Nền tấm con số bị khâu vẽ làm nhòe được thấy nhờ mở ảnh ra xem, không phải nhờ bài thử. Dựng app chồng lên ba lượt thử thì hết bộ nhớ: chờ thử xong mới dựng.
Dựng và cài trên máy Windows của GitHub: bài thử đạt hết. Bài dài có tích, chạy riêng bằng dịch vụ giả: 40/40 đoạn có cảnh, 16 nền chữ đều rõ, video thay tấm chữ ở 3 trong 10 chỗ.
**Chưa thử**: AI và YouTube thật. Nền chữ là hình của đoạn khác nên có thể không khớp câu đang đọc.

Bản 43 (02/01/2027): nấc 1, chỉ lập bảng, không đổi cách chọn hình. Kiểm tra mã đạt hết (424 phần lõi, 369 phần app).
Bài thử bấm nút thật (`thu_app.py --needs`) đạt hết: bảng đủ mọi câu, câu có con số mà AI xếp tự do thì máy đổi lại, từ khóa của bảng tách sẵn không lẫn vào, không tìm và không cắt gì, bảng tự mở trong trình duyệt.
Mục mới này cũng nằm cuối bài thử trên Windows. Thử cài trên Windows (lượt dựng 43): đạt hết 239 mục, chạy trọn cả các bài thử cũ. Bản 42 đã đo: 53 %.
**Chưa thử**: AI thật, nên chưa biết bảng xếp loại đúng bao nhiêu câu.

Bản 42 (01/01/2027): kiểm tra mã đạt hết (417 phần lõi, 369 phần app, cả trên GitHub). Bài thử thường chạy trọn với mã cuối: chỉ hỏng mục TinyASR (bản gỡ lỗi quá chậm cho hạn 300 giây, như bản 39 đến 41, chờ Windows xác nhận).
Bài thử soi được: phút đầu của mọi bài không có ảnh, không có tấm chữ, không đoạn nào trống; kênh yêu thích đi trước, nhật ký có bảng kênh; chữ khoét ảnh không vẽ nữa dù AI xin; Claude giả soát bài và lấy lại cảnh cũ.
Bài dài với shop im 6 lần, rớt dây và YouTube chặn đạt hết: 62/62 đoạn có cảnh, 32 phút (41 % tấm chữ vì kho giả ít hình). Bài thử bắt được hai lỗi của chính bản này, đã sửa, ghi ở mục "Bản 42" dưới.
Bản này có ba thay đổi về chọn cảnh cùng lúc, người dùng biết và đồng ý; đã tách commit A1, A2. Bản 41 đã đo: 57 %.
Thử cài trên Windows (lượt dựng 42): đạt hết 232 mục, TinyASR đạt cả hai kiểu.
**Chưa thử**: AI và YouTube thật, nên chưa biết phút đầu có đủ video không và điểm có lên không; nút "Xóa hết" chưa được bấm trong app, mới có bài kiểm tra mã; rất nhiều kênh yêu thích với YouTube thật; cảnh mất đầu của đoạn 14 chưa xem lại được nên chưa chắc nguyên nhân.

Bản 41 (01/01/2027): kiểm tra mã đạt hết (411 phần lõi, phần app đạt trên GitHub). Bài thử có lần giả rớt mạng 35 giây: app chờ, có mạng thì tự làm tiếp, không mất cảnh nào; nhật ký và báo cáo có giờ hoàn thành.
Lượt đầu hỏng 4 mục: TinyASR (bản gỡ lỗi quá chậm, như bản 39 và 40, chờ Windows xác nhận), còn 3 mục do bài thử (một mục dò sai chữ trong nhật ký, hai mục bấm trượt vì dòng giờ hoàn thành đẩy nút xuống). Sửa bài thử rồi, phần soát bài chạy lại đạt hết.
Luật chọn cảnh không đổi so với bản 40. Dòng nào chèn thêm trên trang Theo kịch bản thì phải dời tọa độ nút trong bài thử.
Bài dài đạt hết, 62/62 đoạn có cảnh. Thử cài trên Windows (lượt dựng 41): đạt hết 201 mục, gồm rớt mạng giả và TinyASR cả hai kiểu.
**Chưa thử**: rớt mạng thật trên Windows, mất mạng lâu nhiều giờ, AI và YouTube thật.

Bản 40 (31/12/2026): kiểm tra mã đạt hết (408 phần lõi, 356 phần app). Bài thử thường đạt 176 mục: cách bản 31 làm mặc định, cách chia theo chuyện khi tích, chữ động, dừng rồi làm tiếp, Claude giả soát bài.
Hỏng 2 mục: TinyASR (bản gỡ lỗi quá chậm cho hạn 300 giây, như bản 39, chờ Windows xác nhận) và "đã duyệt lại cả bài" (bài thử còn đòi vòng duyệt mà bản 31 không có; đã sửa bài thử, giờ chỉ đòi ở cách chia theo chuyện).
Bài dài với shop im, rớt dây và YouTube chặn đạt hết: 62/62 đoạn có cảnh, 21 phút (40 % tấm chữ vì kho giả ít hình). Bản 39 đã đo: 32 %, kém mốc; đã bàn và người dùng chọn quay về cách bản 31.
Thử cài trên Windows (lượt dựng 40): đạt hết 197 mục, TinyASR đạt cả hai kiểu, nút "Lấy lại cảnh cũ" đã bấm được trên Windows.
**Chưa thử**: AI và YouTube thật, nên chưa biết đã về lại quanh 60 % chưa; Claude thật.

Bản 39 (31/12/2026): kiểm tra mã đạt hết (403 phần lõi, 356 phần app). Bài thử thường đạt 176 mục, có cả chia bài cách mới, cách cũ, dừng rồi làm tiếp và Claude giả soát bài;
hỏng 1 mục nghe TinyASR vì bản gỡ lỗi quá chậm cho hạn 300 giây, chờ bài thử trên Windows xác nhận. Bài dài với shop im, rớt dây và YouTube chặn đạt hết ở cả hai cách:
cách mới 40/40 đoạn có cảnh, 18,7 phút; cách cũ 62/62 đoạn, 28,4 phút. Bài thử thường chạy trước khi sửa lỗi trả dấu trang báo; bài thử trên Windows chạy lại nó với đúng mã.
Thử cài trên Windows (lượt dựng 39): 193 mục đạt, TinyASR đạt cả hai kiểu; hỏng 1 mục "Lấy lại cảnh cũ" vì bài thử bấm trượt nút, chưa phải lỗi app. Nút đó đạt trên Linux, **chưa được thử bấm trên Windows**; bài thử đã sửa, lượt dựng sau sẽ thử.
Người dùng đã đồng ý không đo bản 37 mà gộp vào bản này. **Chưa thử**: AI thật với hai câu hỏi chia khối, YouTube thật, Claude thật, giọng đọc thật trên bài dài.

Bản 37 (31/12/2026): soát bù. Lượt dựng 37 cài và chạy thử trên Windows đạt hết; bước đăng Releases bị GitHub trả 403, chưa rõ vì sao. Không đo bài thật: gộp vào bản 39.

Bản 35 (30/12/2026): kiểm tra mã 386 + 84 + 344 + 119 (nghe giọng) đạt; bài thử thường đạt hết (85 mục, có nghe TinyASR trong thư mục có dấu, cả khi giả làm máy không có AVX-512);
bài 80 đoạn với shop im, rớt dây và YouTube chặn đạt hết, 80/80 đoạn có cảnh, 28,4 phút (76 % tấm chữ vì kho giả ít hình). 13 bài kiểm của các phần bản 34 đã bỏ thì bỏ hoặc thay theo.
Chưa đẩy lên `main`. **Chưa thử**: AI và YouTube thật; hoàn tác, dừng giữa chừng, tắt mở lại và sửa tay trong lúc cảnh đang tự xếp; bản TinyASR mới tải từ kho thật (mới thử với kho giả).

Bản 33 (30/12/2026): đủ các ô. Kiểm tra mã 341 + 84 + 378 đạt; bài thử thường đạt hết (77 mục); bài 80 đoạn với shop im, rớt dây và YouTube chặn đạt hết, 80/80 đoạn có cảnh, 29,2 phút
(ra 69 % tấm chữ vì kho giả ít hình; tỷ lệ thật phải đo trên bài thật). Sau đó thêm một dòng chữ báo app đang chờ duyệt cả bài, chạy lại kiểm tra mã và bài thử thường.
Bản thử sớm 32 đã đạt bài cài và chạy thử trên Windows. Chưa thử: AI thật và YouTube thật với cách chọn mới, năm chủ đề khác nhau, token tốn thêm vì model việc khó.

Bản 31 (30/12/2026): đủ các ô. Kiểm tra mã 333 + 84 + 372 đạt; bài thử thường đạt hết; bài 80 đoạn với shop im 8 lần, rớt dây ở câu lập kế hoạch và YouTube chặn đạt hết,
80/80 đoạn có cảnh, 29,1 phút (lần đầu quá 30 phút, tìm ra lỗi đếm giờ nghỉ của model, xem bên dưới). Bài 80 đoạn ra 81 % tấm chữ: kho giả chỉ có chừng 10 hình khác nhau, mỗi hình
hiện nhiều nhất 3 lần; tỷ lệ thật phải đo trên bài thật. Chưa thử: AI thật với đề 37 câu, khóa chính hãng OpenAI và Claude.

Bản 30 (29/12/2026): đủ các ô. Kiểm tra mã 326 + 84 + 366 đạt; bài thử thường đạt hết; bài 80 đoạn với shop im 8 lần, rớt dây ở câu lập kế hoạch và YouTube chặn đạt hết,
80/80 đoạn có cảnh, 27,7 phút (trần của bài này nới từ 25 lên 30 phút vì riêng phần giả treo đã khoảng 12 phút). Khóa chính hãng OpenAI, Claude chưa thử với khóa thật.

Bản 29 (29/12/2026): đủ các ô. Kiểm tra mã 319 + 84 + 358 đạt; bài thử thường đạt hết; bài 80 đoạn với shop im 5 lần và YouTube chặn đạt hết, 80/80 đoạn có cảnh.

Bản 28 (29/12/2026): đủ các ô. Kiểm tra mã 313 + 84 + 354 đạt; bài thử thường đạt hết; bài 80 đoạn với shop im 7 lần và YouTube chặn đạt hết.

- [ ] Đã đọc lại tệp này; phần vừa sửa không đụng lại lỗi cũ nào.
- [ ] Mỗi lỗi người dùng báo từ bản trước đã có một mục ở đây: thấy gì, vì sao, cách làm đúng. Lỗi chưa sửa được thì ghi rõ là chưa sửa.
- [ ] Mỗi lỗi đã sửa có một bài kiểm tra tự động, hoặc ghi rõ vì sao không có.
- [ ] Sửa về model: đã thử lúc model chậm nhiều câu liền, bị shop từ chối, và mọi model cùng nghỉ. Bài không được dừng khi còn model gọi được.
- [ ] Câu hỏi gửi AI không bắt viết quá dài; đã thử với bài trên 30 đoạn.
- [ ] App không tự dùng model ngoài những model đã nói rõ trong phần cài đặt.
- [ ] Chạy trọn bài thử với đúng mã sắp dựng, đạt hết.
- [ ] Bản này chỉ có một thay đổi chính về cách chọn hình; đã ghi trước mong con số nào tốt lên.
- [ ] Bản trước đã đo trên bài thật, hoặc ghi rõ "Không đo: lý do". Kém mốc bản 28 (61 % đoạn dùng được ngay) thì đã bàn với người dùng việc quay lại.
- [ ] `CAN-LAM.md`: việc đã làm được đánh dấu `[x]` kèm số bản, việc vừa bàn mà chưa làm đã có dòng, không việc nào mất.
- [ ] TIEN-DO.md có dòng cho bản mới và kết quả đo thật của bản trước.

## Dừng giữa chừng rồi làm tiếp (sửa ở bản 37)

| Thấy gì | Vì sao | Cách làm đúng |
|---|---|---|
| Mở lại app thì nghe giọng và lập kế hoạch lại từ đầu | Giờ giọng đọc và kế hoạch chỉ nằm trong bộ nhớ | Lưu vào `footage/script.json` sau mỗi chặng (`Begun`, `Whole`, `voice`); `a_passage_goes_on_from_where_it_was_left` |
| Cảnh có thể bị xếp đôi, cảnh sửa tay có thể bị thay sau khi mở lại | Không lưu cảnh nào trên dòng thời gian là của đoạn nào | Lưu mã cảnh kèm dấu lúc xếp, lệch dấu là của người dùng; `what_was_laid_is_known_again_and_what_the_user_changed_is_theirs`; cả app: `thu_app.py --go-on` |
| Tắt ngang app thì cảnh vừa xếp có thể mất | Tự lưu đợi 1,5 giây yên, mà cảnh xếp liên tục | Lưu ngay sau mỗi cảnh xếp xuống |
| 13 chữ động được lập kế hoạch, không cái nào hiện | Đoạn không có tấm chữ thường thì bị bỏ trước khi xét chữ động | Lấy chữ của chính câu làm dự phòng; không vẽ được thì ghi lý do ("its words stand still") |

## Chọn sai hình

| Thấy gì | Vì sao | Cách làm đúng |
|---|---|---|
| Tấm chữ toàn nền xanh tối, không ảnh, nhiều đoạn liền (bản 32) | Đoạn trên 7 giây chia nhiều tấm thì tấm chữ cố ý không gắn ảnh; đoạn không tìm ra ảnh riêng cũng để trống nền | Bản 34: chữ nào cũng đứng trên ảnh, `no_words_are_up_for_longer_than_seven_seconds` kiểm cả hai. Kiểu dự phòng cũng phải xem tận mắt |
| Câu nghi ngờ, bình luận bị đổi sang phong cảnh (bản 32) | Đạo diễn ghi đè người và hình của câu, rồi hình ghi đè lại thành điều bắt buộc | Bản 34: giữ `own` trước khi đổi; `what_a_passage_says_itself_is_not_steered_away` |
| Đạo diễn sửa đúng tên mà app không đổi | Mục không kèm ý hình bị bỏ qua lúc đọc | Bản 34: chỉ sửa tên cũng nhận; `who_directs_says_what_it_is_of_and_changes_a_few` |
| 35 đoạn mà chỉ 5 cặp câu tìm, video ra giống nhau | Câu tìm theo chủ đề, không theo cảnh | Bản 34: câu tìm riêng; `a_scene_is_looked_for_by_its_own_words_where_it_has_them` |
| Hình đúng một nửa cũng bị loại | Người nói và nơi được nhắc gộp chung một đoạn, đòi có cả hai | Bản 34: `who_speaks_and_the_place_spoken_of_are_two_pictures`; nhiều tên thì đúng một là đủ |
| Cảnh 95 điểm bị loại vì khúc cuối đen | Chỉ dò cảnh khác trong 0,8 giây ở mép; đen dài hơn thì cả ba khung đều đen nên không thấy | Bản 34: đo khúc đen tới khi hết rồi dời đúng chừng đó, một lần; `a_black_end_is_moved_out_of_once` |
| Soi lại 10 cảnh đã cắt sẵn mà mất 2,5 phút | Hình đã có vẫn xếp hàng sau các tấm chữ đang vẽ; tấm chữ có ảnh thì hòa màu lại từng khung | Bản 34: hình có sẵn lấy ngay (`cut_here`), hòa màu một lần trước khi phóng (`written`); đo bằng bài 80 đoạn |
| Một câu nói hai thứ của cùng một nước chỉ ra một hình | Chỉ tách khi khác người hay khác nước; câu ngắn thì bị gộp | Bản 34: `a_scene_of_two_things_comes_back_as_two`, `a_sentence_of_two_things_is_parted_where_it_turns` |
| Một chỗ của video bị cắt lại tới 23 lần cho một đoạn | Bị trùng thì chỉ nhớ để trừ điểm | Bản 34: `was_double` bỏ hẳn chỗ đó cho tới khi mở lại (chưa có bài kiểm tự động riêng) |
| Mở bài kể chuyến thăm mà ra cảnh bàn phím, điện thoại | Lời chào, câu bình luận bị coi là "vật", lấy phim kho | Câu nằm trong chuyện nào thì là SỰ KIỆN của chuyện đó. SỰ KIỆN không bao giờ lấy phim Pixabay |
| Quá nhiều Pixabay (43/57 cảnh ở bản 17) | Pixabay chạy đầu tiên, được tới 70% bài | Tìm video đúng sự kiện trước; phim kho nhiều nhất khoảng 34% (`SIGNS`) |
| Ảnh gần như không dùng, báo không ra tấm nào | Chỉ tìm ảnh khi đã thiếu; GDELT bận một lần là tắt báo cả lượt | NƠI tìm ảnh ngay từ đầu; hỏi báo Việt Nam trước; nguồn bận chỉ nghỉ vài phút, không kéo nguồn khác tắt theo |
| Hình hoạt hình, tôn giáo cho "nồi cơm bà con" | Phim Pixabay không hề được nhìn lại trước khi đặt | Mọi cảnh đều qua `judged`, kể cả `Shot::Film`; Pixabay chỉ hỏi loại quay thật |
| 11/14 cảnh YouTube, ảnh được đặt mà chưa ai soi | Gemini bận thì mã coi như đạt | Hỏi lại, rồi AI trên máy; không ai soi được thì **không đặt** |
| Cảnh trái ý ở các câu cuối | Bước vớt ép `right: fit.right \|\| last` | Không bao giờ sửa lời Gemini "không đúng" thành đúng, kể cả ở bước cuối |
| Bàn cờ ra quân cờ, Biển Đông dậy sóng ra sóng biển | Lấy nghĩa đen | Lời nhờ chia câu phải nói rõ: nói bóng gió thì lấy nghĩa thật |
| Siêu thị, đường phố của nước khác | Từ khóa tiếng Anh không có tên nước | Từ khóa phải kèm tên nước khi hình phải là của nước đó |
| Câu nói về tờ tiền mà ra cảnh họp | Dò video sự kiện chạy trước cả câu VẬT | Thứ tự: VẬT ra Pixabay, NƠI ra ảnh, rồi mới gom video sự kiện |
| Đúng người nhưng gặp nước khác (báo) | Tìm theo tên một người thì ra mọi cuộc gặp của họ | Tìm kèm tên nước; bỏ bài có tít nói nước khác |
| Tờ đô la cho câu nói tiền yên, dân văn phòng cho cuộc họp cấp bộ trưởng | Khâu soát chỉ cho một điểm chung | Có ba cửa, sai một là loại: đúng nước (`place`), đúng tầm (`level`), đúng ý chính (`sense`) |
| Cảnh gõ bàn phím lặp lại ba lần | Chỉ nhớ mã phim, không nhớ phim quay gì | Phim kho trùng quá nửa nhãn với phim đã đặt thì bị trừ điểm (`alike`) |
| Không biết vì sao chọn hay bỏ một cảnh | Nhật ký không ghi | Nhật ký ghi từng đoạn: loại câu, từ khóa, thấy gì, đạt hay bị loại vì đâu |
| Mở đầu ra tàu chiến, phòng sạch, bản đồ thay cho cuộc gặp (bản 18) | `telling` thấy kênh ưa thích có đủ 12 video là thôi, không tìm cả YouTube; chọn chỉ theo tên, không biết ngày | Luôn tìm cả YouTube; đưa ngày đăng, tên kênh cho Gemini; tin tức của đúng ngày xếp trước video bình luận. Bản 19 |
| Đúng hai nước nhưng của dịp khác (bản 18) | Không so ngày của sự kiện với ngày của video | Bản 19 tìm riêng video trong tháng và hỏi có đúng lần đó không; chưa so ngày bằng mã |
| Cảnh lệch vẫn 70–90 điểm (bản 18) | Model lớn hết lượt từ đầu, model nhỏ chấm dễ dãi | Đừng tin riêng điểm số; để dành lượt model lớn cho khâu soát. Bản 19 |
| Cảnh công nhân cho câu nói về cuộc họp | Lấy cảnh đoạn bên cạnh rồi đổi luôn hình cần thấy | Giữ nguyên hình cần thấy của đoạn, so lại theo ý |
| Cảnh sai vẫn 90 điểm | Câu duyệt "tạm hợp cũng được" | Bắt tả cái nhìn thấy trước, chấm điểm sau |
- Câu "cộng đồng mạng xôn xao" ra cảnh người lướt điện thoại: từ điển có sẵn mục "mạng xã hội". Câu không có hình riêng thì quay về
  nhân vật chính của bài.
- Một điểm chung cho cả cảnh che mất chỗ sai: hỏi riêng từng mục, và so tên bằng mã chứ không nhờ model tự chấm.

### Thấy khi xem 41 cảnh của bản 28 (đã sửa ở bản 29, chưa đo lại trên bài thật)

Cách sửa ở bản 29, theo thứ tự bên dưới: tên video chỉ là một nghi vấn để model mạnh quyết, cảnh chỉ dựa vào tên thì mỗi video một lần (`belied`, `alone`);
nước của vũ khí, quân phục hỏi riêng; cảnh đã loại không quay lại đoạn đó từ đồ dư; cắt mất đầu thì trả lại khung cũ (`headless`); trang báo phóng tới trọn cột
(`column`); 20 giây đầu ưu tiên hình động (`OPENS`); tệp nguồn ghi lần lượt. Phần do model chấm (`belied`, `headless`) chỉ có bài thử cho cách app xử lý câu
trả lời; model có nhận ra hay không thì phải đo trên bài thật.


- **Tin tên video hơn tin hình.** Video tên là tàu chở gạo Việt Nam cập cảng Havana, trong hình lại là tàu container cỡ lớn của COSCO đi
  sát một con đường có người đạp xe, nhiều khả năng không phải Havana. Khâu soát đọc được chữ COSCO mà vẫn cho qua, rồi dùng ba lần: cho
  xưởng đóng tàu bị phá, cho giờ cuối trước tiếng nổ, cho cuộc tập kích. Cách đúng: hình trái với tên video, hay không có gì chứng tỏ nơi
  chốn, thì không được tính là đúng nơi; một video nghi ngờ không được dùng cho nhiều đoạn.
- Lính và UAV trong video triển lãm Nga ở Việt Nam đứng cho UAV của Cuba: sai nước.
- Sân gôn ở Varadero đứng cho "trật tự an ninh quốc tế". Bị loại ba lần rồi được lấy lại từ đồ còn dư với điểm 75.
- Cắt khung mất nửa đầu ông Rubio, ông Trump đứng cạnh mất mặt. Khâu soát nhìn thấy mà không coi là lỗi.
- Phóng to trang báo làm cụt chữ ở mép trái hoặc mép phải.
- Mở đầu là ảnh vệ tinh nhạt, đứng yên, rồi tới thẻ chữ nền trắng gần như trống ở nửa đầu: không cuốn.
- `Nguon tu lieu.txt` có hai chỗ trộn dòng vì hai cảnh ghi cùng lúc.
- Trang báo rồi thẻ chữ nối nhau 22,4 giây (đoạn 8, 9); thẻ đứng yên gần 11 giây.
- Cảnh cảng ban đêm lẫn mặt phóng viên cho câu nói về kho vũ khí bị phá.

- **Cảnh đạt rồi vẫn bị chấm lại.** Đoạn 9 có một cảnh 90 điểm; lượt sau cắt thêm cảnh khác thì app chấm lại cả cảnh ấy, AI nói khác đi, đoạn mất cảnh
  và thành thẻ chữ. Từ bản 29: cảnh đã đạt với đúng khung giờ và khung hình đó thì giữ (`passed` trong `cut_lot`, bài thử
  `what_was_seen_and_right_is_not_seen_again`).
- Một đoạn thử ba cảnh liền của cùng một phim có chữ chìm, rồi ba cảnh nữa của phim khác cũng vậy (đoạn 21). Từ bản 29: bỏ cả video ngay lần đầu.

### Khi sửa luật chọn cảnh

- Đem luật mới soi ngược lên các cảnh bản trước đã nhận và đã loại, trong nhật ký thật: phải cứu được cảnh nào, và có gạt nhầm cảnh tốt nào không.
  Ở bản 29, ba luật nghe hợp lý đã phải sửa hoặc bỏ sau khi soi như vậy (xem "Đã xét, không làm" ở `CAN-LAM.md`).

### Thấy ở bản 30 trên bài thật (đã sửa ở bản 31, chưa đo lại)

- 9 trang báo và 5 tấm chữ chiếm 43 % bài: chỉ có một trần chung 30 % cho cả hai, lại thêm hai vòng tìm báo ở giữa bài. Nay trang báo có trần riêng đếm bằng tờ
  (`pages_for`), chỉ ở đoạn đầu; tấm chữ trần 10 %. Hai loại hình khác nhau thì đừng cho chung một trần.
- Trang báo bôi vàng mà máy quay gần như đứng yên: cột chữ rộng, hay có thứ rộng nằm trên dưới câu, thì mức lại gần tính ra 1. Nay bó cột chữ lại (`COLUMN`), thử khung hẹp
  dần quanh câu, không tới 1,4 lần thì bỏ trang (`closer`). Bước hỏi "có hiện được không" và bước vẽ dùng chung một hàm, để không hứa rồi vẽ ra khác. Đo trên 6 trang
  báo thật: khoảng 1,9 lần (bài `real_pages_are_gone_near_to`, cần mạng nên phải gọi riêng).
- Tấm chữ 13 đến 15,6 giây ở bước cuối: bước đó không chia đoạn dài. Nay mọi tấm đi qua `laid_out`, chia theo 7 giây.
- Hình không rõ nơi, thiếu thứ được nhắc mà vẫn 75 đến 85 điểm: câu soát không có mục nào hỏi "thiếu gì". Nay có `lacks`.
- Video bị loại ở 65 điểm, 23 giây sau lại nhận chỗ khác của chính nó. Nay chỗ sai kéo theo 10 giây quanh nó, hai lần sai thì bỏ cả video cho đoạn đó.
- AI trả lời "không có" vào ô hình thay thế: app coi chữ "không có" là một hình cần tìm. Ô tùy chọn nào AI điền cũng phải lọc các câu trả lời kiểu này.
- Dịch mã trong lúc bài thử trọn app đang chạy: máy cạn bộ nhớ, cửa sổ app đứng 37 giây, bài thử báo hỏng oan. Máy 16 GB thì hai việc này phải lần lượt.
- Ảnh giả trong bài thử vẽ bằng máy: AI nhìn hình có sẵn trong app thấy không giống lời thì loại, đúng việc của nó. Ảnh để thử phải là ảnh thật của thứ cần thử.
- Chữ "miễn phí" và "trả tiền" dưới khóa biến thành mã `footage.aiFree`: `scripts/locales.py` xóa chữ nào không viết thẳng trong `t("…")`, mà chỗ này viết `t(if … )`. Mỗi chữ phải
  có `t("…")` riêng. Bài kiểm tra `whatever_the_page_says_is_in_the_languages` giữ việc này. Sau mỗi lần sửa chữ phải soi ảnh chụp app.
- Tệp môi trường đặt biến một chữ (`S`) đè lên biến của lệnh đang chạy, bài thử tìm nhầm thư mục. Đặt tên biến dài và riêng.

### Thấy ở bản 31 trên bài thật (đã sửa ở bản 32, chưa đo lại)

- Tấm chữ đen bôi vàng trên nền trắng, xấu và nhìn như chưa tìm được gì: cả 5 đoạn chữ đều không có ảnh nền nên rơi vào kiểu dự phòng, mà kiểu đó chưa ai duyệt. Đã xóa hẳn,
  **không dùng lại**. Kiểu dự phòng cũng phải đưa người dùng duyệt như kiểu chính. Bài `no_card_is_white`.
- Câu nói về ngoại trưởng thành 3 tấm chữ, dù đã tìm ra ảnh ông: ảnh bị loại vì khác dịp. Nay có bước ảnh chân dung (`portrayed`, `any_day`): không xét dịp, chỉ xét đúng người.
- Tấm chữ ngay đoạn mở đầu: câu dài hơn 12 giây không được tìm báo, và có một tờ là thôi tìm. Nay câu dài chia đôi (`paged_for`), và tìm báo lần nữa trước khi dùng chữ.
- Tấm chữ sai nghĩa ("A nổ súng vào B" thành "A và B nổ súng"): chữ rút gọn do AI viết mà không ai soát. Nay có `true_to`; AI không trả lời thì dùng nguyên văn lời đọc.
- Hình ngược ý câu, vật cùng tên khác công dụng, sai người giữ chức: câu hỏi soát chưa nói tới. Đã thêm; chỉ bài thật mới cho biết AI có theo không.
- Đầu, cuối cảnh dính logo chuyển cảnh: chỉ soi từ 4 % đến 96 % cảnh. Nay so khung đầu, khung cuối với khung kế bên (`ragged`).
- Tích một model là nhóm tự đóng: đưa vào trang một danh sách mới thì giao diện dựng lại từ đầu và quên trạng thái. Danh sách đang mở thì chỉ đổi dòng (`changed_in`).
- Nút X tắt luôn app khi đang mở dự án. Lưu hỏng thì phải còn đường thoát: vẫn hỏi "Thoát mà không lưu".
- "Thi bằng cảnh của dự án" hỏi bằng ý ban đầu chứ không phải ý đã dùng để chọn cảnh, nên loại oan. Nay lưu ý đó cùng đoạn (`AskedBy`).
- Càng tìm không ra càng cho chọn sai: vòng ba bảo AI "không cần đúng người, đúng sự kiện nữa", rồi ghi đè `who`, nên bước soát chấm theo yêu cầu đã nới. Điều bắt buộc phải lưu
  riêng và trả lại sau mỗi lần đổi từ (`Must::hold`).
- AI thường sai mà tự tin thì không ai xem lại: chỉ cảnh "còn ngờ" mới tới model việc khó. Nay cảnh có tên người, nơi đều được soát lại.
- Bài thử báo đạt khi 81 % là tấm chữ: hàm đo chỉ xem số trang báo và độ dài từng tấm. Điều không đo được phải ghi là không đo, đừng để lẫn vào chữ "đạt".
- Khóa "người bắt buộc" lúc đầu khóa cả chữ thường ("chấm dứt", "kim ngạch"). Chỉ tên riêng mới khóa (`own_name`). Bài thử giả cũng phải theo luật mới: ảnh mẫu gạch chéo là lãnh đạo
  Việt Nam nên bị app bỏ đúng luật, bài thử báo hỏng.
- Chờ duyệt cả bài rồi mới đặt làm việc vẽ dồn hết về cuối: chọn xong ở phút 17,7 mà bài 80 đoạn vẫn quá 30 phút. Nay cảnh không có hình dự phòng (không thể bị đổi) được vẽ ngay
  trong lúc chọn. Dò chuyển cảnh cũng chỉ làm với cảnh động, mỗi tệp một lần. Dời một việc sang lúc khác thì phải xem trước đó nó chạy song song với gì.
- Vẽ sẵn 59 tấm lại chặn bước duyệt cuối: một cảnh phải xếp hàng 4 phút sau những tấm chỉ để vẽ. Nay cảnh đang chờ để chọn được đi trước (`in_turn`).
- Dòng thời gian trống tới cuối bài làm người dùng tưởng app quên xếp (bản 32): cảnh chờ duyệt cả bài mà không nói. Nay có dòng báo (`footage.autoWaits`). Đổi thứ tự làm việc thì phải nói trên màn hình.
- Dán danh sách kênh cần tránh, mỗi dòng một kênh, bị gộp thành một kênh (ô một dòng đổi xuống dòng thành dấu cách). Nay `names_in` tách theo địa chỉ.
- Khóa shop hết tiền giữa bài mà khóa miễn phí đang tắt thì bài dừng. Nay chọn "Tốt nhất" là khóa miễn phí tự đứng dự phòng (`Preferences::reserve`), không bao giờ tự bật khóa trả tiền.
- Bài thử hỏi kho ảnh thật (Wikimedia, Openverse, NASA): họ từ chối sau vài lượt, nên cùng một mã lúc đạt lúc hỏng, ba lần liền ba kiểu hỏng khác nhau. Nay mọi kho đều hỏi máy chủ giả
  (`library` trong `stock.rs`). Bài thử lúc được lúc không thì tìm chỗ nó còn ra mạng thật trước.
- Bài thử thường dài 44 giây, cả bài nằm trong 45 giây đầu cấm tấm chữ, nên lúc có tấm chữ số lúc không. Nay bài dài hơn, đoạn có con số bắt đầu sau giây 45.
- `rustfmt lib.rs` định dạng luôn mọi tệp con: xem `git status` ngay sau khi chạy, trả lại tệp không sửa.

### Thấy ở bản 34 trên bài thật (45 %, kém bản 28; đã sửa ở bản 35, chưa đo lại)

| Thấy gì | Vì sao | Cách làm đúng |
|---|---|---|
| 27 đoạn bị bỏ giữa chừng, thành chữ | Trần token đặt trong các vòng tìm: hết phần thì các vòng sau không chạy | Tiết kiệm bằng cách hỏi ít thứ thừa, không cắt vòng tìm của đoạn chưa có hình |
| 6 tấm chữ có ảnh sai | Mượn ảnh đoạn bên cạnh mà không soi lại | Ảnh nào lên hình cũng phải được soi với đúng câu đó |
| Cảnh đúng bị loại | Luật "thiếu chủ thể thì loại" áp cả khi AI chỉ không chắc | Không chắc thì hỏi model mạnh, không tự loại (`middling`) |
| 13/13 tấm chữ không có ảnh (bản 32) | Ảnh bị app thêm viền đen lúc soi rồi bị loại vì viền đen; đoạn trên 7 giây luôn vẽ chữ không ảnh | Soi ảnh đúng khổ của nó (`look::as_it_is`); chữ luôn được đưa kèm ảnh |
| Có 3 kiểu mà chỉ ra 1 (bản 32) | Tấm AI viết bị loại, lời đọc cắt vụn thay vào không có tiêu đề nên luôn rơi vào một kiểu | Hỏi lại AI kèm lý do; lời đọc cắt sẵn là cách cuối |
| Chữ động rơi về kiểu đứng yên (thấy khi vẽ thử bản 35) | 6 cảnh cắt cùng lúc, mỗi tấm mở 4 trình duyệt: tới 24 cái, máy hết bộ nhớ, quá 45 giây thì bỏ | Cả app tối đa 4 trình duyệt một lúc (`motion::Turn`); việc nặng nào cũng phải có trần chung, không chỉ trần riêng từng việc |
| Dấu ngã trên "Ẵ", dấu sắc trên "Ế" bị cắt phần trên (chữ to nhìn thấy ảnh, vẽ thử bản 35) | Khung chứa chữ thấp hơn chữ có hai tầng dấu; mẫu thử "Kinki" không có dấu nên không thấy | Mẫu thử kiểu chữ nào cũng phải có chữ hai tầng dấu: Đà Nẵng, Huế |
| Chữ đo ra quá nhỏ (lúc làm mẫu) | Đo bề rộng khi chữ đang phóng to | Tắt chuyển động rồi mới đo |

Thêm nhiều luật chặt một lúc mà không đo riêng từng luật thì không biết luật nào làm hỏng. Đổi cách chọn hình thì đo trên bài thật trước khi thêm luật tiếp.

## Chờ và chọn model

- Một câu Flash quá 80 giây là app bỏ Flash 10 phút, dồn hết việc thường sang model chậm và đắt hơn, 31 phút mới xong 22 đoạn (bản 24).
  Trang của shop báo 0 lỗi: lỗi là ở app. Một câu chậm không nói gì về câu sau: hỏi lại, rồi chỉ nghỉ ngắn. Trước khi đổ cho máy chủ,
  xem nhật ký bên kia.
- Cắt từng lô nối đuôi nhau, lô lại đầy đoạn không có gì để cắt, nên mỗi lượt chỉ được 1–4 cảnh. Lọc đoạn rỗng ra trước rồi chạy song song.
- Bài dừng hẳn, báo "Google đã bỏ các model Gemini này" dù model vẫn chạy (bản 25, máy thật): Flash quá 121 giây nên được cho nghỉ 45 giây, trong
  lúc đó không còn model nào để hỏi mà app lại ghi là model đã mất. Nay có model dự phòng (gpt-6-luna), đang nghỉ không bị coi là mất, chỉ báo mất
  khi mọi model đều bị shop từ chối.
- 13 phút liền không thêm cảnh nào (bản 25, máy thật): xem lại từng cảnh đã cắt ở mức nghĩ "medium", 3.8 Flash qua shop viết 6–15 nghìn token và mất
  53–116 giây mỗi câu. Nay các việc này nghĩ mức "low", chỉ việc lên kế hoạch cả bài mới "medium"; chờ tối đa 90 giây rồi sang model khác.
- Vì sao chạy thử không bắt được mấy lỗi model ở bản 25: shop giả chỉ chậm một câu rồi nhanh ngay, và bài thử ngắn nên câu hỏi nhỏ. Shop thật chậm
  nhiều câu liền và câu dài hơn hẳn. Sửa gì về model thì phải thử cả: chậm hai câu liền, mọi model cùng nghỉ, bài trên 30 đoạn.
- Chưa sửa, cần xem (bản 25, máy thật): vài video YouTube tải nguyên bản bị "Can't write packet with unknown timestamp"; bước xem cả video báo
  "Key" ba lần vì khóa shop không xem được cả video, cần khóa Google.
- Shop chậm cả buổi thì cứ 2 phút app lại hỏi lại model chậm và chờ thêm 90 giây. Từ bản 27: chậm liền nhiều lần thì nghỉ 2, 4, 8 rồi 15 phút;
  mọi model cùng nghỉ thì hỏi con sắp hết nghỉ trước; trả lời được một câu thì tính lại từ đầu. Con im một lần thì hỏi
  ngay con kế tiếp, kể cả con đó đang nghỉ, rồi mới quay lại (trước đó app hỏi con im hai lần liền, phí 90 giây mỗi lần).
- (Có từ bản 27, sửa ở bản 31) Giờ nghỉ 2, 4, 8, 15 phút không tăng khi mọi model cùng nghỉ: app vẫn phải hỏi con đang nghỉ, mà lần im đó lại không
  được đếm. Im 5 lần chỉ tính là 2, nên cứ 4 phút lại chờ thêm 90 giây; bài 80 đoạn quá 30 phút. Nay đếm theo lúc bắt đầu hỏi: hỏi cùng lúc thì tính một
  lần, hỏi sau đó thì tính thêm. Bài thử quá giờ thì tìm chỗ phí, đừng nới trần.
- Lời đọc bị chia lúc AI không trả lời thì đoạn nào cũng trống phần "cần thấy gì", và cứ trống mãi ở các lần bấm tiếp. Từ bản 27: bấm tiếp thì
  hỏi AI cho riêng những đoạn trống. Bảng người dùng tự dán thì không đụng vào.
- Toàn báo và chữ khi bài dừng giữa chừng: 9/39 đoạn lấy báo trước khi tìm video. Từ bản 27: trước khi tìm video chỉ lấy báo cho 1/7 số đoạn, hai đoạn
  mở đầu trước; đoạn khác chờ sau video.
- Tìm ảnh rất lâu: nguồn ảnh báo thế giới chỉ cho hỏi 5,6 giây một lần, ba nhánh cùng xếp hàng nên mỗi lần chờ 17 giây, lại hỏi trùng từ. Bài thử
  "ngày xấu" (80 đoạn) mới được 17 đoạn sau 25 phút. Từ bản 27: mỗi từ chỉ hỏi một lần trong một lượt; đã có 6 ảnh trở lên thì không xếp hàng chờ thêm.
- Cảnh cắt bị loại vẫn bị tính là đã dùng, nên video thử hỏng 3–4 lần là hết lượt dù chưa hiện cảnh nào: một lý do ít video. Từ bản 27: loại thì trả
  lại lượt (video hỏng quá 5 lần mới tính), đoạn đó không thử lại đúng chỗ ấy, đoạn khác vẫn được.
- 25 đoạn đứng chờ hơn 10 phút trong lúc 5 đoạn được chấm đi chấm lại, 9 cảnh đều bị loại (bài 39 đoạn). Từ bản 27: một lần chấm quá 45 giây thì không
  cắt lại nữa, đoạn chưa có cảnh sang bước sau.
- Cảnh đúng 90 và 85 điểm bị bỏ, chỉ vì chữ đè lên hoặc lẫn cảnh, rồi thay bằng tấm chữ. Từ bản 27: giữ lại, dùng trước tấm chữ và ghi "nên xem lại".
- Bài kiểm tra cho các lỗi trên: phần lõi và phần app có bài riêng cho giờ nghỉ của model, trả lượt video, bài báo 2 lần, giữ cảnh có chữ đè, hỏi lại đoạn
  trống. Thứ tự hỏi khi model im và mốc 45 giây chỉ có bài chạy thật `--bad-day` thử, vì phải chờ thật mới thấy.
- Một bài báo hiện 3 lần trong một video. Từ bản 27: mỗi bài báo nhiều nhất 2 lần.
- Lỗi tìm ra khi soát mã bản 27 (do người dùng gửi nhận xét), sửa ở bản 28:
  - `under` đổi tạm trần ảnh dùng chung thành vô hạn rồi trả lại; hai luồng cùng làm thì trần mất hẳn cho cả bài. Không mượn tạm biến dùng chung: truyền cờ vào hàm.
    Không có kiểm tra riêng vì là chuyện hai luồng; biến không còn bị đổi tạm ở đâu nữa.
  - Chỉ có khóa shop mà vẫn hỏi "xem cả video" bốn lần rồi mới thôi. Nay biết từ đầu (`blind`).
  - Card đồ họa từ chối một cảnh là cả phiên phải nén bằng CPU. Nay chỉ bỏ hẳn khi máy không có bộ nén đó, hoặc hỏng ba cảnh liền
    (kiểm tra `one_film_that_will_not_be_cut_does_not_cost_the_card`).
  - Model đầu không xem được ảnh thì cả khóa shop bị bỏ với câu có ảnh. Nay hỏi riêng từng model, model nào mù thì bỏ con đó.
    Hỏi không được thì nhớ luôn, không hỏi lại trước mỗi câu.
  - Số lần tìm YouTube hỏng còn dính từ bài trước sang bài sau. Nay đếm riêng từng bài.
  - Tên model làm thay nhảy qua lại vì việc khó ghi đè. Nay chỉ việc thường được ghi.
  - Soát cảnh lúc shop bận hỏi lại tới 3 vòng, vòng cuối chờ 60 giây. Nay 2 vòng.
  - Thời gian đo model tính cả lúc xếp hàng chờ 60 câu một phút, và hỏi 14 cảnh một lần trong khi làm bài thật ít hơn. Nay trừ thời gian xếp hàng, hỏi 7 cảnh một lần.
  - Model viết câu dẫn có `[1]`, rào ``` hay ghi chú ở cuối là đọc hỏng cả câu trả lời. Nay thử từng dấu ngoặc cho tới khi gặp đúng danh sách
    (kiểm tra `a_list_is_found_whatever_is_written_about_it`).
  - So thử model chỉ đếm token của lần hỏi cuối khi phải hỏi lại. Nay cộng dồn.
  - Tìm chỗ chuyển cảnh chạy ffmpeg không giới hạn giờ, bấm Dừng cũng phải chờ. Nay dừng ngay, quá 60 giây thì bỏ qua (không có kiểm tra riêng: cần file hỏng thật).
  - Đăng video quá một tiếng, xin lại phép xong vẫn tính là một lần hỏng. Nay chạy tiếp ngay; xin xong mà vẫn bị từ chối mới tính. (kiểm tra `an_hour_being_over_is_no_failure`)
  - Cảnh gần đạt bị xóa file, cuối bài lại tải và cắt lần nữa. Nay giữ file tới cuối bài, không dùng tới mới xóa.
  - Shop bị hỏi 14 tấm ảnh một lần nên hay quá giờ, mất trắng cả câu. Nay trên 8 tấm thì chia đôi hỏi cùng lúc, hỏng một nửa vẫn dùng nửa kia
    (kiểm tra `what_is_said_of_two_halves_is_one_answer`). Số tấm xem cho mỗi bài không giảm.
  - Câu đạo diễn đọc cả bài mà shop không kịp thì bài mất luôn nhân vật chính. Nay hỏng thì hỏi lại riêng 25 đoạn đầu.
  - `thu_app.py` trên Windows ghi vào đúng thư mục cài đặt của người dùng. Nay từ chối chạy nếu không phải máy của GitHub.
  - Ảnh tĩnh phóng 4 lần rồi mới cho máy quay lướt: nặng quá mức cần. Đo trên hai ảnh, 6 giây hình: 4 lần 5,9 giây máy, giật 0,11 đến 0,13;
    3 lần 3,7 giây, giật 0,08 đến 0,10; 2 lần 1,8 giây nhưng giật 0,23 đến 0,25. Lấy 3 lần, đừng hạ xuống 2.
- Báo "qua hết kiểm tra" khi mới đọc kết quả của phần app, còn phần `concat-host` đang trượt một bài (`shop.rs`, đáp án ghi sai, app đúng). Chỉ được báo sau khi
  đọc dòng `test result` của **cả ba** nhật ký `ca.log`, `t1.log`, `thu.log`.
- Shop gỡ model việc khó, app đổi đúng ô đó nhưng ghi luôn tên model mặc định vào ô việc thường đang để trống. Nay ô nào không đổi thì không đụng (`use_pair`;
  kiểm tra "model việc thường không bị tự đổi" trong `thu_app.py`).
- Gợi ý đổi model nằm trong mục gập lại nên người dùng không thấy. Nay hiện ở đầu trang API (`ShopOffer`). Thứ cần người dùng bấm thì không để trong mục gập.
- YouTube chặn 37 lần mà app cứ hỏi tiếp (bài thật bản 27). Có sẵn cách nghỉ sau 4 lần chặn, nhưng trên Windows dấu nháy trong "you’re not a bot" tới app
  thành ký tự lạ nên không bao giờ nhận ra. Nay chỉ tìm "not a bot", và bảo yt-dlp viết UTF-8 bằng `--encoding utf-8` (đã thử với yt-dlp thật: không có thì ra byte 0x92) (kiểm tra `a_complaint_is_understood` dùng đúng byte của Windows). Đừng so chữ có dấu nháy cong.
- Nhận ra bị chặn rồi thì chỗ khác lại coi là lý do dừng cả bài. Nay YouTube chặn thì làm tiếp bằng báo, ảnh, thẻ chữ, xong báo cho người dùng một câu
  (`youtube_turning_everyone_away_is_no_end`; bài "ngày xấu" cho YouTube giả chặn từ trang thứ 9).
- Làm hai lượt thì cảnh nằm hai hàng xen kẽ, vì mỗi lượt tạo một hàng mới. Bản 29: lượt sau vào hàng của lượt trước, có nút gộp cho dự án cũ
  (`a_second_go_is_laid_on_the_row_of_the_first`, `scenes_over_several_lanes_go_on_one_where_nothing_changes`).
- Bản 29 hỏi kênh ưa thích và cả YouTube cùng lúc, tính ra lúc cao nhất nhiều lệnh hơn bản 28 (khoảng 28 so với 24), dễ bị chặn. Người dùng nhắc trước khi
  phát hành. Nay cả app tối đa 12 lệnh tìm một lúc (`SEARCHES`, `no_more_searches_go_at_a_time_than_there_are_places`). Đổi việc gì sang chạy cùng lúc thì
  phải tính lại số lệnh lúc cao nhất, không chỉ tổng số lệnh.
- Bài thử "YouTube chặn" đặt mức chặn từ trang thứ 21 mà cả bài app chỉ mở 16 trang, nên không thử được gì. Nay chặn từ trang thứ 9, và bài thử tự kiểm rằng
  mình đã tới lúc bị chặn. Bài thử giả lập một lỗi thì phải kiểm trước là lỗi ấy có xảy ra.
- Video của lần khác (họp báo tháng 4) bị loại vì sai lúc, vài giây sau đoạn khác của chính nó lại được nhận. Nay một khoảnh khắc bị loại vì sai lần thì cả
  video đó không dùng cho đoạn ấy nữa (`elsewhen`).
- Báo và thẻ chữ chiếm 57 % bài thật bản 27: thẻ được vẽ trước vòng tìm hình rộng hơn, bước cuối bỏ qua mọi giới hạn, không có trần chung, cảnh chữ có sẵn không
  được tính. Nay có `words` trong `Sieve`. Thêm loại cảnh nào không phải hình động thì phải tính vào trần đó.
- Chữ chìm CriticalPast, StockSubmitter phủ hình vẫn được 75 đến 88 điểm: câu soát chỉ hỏi logo ở góc và dải chữ. Lời tả có ghi "có watermark" mà không mục nào
  bắt nó. Nay hỏi riêng `veil`, `boxed`, `old`; thứ muốn loại phải có một mục đúng/sai của nó, đừng trông vào điểm chung.
- Hình dọc nằm giữa video ngang: so rộng với cao của tệp không thấy. Nay `look::narrow` đo viền đen trên hình đã cắt.
- Nhận xét không làm theo, để khỏi sửa nhầm về sau: `Box::leak` cho tên model (mỗi tên chỉ giữ một lần, vài chục chữ); `+igndts` khi tải cảnh (bỏ mốc giải mã có thể làm
  hình sai thứ tự, chưa thử được với YouTube thật; lỗi này đang được nén lại và cứu hết);
  ép `response_format` kiểu JSON (sáu model đã đo đều trả đúng, thêm vào thì model không nhận phải hỏi hai lần); dừng ngay khi một đường báo sai khóa (có shop chỉ
  mở khóa trên một đường, hỏi thử đường khác không mất tiền); hạ `SHEETS` cho mọi khóa (ít tấm hơn là ít hình để chọn hơn).
- "So thử model" bắt phải có bài với 3 cảnh YouTube, và lấy cảnh app tự chọn làm đáp án. Từ bản 27: đề có sẵn, đáp án biết trước.
- "So thử model" ở bản 25–27 tự so một danh sách ghi cứng, người dùng không chọn được con nào và không biết trước tốn bao nhiêu; lại có thể tự điền GLM, Kimi,
  Hunyuan là những con người dùng không tin. Từ bản 28: người dùng tích, thấy số token ước tính trước khi bấm; chỉ gợi ý model của Gemini, GPT, Claude, Grok; bấm mới đổi
  (kiểm tra `what_is_as_good_for_less_is_offered_and_can_be_given_back`).
- Đề 14 câu của bản 27 quá dễ: ba model đo thật đều 14/14, và app vẫn chọn gpt-6-sol cho việc khó dù câu ngắn mất 142 giây. Từ bản 28: đề 30 câu có bẫy, chậm quá
  thì không gợi ý (kiểm tra `one_that_is_right_and_takes_minutes_is_not_offered`).
- Ghi cứng tên và giá model của shop trong mã: shop đổi hệ số, gỡ model hằng tuần là sai ngay. Đọc danh sách của shop, đừng ghi bảng giá vào mã.
- Shop không có `/api/pricing` hay `/api/status`. Hệ số nằm trong JSON ở trang chủ. Không gửi khóa tới trang đó.
- Shop mất mạng một lúc không có nghĩa là model bị gỡ: chỉ coi là gỡ khi đọc được danh sách mà không thấy tên (kiểm tra `one_that_is_gone_gives_way_to_one_that_passed`).
- Chia lời đọc 45 câu một lần hỏi: cả glm-5.3-flash lẫn 3.8 Flash đều quá 121 giây hai lần liền, app đành tự chia. Câu hỏi bắt viết nhiều thì phải
  chia nhỏ và hỏi cùng lúc; đừng tăng giờ chờ. Hai model cùng kẹt một chỗ thì xem lại câu hỏi trước khi chê model.
- glm-5.3-flash trả lời câu ngắn trong 13 giây nhưng câu chia cả bài thì hai lần 121 giây không xong; 3.8 Flash làm xong trong 36 giây, viết
  5.094 token (bản 25, máy thật). App hỏi lại chính model chậm nên mất 4 phút mỗi câu. Model người dùng chọn mà chậm thì sang ngay Flash và để
  nó nghỉ 10 phút; chỉ có một model thì không cho nghỉ. Bản 25 "So thử" chỉ đo câu ngắn; bản 26 đo cả câu dài.
- Câu đầu tiên gửi shop bị chậm thì app tưởng sai kiểu gọi và thử sang kiểu khác. Quá giờ nghĩa là có người nhận: hỏi lại đúng kiểu đó.
- "Thử khóa" từng tự lùi về Flash khi model đã điền không chạy, nên tưởng model đó dùng được. Thử model nào thì chỉ hỏi đúng model đó.

## Chia câu

- Cắt theo số chữ làm đoạn bắt đầu giữa câu. Chỉ cắt ở dấu câu.
- Mỗi câu một từ khóa riêng làm bài vỡ thành 75 đoạn (trước đó 51). Các câu cùng một sự kiện thì gộp.
- Pixabay phải hỏi theo từng câu, không theo chủ đề chung của cả bài.

## Mạng và Gemini

- Gemini chờ quá lâu mà không trả lời thì **đổi model**, không hỏi lại chính nó: mỗi lần mất tới 3 phút.
- Khóa miễn phí hết lượt thì dừng, bấm lại để chạy tiếp. Không xoay khóa miễn phí để lách hạn mức.
- Máy ngủ giữa chừng làm mất 39 phút: giữ `Awake` suốt lúc tìm cảnh.
- Video không có phụ đề vẫn là video tốt: xem hình của nó, đừng bỏ.
- Báo nào cấm máy tìm kiếm (robots.txt hoặc điều khoản) thì không dùng: Tuổi Trẻ, Thanh Niên, VietNamNet chỉ
  lấy qua RSS họ mở; Google News và Bing News không dùng.
- Ô tìm của báo trả cả bài mới không liên quan khi không có kết quả: lọc tít theo từng cặp chữ.
- Gộp hai tên người vào một lượt tìm trên báo thì trả sai: tách từng tên ra (`press::names`).
- Gemini bận ở một bước thì chỉ bỏ qua bước đó (`Sieve::passes`); bận 6 lần liền mới dừng. Bản 17 bận một lần lúc lọc
  tên video là dừng cả bài, bước lấp chỗ trống không được chạy.
- YouTube chặn máy chủ. Không tìm cách lách; phần cắt video thật phải chạy ở máy người dùng.
- Model đang nghẽn mà câu nào cũng hỏi nó trước rồi mới sang model khác: mất 16 phút một bài. Bận thì cho nghỉ, ghi nhớ
  chung cho mọi câu.
- YouTube đã đòi "not a bot" thì hỏi tiếp chỉ phí thời gian và bị chặn lâu hơn: để yên một lúc.
- Khóa mua mà vẫn chậm (bản 23): không còn bận, nhưng câu nào cũng chờ câu trước, giữa chừng mất 17 trong 30 phút để đợi. Việc
  không cần nhau thì phải chạy cùng lúc.
- Câu nào cũng kèm 5000 chữ của bài: chưa xong nửa bài 85 đoạn đã hết 1,5 triệu token của khóa trung gian. Chỉ gửi thứ câu đó cần.
- Mạng tới khóa trung gian đứt đúng một lần (bản 23, phút 73) mà cả bài dừng: 9 đoạn trống, bước lấp chỗ trống không chạy. Đứt thì
  hỏi lại, vẫn đứt thì chỉ bỏ bước đó; sáu lần liền mới dừng.
- (Bản 29, bản 30 đã sửa, có bài thử giả đúng kiểu rớt) Shop nhận câu hỏi, im 151 giây rồi rớt kết nối. App coi "mất kết nối sau hơn 45 giây" là hết cách và trả lỗi luôn, không hỏi model kia
  (`answered_by` trong `gemini.rs`). Cả 35 đoạn mất kế hoạch, bài không có trang báo nào. Bài thử cũ chỉ giả shop im hẳn và từ chối, chưa giả rớt giữa chừng.
- (Bắt được khi thử bản 30, đã sửa) Rớt dây rồi model kế tiếp cũng báo bận: câu lập kế hoạch vẫn mất cho cả một nhóm đoạn. Giờ hỏi lại thêm một lượt, chia đôi nhóm
  cho câu ngắn hơn, rồi mới dùng kế hoạch dự phòng.

## Cắt và xếp
- (Bản 28 và 29, bản 30 đã viết, chờ đo) Hình trùng: 26/41 cảnh bản 29 và 24/41 cảnh bản 28 nằm trong 7 nhóm nhìn giống nhau. App chỉ so mã video,
  nên một phòng họp báo ở 4 video vẫn lọt 7 lần. Việc này đã có trong `CAN-LAM.md` nhưng để "đo ngưỡng trước" rồi không làm. Người dùng dặn luật nào thì phải xếp làm trước.
- (Bắt được khi thử bản 30, đã sửa) Video chỉ quay một căn phòng bị cắt thử 24 lần, lần nào cũng loại vì trùng: tốn vài phút. Giờ trùng 3 lần thì thôi cắt video đó,
  ảnh thì trùng một lần là thôi.
- (Bắt được khi thử bản 30, đã sửa) Loại hình trùng gắt quá thì ngược lại thành một dãy tấm chữ: 75/80 đoạn của bài thử (YouTube bị chặn, phim giả ít kiểu). Giờ khi tấm chữ
  hết phần thời lượng thì cho hình giống quay lại, cách ít nhất 8 đoạn và tối đa 3 lần. Khi đo bài thật phải đếm cả số tấm chữ, không chỉ số hình trùng.
- (Bản 30, chưa sửa) Quá nhiều trang báo: 9 trang, có lúc 40 giây liền toàn nền trắng. Sửa "không có báo" bằng cách mở cho mọi đoạn mà không đặt trần riêng cho trang báo. Thêm nguồn hình nào cũng phải kèm trần cho nguồn đó.
- (Bản 30, chưa sửa) Trang báo bôi vàng nhưng không lại gần, chữ quá nhỏ để đọc (đoạn 5, 9).
- (Bản 29, bản 30 trả lại như cũ) Đẩy trang báo của đoạn sự kiện ra sau video: trái với luật "tin thì ưu tiên báo". Không đổi thứ tự mà người dùng đã chốt.
- (Bản 29, bản 30 đã sửa) Một đoạn trống 14,9 giây: lời đọc nhiều hơn 8 vế thì `Card::spoken` trả về rỗng, và cả 3 video tìm được bị loại vì sai thời gian, rồi không có gì thế vào.
- (Bản 29, bản 30 đã sửa) Cảnh bị cắt mất đầu được ghi là "gần đạt" dù còn sai nước, sai cờ. Vì thế video tàu chiến bị loại hai lần cho một đoạn, lần sau vẫn được nhận cho chính đoạn đó.
- (Bản 29, bản 30 đã viết, chờ đo) Ba thẻ chữ liền nhau, 20,6 giây.
- Kéo chậm dư một tẹo đẩy cảnh sau sang track khác. Tính theo độ dài đã làm tròn theo khung hình.
- Trang tìm của báo: xem `robots.txt` trước. Quân đội nhân dân, Nghệ An cấm; chỉ Dân trí cho. Báo khác thì dùng RSS.
- Chụp trang báo hai lần để dò chỗ bôi vàng: hình tải chậm làm hai ảnh khác nhau ở chỗ khác, app tưởng bôi khắp trang (VietNamNet). Bản 19 chỉ tính đúng màu vàng của app.
- Tấm chữ từng được dùng trước ảnh báo. Thứ tự phải là video, báo, ảnh báo, rồi mới tới chữ.
- Lỗi thấy khi bản 19 chạy thật, và bản 20 làm lại thế nào (chờ đo trên bài thật):
  - Không có trang báo nào: 27 đoạn, mỗi đoạn hỏi Dân trí tới 7 lượt, 3 đoạn cùng lúc; báo trả 429 rồi quá giờ 32 lần.
    Nay mọi trang báo đi qua `press::page`: mỗi báo một lượt một lúc, có quãng nghỉ, nhớ trang đã hỏi, bị từ chối thì
    chờ 20 giây hỏi lại một lần rồi mới nghỉ. **Đừng gọi thẳng `stock::get` cho trang báo**, và thử với chừng 20 lượt
    liền nhau (`the_papers_go_on_answering`), thử 3 lượt không thấy lỗi này.
  - Báo viết “ngoặc cong”, gạch dài, Gemini chép lại bằng dấu thường thì bị coi là bịa: so bằng `alike`, bôi vàng cũng vậy.
  - Đúng loại sự kiện, sai dịp: đối thoại lần một đặt vào chỗ nói lần hai, họp báo 2017 cho chuyện 2026. Nay câu hỏi nào
    chọn hình cũng có `TIME`, khâu soát có cửa `time`, và mã tự so lần thứ mấy, năm nào (`other_time`).
  - 8 cảnh lệch vẫn được 70-90 điểm vì bản Lite chấm. Nay chọn hình và soát đều hỏi model lớn trước; chỉ có Lite soát thì
    cảnh vẫn đặt nhưng mang dấu "nên xem lại". Model lớn chờ hơn một phút mà không trả lời thì nghỉ 10 phút.
  - Tấm chữ: số dài đè lên nhãn, hai tấm giống hệt nhau, chỉ có tên mục, mất chữ "gần", "trên". Nay là một câu đọc liền
    trên ảnh, `guarded` trả lại chữ "gần", "trên", `written` không cho trùng.
  - Dải chữ người khác chèn lên hình: khâu soát ghi chỗ và độ dày (`band`); ở mép thì cắt khung, ở giữa hay cắt mất mặt
    người thì lấy cảnh khác. Chữ có thật tại chỗ quay thì giữ.
- Lỗi thấy khi bản 20 chạy thật, và bản 21 làm lại thế nào (chờ đo trên bài thật):
  - Chỉ 1 trong 17 đoạn cần báo có trang báo. Ô tìm của Dân trí không hiểu câu dài: hỏi "vốn FDI Nhật Bản lũy kế Việt
    Nam" thì không ra gì, hỏi "vốn FDI Nhật Bản" thì ra. Kết quả đúng lại bị loại vì tít không đủ giống. Nay hỏi câu
    ngắn, và để Gemini đọc tít chứ không đếm chữ giống nhau.
  - Hai model lớn hết lượt sớm nên Lite soát hết: 53 trên 81 đoạn ghi "nên xem lại", tức là không báo được gì. Đừng ghi
    dấu ấy cho đoạn dễ.
  - Lite cho 90 điểm cảnh lính Việt Nam ở Quảng trường Đỏ, nhà máy phương Tây, cờ vẽ bằng máy. Hỏi "đúng không" thì nó nói
    đúng; hỏi "thấy cờ gì, ở đâu, quay hay vẽ" thì nó tả được, mã tự so.
  - Hai cảnh đúng người đúng việc bị bỏ chỉ vì có dải chữ. Bỏ hình đúng là cách cuối cùng.
  - Tấm chữ ngắt giữa từ ("cơ | chế"), ảnh nền lạc nước. Tiếng Việt viết rời từng tiếng, đếm ký tự rồi ngắt là hỏng.
  - Gemini đưa vào tên một người mà lời đọc không nhắc, app đi tìm ảnh người ấy.
- Địa chỉ máy chủ của người bán khóa: dùng đúng như họ đưa rồi nối `/chat/completions`. Bản 21 tự cắt đuôi rồi ghép `/v1`,
  địa chỉ có đường riêng là hỏng.
- Chọn nhiều tệp rồi bấm Delete chỉ xóa một cảnh trên dòng thời gian: phím Delete hỏi `media_focused` trước.
- Thêm phông thì để cuối `BASE_FONTS`: phông đầu tiên phải là Inter. Nhớ ghi vào `THIRD_PARTY_NOTICES.md`.
- `concat_text` tự xuống dòng ở mép khung, chữ canh trái chỉ có nửa khung: vẽ một dòng dài thì canh giữa trên khung rộng.
- Mỗi cảnh nằm hai lần trên hai track (bản 18): khi mọi đoạn đã xếp, `lay` xếp lại tất cả lên track mới. Bản 19: còn track cũ thì báo, không xếp nữa.
- "Nothing was written into output file" làm hỏng 4 cảnh ở bản 18, không ghi là của đoạn nào. **Chưa sửa**
- Nhiều luồng ghi cùng một tệp ảnh trên Windows thì có luồng bị từ chối.
- `Can't write packet with unknown timestamp` khi chép nguyên luồng H.264: đã thêm `-fflags +genpts`, bản 17
  **vẫn còn gặp 8 lần**; app nén lại nên cảnh vẫn ra, chỉ chậm hơn. Chưa sửa xong.
- Kéo thanh thời gian lúc đang phát: mỗi lần chuột nhích là nhảy chỗ, mẩu tiếng 10 mili giây nối gắt thành tiếng rè. Mọi
  chỗ nhảy phải qua `Deck` trong `playback.rs`.
- Tiêu đề, mô tả, ảnh bìa của phim trước dính sang phim sau: bật tự đăng là lên kênh sai tên. Đã gửi rồi thì phim khác bỏ đi.
- Xóa ở "Phương tiện" chỉ bỏ khỏi dự án, kho vẫn đầy: người dùng coi đó là lỗi.

## Khi làm việc với mã

- Không viết cứng từ khóa của một chủ đề vào mã hay câu hỏi cho Gemini: app chạy cho mọi chủ đề.
- Bài chạy thử dùng YouTube, Gemini, Pixabay và báo **giả**: đạt hết không có nghĩa là chọn hình đúng. Phải nói rõ
  phần nào chưa thử với dữ liệu thật.
- Không chạy `thu_app.py` trên máy người dùng: nó ghi đè cài đặt và khóa của họ.
- Bài thử đặt `CONCAT_PRESS_TEST_SERVER` thì mọi nguồn mới (báo, AI trên máy) phải nghe theo, không gọi ra mạng.
- Bài thử ở máy cần FFmpeg có `libopenh264` đứng đầu PATH và có `xclip`, nếu không sẽ báo hỏng nhầm.
- Bài thử đặt tên một mục theo điều chưa thật sự làm ("hết hạn mức" mà chưa bấm nút soát) thì đạt vẫn là chưa thử. Mỗi mục phải có dấu vết riêng trong nhật ký hay tệp.
- Nhật ký tách chữ trước dấu hai chấm thành một cột: dò `review: 57 %` không bao giờ thấy, phải dò `57 % right`.
- `cargo fmt` hay đụng tệp không liên quan: trả lại trước khi ghi.
- Hai lượt dựng chồng nhau thì hết bộ nhớ, lượt sau hỏng mà tệp app cũ vẫn còn: thử nhầm app cũ (gặp ở bản 43). Dựng không xong thì dừng, đừng chép app đi thử.
- Máy dựng 15 GB: dựng crate `concat` với `-j2`, một lệnh một lúc; nhiều hơn thì hết bộ nhớ và rustc bị ngắt (SIGKILL).

## Bản 42: thấy ở bài Cuba của bản 41, đã sửa, chưa đo lại

- **Tệp cảnh hỏng** (đoạn 15). Hai lệnh cắt cùng một cảnh ghi chung một tệp `.part`, đè lên nhau. Nay mỗi lệnh một tệp tạm, lệnh tới sau chờ lệnh trước rồi dùng luôn tệp đã có; tệp cũ đọc không được thì cắt lại.
  Tên tệp nay gồm cả khung cắt và chỗ làm mờ, vì hai khung khác nhau từng trùng tên. Kiểm tra: `a_cut_asked_for_twice_at_once...`, `the_same_seconds_framed_otherwise_are_another_file`.
- **Cảnh hỏi lại thì mất chỗ làm mờ** (thấy khi đọc mã): `get_scene` chỉ chép khung cắt, không chép `soft`. Không có bài kiểm tra riêng vì phải có YouTube thật mới đi qua chỗ này.
- **Chữ cụt câu** (đoạn 8, 11, 13, 23). Câu AI viết gọn bị bỏ khi dài hơn phần của nó một chút, rồi lời đọc bị chia theo số dòng; "1.000" còn bị tách ở dấu chấm. Nay câu viết gọn được thêm tối đa 2 giây, lời đọc chia theo trọn câu hay trọn vế.
  Câu AI viết mà lượt soát lời không trả lời thì vẫn bỏ, như cũ: an toàn hơn. Kiểm tra: `what_is_said_goes_on_cards_by_whole_sentences`, `a_card_written_whole_is_not_lost_for_half_a_sentence`.
- **Tấm chữ trên nền trống.** Ảnh nền bị đòi cao hơn ảnh đứng riêng 15 điểm. Nay hạ bằng mức thường, vẫn đòi đúng nước, thiếu thì lấy cảnh đã đạt trong bài làm mờ và tối. Kiểm tra: `words_always_stand_on_something_where_there_is_anything`.
- **Một ảnh đứng 13,7 giây** (đoạn 28): đoạn định dùng hai hình, một hình bị loại thì hình còn lại đứng hết. Nay quá 10 giây thì phần sau có chữ đè lên. Kiểm tra: `a_photograph_left_alone_is_not_up_for_all_of_a_long_passage`.
- **Mất đầu** (đoạn 14). Hai đường trong mã có thể gây ra: cắt góc trên để bỏ logo, và khung đã thu từ trước khi AI nhìn thấy. Không có lại tệp của bài đó nên **chưa biết chắc đường nào đã gây ra cảnh ấy**.
  Nay đoạn có tên người thì không cắt ở phía trên, chỉ làm mờ ô logo; AI báo mất đầu thì trả khung gốc rồi soát lại. Kiểm tra: `a_mark_is_cut_away_where_no_head_goes_with_it...`, `a_mark_in_a_corner_goes_out_of_focus...`.
- **Ảnh và chữ lọt vào phút đầu.** Luật cũ chỉ trừ điểm, mà có chín đường chọn hình. Nay một chốt chung `only_moving` đứng sau mọi đường: lúc chốt cảnh, lúc nhận vào kịch bản, cảnh thay khi tải hỏng, cảnh thay sau khi Claude soát.
  Thêm đường chọn hình mới thì cho đi qua chốt này. Kiểm tra: `the_first_minute_has_films_and_pages_and_nothing_else`, `nothing_that_stands_still_is_put_into_the_first_minute`, và bài thử app soi nhật ký mọi bài.
- **Chốt phút đầu làm mất luôn đoạn** (bắt được khi thử bản 42, đã sửa). Ảnh tìm cho đoạn khác được AI chọn cho đoạn 6, chốt cuối bỏ ảnh đó nhưng đoạn đã hết lượt tìm nên trống. Chặn ở cuối là chưa đủ, phải cấm từ lúc chia cảnh (`dealt`).
  Bài thử app lúc đầu không thấy vì chỉ dò dòng "nothing will do"; nay dò cả dòng của chốt. Kiểm tra: `a_photograph_does_where_it_is_right_and_there_is_room`.
- **Dấu "nên xem lại" làm cảnh đúng bị coi là chưa chắc** (bắt được khi thử bản 42, đã sửa). Cảnh làm mờ logo phải mang dấu này, mà lúc đầu dấu được gắn bằng cách hạ `sure`. Vì thế cảnh không được xếp xuống ngay, và Claude soát bài không dùng nó thay cảnh sai.
  Nay `sure` chỉ nói hình có đúng không, còn `blurred` nói có chỗ làm mờ cần người xem. Kiểm tra: `nothing_that_stands_still_is_put_into_the_first_minute`, và `thu_app.py --review`.
- **Kênh yêu thích bị app tự bỏ** sau hai lượt không có gì, và video của họ rơi khỏi danh sách vì chỉ được hỏi ở một trong ba câu tìm. Nay không kênh nào bị bỏ hẳn. Kiểm tra: `every_favourite_channel_has_its_turn...`, `a_favourite_channel_goes_first_and_not_for_ever`.

## Đo bản 42 có tích "Chia bài theo chuyện" (bài Cuba và bài DFEE, 02/01/2027; sửa ở bản 44, chưa đo lại)

- **Loại oan vì cờ nước khách** (DFEE: 16 lần "another's flag", 12 lần oan). Đoạn chỉ ghi "Việt Nam" nên tàu Ấn Độ treo cờ Ấn Độ bị loại. Nay mỗi đoạn biết cả các nước cùng trong sự kiện: nước đi đôi ở cột quốc gia của đoạn khác, hoặc được nhắc chung câu từ 2 lần. Chỉ có cờ nước khách thì nơi chốn phải là nước của đoạn. Kiểm tra: `who_is_in_the_event_as_well_is_known_to_every_passage`, `who_came_on_a_visit_brings_a_flag_along`.
- **Loại vì khác ngày dù chỉ là người đang nói** (Cuba: 11 "wrong time", 13 "taken for true"). Nay ở mức B, C: người nói, họp, trụ sở, tàu, phố được lấy ngày khác; bom đạn, cháy, đổ nát, thương vong, bắt giữ, biểu tình phải đúng vụ. AI không trả lời câu này thì coi là phải đúng vụ. Kiểm tra: `who_speaks_may_speak_on_another_day_and_no_bomb_may_fall_on_one`.
- **Loại vì giống cảnh đã dùng** (Cuba 34, DFEE 20). Nay có tích thì cùng người, cùng tàu được trở lại khi cách ít nhất 3 đoạn, tối đa 3 lần; đúng khoảnh khắc đó thì vẫn cấm. Ngưỡng "đúng khoảnh khắc" (giống từ 0,93) là **con số đoán, chưa đo**. Kiểm tra: `in_the_way` trong bài kiểm tra cảnh giống nhau.
- **Chuỗi dài toàn chữ** (Cuba 83 giây, DFEE 45 giây). Nay chọn xong cả bài, tấm chữ nào đứng ngay sau ảnh hay chữ thì thử thay bằng đoạn khác của video đã dùng, vẫn soát như mọi cảnh. Lời báo về kịch bản cũ bị bỏ qua khi chỉ phần sau của đoạn đổi, nay so cả phần sau. Kiểm tra: `words_after_what_stands_still_give_way_to_a_film`.
- **Nền tấm chữ mờ, dùng chung** (một nền cho 7 tấm). Nay nền là hình rõ đã đạt của đoạn gần nhất, mỗi hình lót 2 đoạn rồi mới tới lượt dùng lại, bỏ cảnh của người khác. Kiểm tra: `what_one_says_is_not_written_over_another`, và bài thử app đếm nền rõ, nền mờ.
- **Vì sao nền tấm chữ sửa từ bản 32 đến 42 vẫn hỏng.** Bốn gốc: (1) tấm chữ chỉ được dùng khi đoạn đã tìm hết hình mà không có, vậy mà lại đi tìm ảnh nền bằng đúng lời tìm đó, nên lại không có; mỗi bản chỉ nới ngưỡng của bước này. (2) Hết cách thì rơi về nền tối (bản 32), rồi nền mờ (bản 42), trong khi cả bài có hàng chục cảnh rõ đã đạt. (3) Bài thử chỉ hỏi "có gì phía sau chữ không", nên nền mờ vẫn tính là đạt. (4) Tấm con số có đúng ảnh mà khâu vẽ tự làm nhòe rồi để còn 1/3 độ sáng; các bản trước chỉ sửa khâu tìm ảnh, không mở tấm con số ra xem. Nay không nhòe, để còn một nửa độ sáng; tên tệp có số kiểu vẽ (`DRAWN`) để không lấy lại tệp vẽ kiểu cũ. Kiểm tra: `a_photograph_behind_words_is_to_be_seen`.
  Bản 44 lúc đầu vẫn còn lối (2): mỗi hình lót đủ 2 đoạn là quay về nền mờ. Nay hết lượt thì dùng lại hình rõ ít lót nhất, ở khoảnh khắc khác; nền mờ chỉ còn khi cả bài không có cảnh rõ nào dùng được (khác nước, người khác). Bài thử app hỏng nếu có một nền mờ hay nền trống. Kiểm tra: `words_stand_on_what_is_seen_however_many_of_them_there_are`, `clear_behind` trong `thu_app.py`.
- **Ngắt giữa từ** ("khủng / hoảng", "cơ / quan"). Nay có bảng từ ghép thông dụng `assets/tu-ghep.txt`; từ không có trong bảng vẫn có thể bị ngắt. Kiểm tra: `no_word_is_parted_in_two`.
- **Hai tấm liền nhau lặp chữ.** Nay tấm sau lặp từ 4 chữ liền của tấm đầu thì cả đoạn dùng lời đọc chia phần. Kiểm tra: `nobody_reads_the_same_words_on_two_cards`.
- **Lượt "duyệt cả bài" đọc tên video chứ không xem hình** nên chấm không đáng tin: chưa sửa.

## Đo bản 42 trên bài Cuba (02/01/2027)

Người chấm là chat khác, đọc nhật ký và xem video. Lần đầu chấm 60 %, người dùng chỉ ra lỗi chữ nên chấm lại còn 53 %.

- **Tấm chữ tăng từ 17 lên 29 %, nền mờ giống hệt nhau** (lỗi của bản 42, chưa sửa). Thiếu ảnh thì app lấy cảnh đoạn khác làm mờ rồi lót dưới chữ: 10 tấm chung một cảnh lính tập trận. Bài thử chỉ xem "có gì đó phía sau chữ", không xem có nhận ra hình hay có lặp không.
- **Chữ trên tấm sai** (chưa sửa): mất chữ đầu ("hệ song phương", mất "quan"), ngắt giữa từ ("cuộc khủng / hoảng"), lặp ở hai tấm liền nhau, chép nguyên lời đọc. Đoạn 21 đã có câu AI viết gọn nhưng bỏ vì thiếu ảnh chân dung.
- **Đúng người mà bị loại vì khác ngày** (đoạn 21). Chủ tịch Cuba phát biểu, chấm 80 điểm, loại vì "wrong time", thay bằng 15 giây chữ. Bản 43 cho nới ngày với người phát biểu thông thường.
- **Phút đầu có lỗ 6,4 giây** (đoạn 5): thử 13 cảnh, loại cả 13. Luật phút đầu cấm ảnh và chữ nên không còn gì để lấp. Bản 43 viết sẵn bậc thay thế (trang báo, bên ra tay) để không rơi vào chỗ này.

## Cách làm việc

- (Bản 35 đến 37) Bản 36 và 37 dựng xong mà sổ tiến độ vẫn dừng ở bản 35; bản 37 gộp bốn việc, sửa 37 tệp, không ghi dòng nào vào sổ. Vì sao: danh sách soát chỉ buộc khi đẩy lên
  `main`, mà bản thử dựng từ nhánh; GitHub cũng không chạy kiểm tra mã. Nay `kiem-tra.yml` chạy ở mọi lần dựng, hỏng thì không có file cài. Kiểm tra: `scripts/ci/test_soat_so.py`.
- (02/01/2027) Từ bản 31 đến 44 mỗi ý tưởng chọn cảnh phải dựng app rồi người dùng chạy 25 phút mới biết hơn hay kém; cảnh bị loại không được giữ nên không thử lại được.
  Nay app ghi hết vào `ban-ghi`, thử lại bằng `scripts/thu-thuat-toan`. Lúc dựng bộ thử gặp năm bẫy làm số đẹp giả: cắt khúc dựng tay lùi thêm 0,8 giây như lời AI;
  bài gieo dễ hơn thật (45 % cảnh bị loại, bản 42 thật là 83 %); tính luôn phần kéo quá khúc đúng; lấy bài mỗi đoạn một ứng viên làm độ chính xác;
  bài gieo cho AI xem hết phim trong khi khóa shop chỉ xem ảnh. Bẫy cuối che mất việc cách `chung` bỏ trống đoạn dài chỉ có một ứng viên: thấy được nhờ chạy trên bản ghi của app, đã sửa.
  Kiểm tra: `scripts/thu-thuat-toan/test_thu.py`.
- Chat mới mở từ `main` tưởng bản mới nhất là 31, trong khi nhánh `claude/ban-21` đã tới 36. Phải xem nhánh mới nhất trước khi nói đang ở bản nào.
- Phần ghi chú của một kho khác lẫn vào sổ, nói kho này riêng tư trong khi nó công khai. Chép sổ giữa hai kho thì đọc lại từng dòng.

## Chia bài theo chuyện (bản 39)

| Thấy gì | Vì sao | Cách làm đúng |
|---|---|---|
| Cắt lời đọc ở dấu câu, mỗi câu chỉ có một hình phải đúng y: bản 36 chỉ 59 % đoạn dùng được | Một sự kiện bị xé thành nhiều câu, câu nào cũng tìm riêng; hình cùng sự kiện nhưng không đúng y câu thì bị loại | Chia khi thứ cần thấy đổi, cho ba mức hình, chấm theo mức (`gemini/story.rs`; bài kiểm `a_story_is_cut_where_its_picture_changes`, `a_picture_is_judged_by_the_step_it_is_of`) |
| Lúc soạn: ở vòng hai, AI đặt câu tìm khác thì khối mất luôn ba mức hình | Gỡ mức ở mọi vòng, thay vì chỉ vòng "cùng loại" | Chỉ gỡ ở vòng cuối (`put_otherwise`, bài kiểm `a_wider_way_to_look_is_taken_once_and_nobody_is_asked`) |
| Lúc soạn: khối dài không được tách | Điều kiện tách đòi phần đầu vừa đủ cả hai phía của một mốc | Bài kiểm `a_long_block_is_parted_at_a_sentence_and_goes_on` |
| Không ai biết app không xem thẳng video khi chưa bật khóa Google Gemini | Chỉ khóa của Google xem được cả video; khóa shop chỉ xem ảnh nhỏ, app không báo | Dòng đỏ trên trang "Theo kịch bản" và trang khóa. Không có kiểm tra tự động: chỉ là một dòng chữ, soát bằng ảnh chụp |

| Lúc soạn: bài dài chia theo chuyện không còn trang báo nào ở mở đầu | Khối dài trên 12 giây cần thêm một ảnh đi kèm trang báo; không có ảnh thì bỏ trang báo, nhưng câu đã đánh dấu vẫn bị coi là đang chiếu, nên đoạn sau không được dùng | Bỏ thì trả dấu lại (`given_back`, `unmarked`; bài kiểm nối vào bài của `marked`, và bài thử dài đòi có trang báo) |
| Bài thử dài báo đạt mà cách mới chưa hề chạy | Bài thử cho shop im lâu tới mức app quay về cách cũ; không mục nào kiểm việc đó | Bài thử đếm số khối và đòi không có dòng "quay về cách cũ"; đường lui có bài kiểm riêng (`where_nobody_cuts_a_story_it_is_cut_as_it_always_was`) |
| Bài thử trên Windows bấm trượt nút "Lấy lại cảnh cũ" | Một nấc lăn chuột ở Windows đi ngắn hơn Linux khoảng 58 điểm, tọa độ nút lại đo ở Linux | Chỗ nào bấm sau khi lăn chuột thì ghi tọa độ riêng cho từng hệ, xem ảnh chụp của cả hai |
| (Bản 39 đo thật; bản 40 tắt sẵn cách này, bản thân nó **chưa sửa**) Chỉ 32 % đoạn dùng được. Một hình phải gánh 15 đến 28 giây; ảnh đứng yên 26 giây, tấm chữ 27 giây | Khối theo chuyện dài gấp ba đoạn cũ, trong khi mọi khâu sau vẫn chỉnh cho đoạn 4 đến 12 giây. Bài thử dùng câu nào cũng khoảng 13 giây nên không lộ | Đổi cách chia thì phải thử với khối 25 đến 30 giây, và soát trần số giây của **từng hình** trong dự án làm ra |
| (Bản 39 đo thật, **chưa sửa**) Cảnh du lịch cho câu nói về chiến sự, trừng phạt | Chưa rõ hẳn; nghi vòng tìm cuối gỡ ba mức hình của khối, nên chấm lỏng như cũ. Cần các dòng "block n" trong nhật ký để chắc | Chưa có |
| Bản 35 ghi là "quay về cách bản 28" mà nhiều luật bên trong vẫn là luật mới | Quay về theo mô tả, không so mã | So từng hàm với thẻ của bản muốn quay về rồi ghi chỗ nào giữ, chỗ nào trả; `gemini/v31.rs` có bài kiểm của chính bản 31 |
| (Bản 40 đo thật, **chưa sửa, nguyên nhân còn là suy đoán**) Loại 110 trong 131 cảnh, 12 trong 30 đoạn ra tấm chữ | Nhãn "nothing in it that tells of it" từ 4 lần (bản 31) lên 42 lần với cùng câu hỏi. Lần này có khóa Gemini: bản Flash-Lite soát các cảnh dễ thay cho model của shop, và hình được nêu tên từ "told in" giảm từ 251 xuống 75 | So hai bản thì phải cùng model, cùng khóa được tích; ghi số câu từng model kèm mỗi lần đo. Đo lại bản 40 với Gemini tắt rồi mới sửa mã |
| (Bản 40) Bài dừng hẳn, hiện một tràng lỗi tiếng Anh "Failed to resolve 'www.youtube.com'", bên trên là dòng đỏ "Chưa bật khóa Gemini" nên tưởng thiếu khóa là không làm được | Máy rớt mạng trong chốc lát mà app không chờ; dòng nhắc Gemini vừa chưa được đo vừa hiện màu đỏ như lỗi | Mọi nơi ra mạng (AI, YouTube, ảnh, trang báo, tải cảnh) cùng chờ ở một chỗ, `gap.rs`: cứ 5 giây dò một lần, cứ mỗi phút tự hỏi lại, không giới hạn, tới khi có mạng hoặc người dùng bấm Dừng. Dò bằng tên miền chưa hỏi bao giờ, vì Windows còn nhớ tên cũ thì tưởng có mạng. Cảnh hỏng vì mạng không bị tính là bị loại; bỏ dòng nhắc; `a_network_that_comes_back_is_waited_for`, `it_is_tried_again_by_itself_until_it_is_stopped` và lần rớt mạng giả trong bài thử thứ tư. Việc không chặn thì không hiện như lỗi |
