# Việc cần làm

## Cách làm việc (chốt 31/12/2026)

- [x] GitHub chạy kiểm tra mã và soát sổ ở mọi lần dựng, hỏng thì không ra file cài (`kiem-tra.yml`, `soat_so.py`).
- [x] Ghi kết quả đo bài thật của bản 35, 36, 37 vào `TIEN-DO.md`; ghi kết quả soát bản 37 vào `LOI-DA-GAP.md` (làm lúc soạn bản 39).
- [ ] Bộ cảnh chuẩn: khoảng 100 cảnh thật kèm lời đọc, người dùng chấm đúng hay sai. Sửa luật chấm cảnh thì chấm lại bộ này và so. Cảnh có bản quyền thì không đưa vào kho công khai này.
- [ ] Đưa `CLAUDE.md` mới lên `main`, để chat mở từ `main` cũng biết nhánh mới nhất.

## Bản 42 (người dùng yêu cầu 01/01/2027)

Chi tiết và chỗ trong mã: [BAN-GIAO-42.md](BAN-GIAO-42.md).

Giữ luật chọn cảnh của bản 41. Người dùng xem và nói bài này đăng được.

- [x] (42, đã đo 53 %) **Một phút đầu chỉ có video và trang báo**, không ảnh, không tấm chữ, bắt buộc với mọi bài. Hiện `OPENS` là 20 giây và `FRONT` là 45 giây, lại chỉ là ưu tiên: hết cách vẫn đặt ảnh hay chữ. Thiếu thì nới dần: video cùng người hoặc nơi, rồi đoạn khác của video đã đạt
- [x] (42, đã đo 53 %) Bỏ kiểu chữ khoét ảnh (`Moving::Place`): khó nhìn
- [x] (42, đã đo 53 %) Tấm chữ luôn có hình phía sau: ảnh không khớp hẳn thì lấy cảnh đã đạt trong bài, làm mờ và tối. Nay ảnh nền bị đòi khớp cao hơn 15 điểm so với ảnh đứng riêng, lại phải qua thêm một lần soát
- [x] (42, đã đo 53 %) Tấm chữ dùng câu AI viết gọn, không cắt vụn lời đọc (đoạn 8, 11, 13, 23 bài Cuba)
- [x] (42, đã đo 53 %) Hai lệnh cắt cùng một cảnh ghi chung tệp `.part` làm hỏng ảnh (đoạn 15): mỗi lệnh một tệp tạm, bỏ cảnh trùng trong một đoạn, đọc thử tệp trước khi dùng
- [x] (42, đã đo 53 %) Cảnh người không bị cắt mất đầu (đoạn 14). Nay gặp logo ở góc thì phóng to, cắt bỏ rìa (`Edge`, `Crop`); dải chữ thì đã biết làm mờ. Người dùng hỏi: làm mờ logo thay cho cắt khi cắt sẽ phạm vào đầu. Mờ chỉ để đẹp, không để né bản quyền: kênh chặn vẫn chặn
- [x] (42, đã đo 53 %) Ảnh không đứng một mình quá lâu (đoạn 28: 13,7 giây)
- [x] (42, đã đo 53 %) Kênh yêu thích và kênh bị chặn không giới hạn số lượng; đang chặn ở 20 và 200 (`CHANNELS`, `AVOIDED` trong `script.rs`). Nhiều kênh ưa thích thì không được làm bài chậm đi: xem lại chỗ hỏi từng kênh
- [x] (42, đã đo 53 %) Nút "Xóa hết" riêng cho kênh yêu thích và cho kênh cần tránh; hỏi lại trước khi xóa, xóa nhầm thì lấy lại được
- [x] (42, đã đo 53 %) Nhật ký ghi tên kênh của từng cảnh, đạt hay loại, và có phải kênh yêu thích không; cuối bài có bảng kênh bị loại nhiều nhất (lần đo 41 không tách được)

Người dùng chọn kênh yêu thích vì **an toàn bản quyền** (vẫn lấy bằng tay từ đó), không phải vì hình đẹp: đừng bớt lượt hỏi các kênh này. Bài Cuba bản 41: 80 lượt tìm trong kênh yêu thích, 2 trong 19 cảnh YouTube được dùng; loại nhiều vì "lẫn cảnh" (một video VOV 5 lượt).

- [x] (42, đã đo 53 %) Kênh yêu thích đi trước, thiếu mới ra ngoài
- [ ] (Chuyển sang bản 43) Video ghép nhiều cảnh thì cắt đúng một cảnh bên trong thay vì bỏ cả đoạn
- [x] (42, đã đo 53 %) Báo rõ cảnh nào lấy từ kênh ngoài

Để sau bản 42, mỗi bản một thứ: lọc tốt hơn trước khi cắt (bản 41 cắt 114 cảnh, loại 88, trong đó 35 vì trùng hình); phần loại cảnh sai của bản 32; clip bắt ông Maduro bị từ chối nhầm; bộ 100 cảnh chuẩn.

## Bản 40 (người dùng chốt 31/12/2026)

- [x] (40) Luật chọn cảnh của bản 31 làm mặc định, giao diện và chức năng bản 39
- [x] (40) Chữ động, tách hàng tải và hàng vẽ: giữ
- [x] (40) Bỏ cách lấy cảnh họp báo của bản 39 (người dùng: không cần thiết)
- [x] (40) Đo bằng bài Cuba, có Gemini: 47 %
- [x] Đo bản 41 (luật chọn cảnh y như 40) bài Cuba với Gemini tắt (57 %), cho giống lần đo bản 31; rồi một bài khác
- [x] Bỏ dòng nhắc "Chưa bật khóa Google Gemini" của bản 39 (người dùng bảo bỏ; bản 41)
- [x] Rớt mạng thì chờ, mỗi phút tự thử lại, không dừng cả bài (bản 41)
- [x] Ghi giờ hoàn thành và tổng thời gian đã chạy khi làm xong (bản 41)
- [ ] Đo xong mới thêm, mỗi bản một thứ: phần loại cảnh sai của bản 32
- [ ] Lọc tốt hơn trước khi cắt: bản 39 cắt 96 cảnh thì loại 64
- [ ] Bộ khoảng 100 cảnh thật người dùng đã chấm, để thử luật chấm hình trước khi dựng (đề nghị, chưa chốt)

## Bản 34

- [x] Câu tìm riêng từng cảnh, không gộp hai hình, giữ ý gốc, tư liệu đúng người, tấm chữ có ảnh, hạn thời gian, tìm thêm sau duyệt cả bài (bản 34, chờ đo thật).
- [x] Cứu cảnh có đầu hay đuôi đen bằng một lần cắt lại lệch chỗ (bản 34, `black_ends`). Khung cắt mất đầu người: trả lại khung cũ như bản 29; người quay vốn đã mất đầu thì vẫn bị loại.
- [ ] Ảnh liền ba cảnh, một nguồn dùng dồn: đã trừ điểm lúc chia, chưa soát lại bằng luật ở lượt duyệt cuối.
- Xếp tạm từng cảnh ngay khi có: người dùng chốt làm ở bản 35, mục C.
- [ ] Đo trên bài thật của người dùng và năm chủ đề khác nhau.

## Bản 39 (người dùng chốt 31/12/2026)

Một thay đổi chính về cách chọn hình: **chia bài theo chuyện, mỗi khối có ba mức hình A/B/C** (bước 0 đến 3 của bản bàn giao thuật toán tìm cảnh; gói bàn giao để riêng, không đưa lên kho). Mong: đoạn dùng được ngay từ 59 % (bản 36) lên từ 70 %.

- [x] AI gom lời đọc thành khối theo "thứ cần thấy", máy kiểm lại, sai thì hỏi lại một lần, vẫn sai thì máy vá; AI không trả lời thì chia như cũ.
- [x] Mỗi khối có loại, kiểu nói (việc thật, cáo buộc, giả định, phủ định) và ba mức hình: A đúng chuyện, B cùng sự kiện hay đề tài, C không khí đúng nước. Loại nào được dùng mức nào định trước.
- [x] Câu tìm theo sự kiện, có câu tiếng Anh kiểu tên tin ngay vòng đầu, câu rộng hơn ở vòng hai.
- [x] Khâu soát chấm theo mức của khối. Không bỏ qua "sai vật, sai việc, sai ý"; lời cáo buộc, giả định, phủ định không được chiếu như việc có thật.
- [x] Công tắc cách mới / cách cũ, để so hai cách trong cùng một bản cài.
- [x] Lưu hình đã soát (mặc định tắt) để chấm lại hai cách trên cùng dữ liệu.
- [x] Báo khi chưa bật khóa Google Gemini: app không xem thẳng được video.
- [x] Có sẵn từ sau bản 37: Claude soát bài, app tự sửa, lấy lại cảnh cũ, lấy lại bản sao dự án.
- [ ] Trước khi gửi: bài dài "ngày xấu" (đạt, 40 khối), soát lỗi cũ (đạt), ba sổ (xong); còn thử trên Windows.
- [ ] Người dùng đọc bảng chia khối của vài kịch bản khác kiểu: đạt khi từ 90 % khối đúng ý.
- [x] 1a: bảng tổng kết giờ cuối nhật ký (`clock.rs`, lấy từ nhánh 36A), chỉ đo, không đổi cách làm.

**Để bản 40 trở đi, đo xong 39 mới làm:** quét hết ảnh thu nhỏ trên máy và lập kho cảnh của bài; chia cảnh một lượt cho cả bài, bỏ trần cứng số lần dùng một video; dời ảnh và tấm chữ xuống cuối thang; hộp trích dẫn đè lên hình.
**Chưa hỏi xong người dùng:** có cho dùng khung dọc với sự kiện chính không; bài lịch sử trước khi có máy quay có cho dùng tranh, bản đồ cổ không. Tới lúc đó giữ như cũ: loại.
**Không đưa vào 39:** các việc tăng tốc 1c, 1d của 36A. Người dùng chỉ đồng ý lấy 1a.

## Đang chờ đo: 36A trước, rồi 37 (người dùng dặn 31/12/2026)

"36A - Nhánh riêng" là bản đo tốc độ do **chat khác** dựng: mã bản 36 (`76b4275`), nhánh `claude/bold-cray-mihiv2` của kho Concat, lượt dựng số 38. Số 38 này không phải "Bản 38" ở mục dưới; file cài sau của ta mang số khác.

- **Không** hủy lượt dựng 38, không sửa, không ghép nhánh `claude/bold-cray-mihiv2`.
- **Chưa** đưa vào bản 37: 1a bảng "TỔNG KẾT GIỜ" (`clock.rs`), 1c trang báo mở đầu không bắt cả bài chờ, 1d yt-dlp giải nén sẵn trên Windows. Người dùng đo xong 36A và 37 rồi quyết.
- 1b (việc nặng, việc chọn hình hỏi khóa trung gian trước) bản 37 đã có. 36A còn giảm chờ Gemini mạnh bằng khóa miễn phí từ 75 xuống 60 giây; 37 chưa có, cũng để chờ.
- Tạm **không làm thêm việc tăng tốc nào** cho tới lúc đó.
- Khi ghép: lấy bản 37 làm gốc, ghép tay 6 tệp vướng: `build-app.yml`, `LOI-DA-GAP.md`, `TIEN-DO.md`, `gemini.rs`, `footage.rs`, `auto.rs`.
- Hai bản cài đè lên nhau: đo từng bản một, cùng bài đọc của test 36, cùng cài đặt và model. Video đã xem được nhớ trên máy, nên bản đo sau có thể được lợi: xem nhật ký trước khi so.
- Bản thử 37 (lượt dựng 37) cài và chạy thử trên Windows đạt hết, nhưng bước đăng Releases bị GitHub trả 403, chạy lại vẫn thế, chưa rõ vì sao.

## Đợt tăng tốc sau (trước gọi là "bản 38"; số file cài do GitHub đếm, sẽ khác)

### Bản 38 (người dùng dặn 31/12/2026: để sau, làm khi xong bản 37)

Tăng tốc Kho cảnh theo tệp hướng dẫn tăng tốc (để riêng, không đưa lên kho công khai). Lời dặn khi bắt đầu:

1. Đọc hết tệp hướng dẫn trước. **Chỉ làm BƯỚC 1**, đúng thứ tự, mỗi việc một commit riêng, trên nhánh riêng.
2. Trước khi sửa, nói lại ngắn gọn phải làm gì và chỗ nào không khớp với mã lúc đó.
3. Xong bước 1 thì báo cáo theo mục 8 của tệp rồi **dừng**, chờ người dùng chạy bài thật.

- [x] 1a. Ghi giờ từng khâu, bảng tổng ngắn bằng tiếng Việt. Chỉ đo, không đổi gì (bản 39).
- [ ] 1b. Không đứng đợi model hay hỏng: chế độ Auto hỏi khóa trung gian trước.
- [ ] 1c. Trang báo mở đầu không chặn việc chọn video; phải giữ chỗ cho trang báo.
- [ ] 1d. Đổi `yt-dlp` sang bản giải nén sẵn (Windows).
- [ ] Kiểm tra cuối bước 1.

**Chưa duyệt, đừng làm** (BƯỚC 3, chọn theo số đo của bước 2): A. AI tả hình trước khi biết lời đọc, ở khâu chọn khung; B. như A ở khâu soát;
C. cắt sẵn 2 ứng viên cho đoạn khó; D. soát ngay từng cảnh vừa cắt; E. gộp vài video một lần gọi `yt-dlp`; F. worker `yt-dlp` chạy sẵn;
G. dừng sớm vòng `Kind`; H. giảm khung mỗi giây khi xem video; I. cảnh xếp sớm chỉ là tạm.

**Chỗ bản 37 đã đụng tới, phải xem lại trước khi làm:** thứ tự hỏi model của 1b làm ở bản 37 rồi (còn thiếu các bài thử model im, bận, bị từ chối mà 1b đòi);
bản 37 tách hàng chờ của việc tải và việc vẽ, và tăng số nhóm từ 2 lên 4 trên máy từ 12 luồng có khóa trả tiền, nên số đo bản 36 trong tệp không còn là mốc so thẳng.
Số dòng trong tệp là của commit `76b4275`, tìm theo tên hàm.

## Bản 37 (người dùng chốt 31/12/2026: MCP soát bài)

**Đã làm đến đâu (31/12/2026, chưa dựng file cài):**

- [x] Nút "Tiếp tục (còn n đoạn)": lưu giờ giọng đọc, kế hoạch AI từng đoạn, vòng đang tìm, cảnh đã loại, cảnh trên dòng thời gian. Tắt ngang app cũng làm tiếp được. Cảnh sửa tay được nhớ qua lần mở sau.
- [x] Tăng tốc, phần đầu: vẽ ảnh và tấm chữ không còn đứng chung hàng với tải YouTube (YouTube vẫn tối đa 4 việc một lúc); 4 nhóm thay vì 2 khi máy từ 12 luồng và có khóa trả tiền; việc khó hỏi khóa trung gian trước. **Chưa đo trên bài thật.**
- [x] Chữ động: đoạn chỉ có kế hoạch chữ động không còn bị bỏ qua; không dùng được thì nhật ký ghi lý do; trần tấm chữ 15 % thời lượng.
- [x] Bản sao dự án: 10 phút một bản khi có thay đổi, giữ 10, thêm một bản trước "Làm lại từ đầu" (`concat-host/src/copies.rs`). Nút lấy lại ở cuối trang "Theo kịch bản" (có từ bản sau 37).
- [x] Tên model thật thay cho chữ "Gemini" ở dòng báo chia đoạn; nhật ký tính token theo hệ số thật của shop và ghi số bản cài.
- [x] Claude soát bài, app tự sửa, cài đặt (B3 đến B6), nút lấy lại bản sao: mã xong, **không nằm trong bản cài 37**, vào bản cài kế tiếp (từ 39). Chưa chạy với Claude thật.
- [ ] Người dùng chạy Claude thật một bài: đạt khi tìm ra từ 7/10 cảnh sai, chê oan tối đa 2/10 cảnh đúng, dưới 5 phút; ghi token. Phải hỏi trước khi chạy.
- [ ] Làm rõ điều khoản với Anthropic trước khi phát hành phần này cho nhiều người.
- [ ] Bài 80 đoạn "ngày xấu", bài thử trên Windows, dựng file cài.

**Ai làm** (người dùng chốt 31/12/2026): chỉ một phiên sửa mã bản 37, là phiên đã đo "test 36" và ghi mục E của Bản 35. Phiên khác không sửa mã trên nhánh này, có ý gì thì ghi vào tệp này. Người dùng còn đang trao đổi: **chưa bắt đầu sửa mã**.

**Người dùng chốt thêm** (31/12/2026): kết quả bản 36 (59 %) đăng được, thuật toán chọn cảnh coi như ổn; Claude soát bài làm luôn trong 37; giữ bản sao dự án làm trong 37; tấm chữ không đếm theo số tấm mà theo tỷ lệ, tối đa 10 đến 15 % cả bài, chỉ khi hình yếu; lưu kế hoạch, kết quả đã chấm, vòng đang đứng và giờ đọc để làm tiếp.

**Thấy khi soi mã, phải làm trong 37:**

- [ ] `Passage::items` (cảnh như lúc xếp) không được lưu. Tắt app mở lại thì `lies_as_laid` nhận danh sách rỗng và coi là chưa ai sửa: không biết cảnh nào người dùng sửa tay, cảnh mới dễ xếp chồng cảnh cũ. Phải lưu trước khi làm "Tiếp tục" và tự sửa.
- [ ] Đoạn 10 của "test 36": duyệt cuối (`over_all`) chỉ đổi sang cảnh dự phòng, không cái nào đạt thì giữ cảnh cũ và ghi chú, không tìm mới. Bước tự sửa sau khi Claude soát chính là chỗ chữa.
- [ ] Trần chữ `WORDS` đang là 10 % thời lượng cho mọi kiểu chữ, lượt cuối cùng không theo trần.
- [ ] **Tốc độ** (người dùng cần nhanh hơn hẳn, giữ kimi và gpt, giữ cách chọn cảnh; làm ngay sau nút "Tiếp tục"). Đo "test 36", giây cộng dồn các dòng "a lot of": chọn và cắt 599 + 544, trang video 266 + 155, tìm 74 + 90, tên 9 + 17. Lượt 1 cắt 91 lần cho 15 đoạn có cảnh. kimi và gpt không bận lần nào; chỉ đợi model hỏng khoảng 1,5 phút. Chỗ nghẽn là xếp hàng, không phải AI. Các bước, đo riêng từng bước:
  - Ghi nhật ký số giây tải, cắt, vẽ (nay không có) để biết trước và sau.
  - Nâng số nhóm chọn và cắt cùng lúc (`LOTS` 2, `lanes` 3) khi có khóa shop; mức cũ đặt theo hạn của Gemini miễn phí. Lệnh tới YouTube đi qua một cửa chung, tổng không vượt mức hiện nay.
  - Gối đầu: nhóm này đang cắt thì nhóm sau đã tìm và mở trang. Đoạn đã trượt vòng `Same` thì sang `Akin` ngay, không đợi cả vòng.
  - Trong `cut_lot`: cảnh nào cắt xong thì chấm ngay, không đợi cảnh chậm nhất của nhóm.
  - Thử lấy vài khung để chấm trước, đạt mới cắt đủ. Phải chấm đúng những khung như nay để kết quả không đổi.
  - Nghe giọng đọc song song với lúc lên kế hoạch, nếu kế hoạch không cần giờ đọc.
  - Canh: không trùng hình thêm, YouTube không chặn, máy yếu không treo. Số giây mục tiêu là ước tính, chưa đo.
- [ ] Người dùng tích kimi và gpt cho việc khó thì việc khó phải hỏi hai model đó trước. Nay thứ tự "Tự động" (`asked_in_turn`, `Heavy`, `Chosen`) hỏi `gemini-3.8-flash` miễn phí trước: 1 lần được trên 10, có lần chờ 75 giây. Gemini miễn phí giữ cho xem video và việc dễ. Màn hình nói rõ model nào làm việc gì.
- [ ] Nhật ký tính token shop bằng hệ số viết cứng ×2 ("where each counts twice", `gemini.rs`). Hệ số thật app đã đọc được từ trang shop (`shop.rs`, `Sold::times`): dùng số đó. Lúc xem 31/12/2026: `kimi-k3.2-flash` ×0,19, `gpt-6-sol` ×1,5; "test 36" vì vậy tốn khoảng 300 nghìn sau hệ số, không phải 1,55 triệu.
- [ ] Đề xuất, chờ người dùng trả lời: tìm đủ các cảnh thay rồi mới xếp một lần (để hoàn tác đúng một bước); sai người, sai nước, sai việc thì sửa cả khi bài trên mức; việc dừng sớm để bớt token dời sang 38, sau khi có một bài chạy liền mạch.

Bản cài 37 gồm hai phần, làm theo thứ tự: **nút "Tiếp tục"** (ở mục Bản 35 bên dưới, người dùng gặp thật) rồi tới **MCP soát bài** (mục này). Phần đầu phải chạy trọn vẹn dù phần MCP chưa xong.

Cách làm đầy đủ: tệp hướng dẫn của người dùng (để riêng). Đọc kết quả bản 36 trước, kém bản 28 thì hỏi người dùng làm gì trước.

- [ ] 1. Bộ lệnh gọn `--mcp review` (bộ 50 lệnh hiện nặng 150 nghìn ký tự).
- [ ] 2. `review_read` và `review_sheet`: đọc cả bài và bảng ảnh gộp, không cần đóng dự án.
- [ ] 3. `review_write`: chỉ ghi góp ý vào `footage/soat.json`.
- [ ] 4. App tự tìm lại và tự thay khi bài đúng dưới mức đặt (mặc định 70 %, chỉnh trong app), có rào: không đụng cảnh sửa tay, không tìm được thì giữ cảnh cũ, mỗi bài một lượt, hoàn tác được.
- [ ] 5. Xếp xong là app **tự gọi Claude Code chạy ngầm** để soát, không mở chat, không hỏi phép từng lần, chọn được model. Hỏi Anthropic về điều khoản trước khi phát hành rộng.
- [ ] 6. Hiện đúng tên model thay chữ "Gemini" viết cứng (ghi ở mục Bản 35, D).
- [ ] 7. Đo trên bài thật: thấy được bao nhiêu cảnh sai, chê oan bao nhiêu, tốn bao nhiêu.

## Bản 35 (làm ngày 30/12/2026, người dùng chốt gộp hết: chọn cảnh bản 28, giao diện bản 34, AI mạnh, chữ mới, TinyASR, xếp ngay)

**Cách gọi số** (người dùng chốt 31/12/2026): nói với người dùng thì gọi theo số file cài. Đang thử là 36, lần dựng tới là **37**; cả hai đều thuộc đợt "Bản 35" này. Việc còn `[ ]` ở mục này xét làm trong 37.

Bắt đầu từ mã bản 34 mới nhất (nhánh `claude/ban-21` của kho HBHStudio), không phải `main`. Đọc xong nói ngắn cách làm rồi mới làm. Chưa thử đạt trên Windows và người dùng chưa đồng ý thì không phát hành, không đẩy `main`.

**A. Tấm chữ và ảnh**, theo `docs/ban-35/HUONG-DAN-BAN-35.md` (mã mẫu ở `docs/ban-35/ma-nguon/`; video mẫu `5-kieu.mp4` người dùng giữ, không đưa vào kho). Làm đúng thứ tự:

- [x] 1a. Ảnh được soi đúng khổ của nó, không thêm viền đen (`look::still`). Bản 34 vẫn còn: `under` gọi `look::strip`.
- [x] 1b. Đoạn dài: phần đầu là chữ có ảnh, các phần sau là ảnh. Bản 34 đã cho mọi phần có ảnh nền, nhưng vẫn là chữ ở mọi phần: xem lại, đừng làm chồng.
- [x] 1c. Chân dung đúng người chụp ở nước khác không bị loại vì "another country" (`against`). Bản 34 vẫn còn.
- [x] 1d. Ghi điểm cao nhất và lý do khi một đoạn không còn ảnh nào (`under`).
- [x] 2. Năm kiểu tấm chữ mới (nơi chốn, người phát biểu, hai bên, dồn dập, lời nguyên văn), kiểu thay thế khi thiếu ảnh. `motion.rs` chưa từng biên dịch.
- [x] 3. `true_to` lỗi mạng thì hỏi lại một lần; tấm bị loại thì hỏi lại kèm lý do; thiếu ảnh thì lấy khung phim làm nền (**chưa làm phần khung phim làm nền**: không có ảnh nào thì vẫn là nền tối trơn).
- [x] Đo lúc vẽ thử (xem TIEN-DO): trước đây mỗi tấm mới vẽ 11 đến 17 giây bằng Edge, bản 34 vốn đã nghẽn ở khâu vẽ. Vẽ lúc đang tải phim, giữ hạn 30 phút. Không tăng tổng token.

**B. Nghe giọng tiếng Việt bằng TinyASR**, theo `docs/TINYASR.md` (bộ đo ở nhánh `claude/tinyasr`, thư mục `docs/tinyasr/`):

- [x] Gắn TinyASR cho bài tiếng Việt, giữ Whisper làm dự phòng khi lỗi hay thiếu tệp; sửa `hear` để không chọn theo dung lượng lớn nhất.
- [x] Đưa tên riêng trong kịch bản vào để nghe đúng, không viết cứng tên nào vào mã.
- [x] Giờ từng từ: thử `words::settle` rồi đo, không bù hai lần.
- [x] Mỗi ngày quét bản mới một lần, thử trên đoạn mẫu, **hỏi người dùng trước, không tự thay**; giữ bản cũ và nút quay về.
- [x] Đo lại theo mục 7 của tệp đó, thử trên Windows (đường dẫn có dấu, máy không có AVX-512). Đo trên Linux: sai từ 6,0 % (đưa tên riêng: 4,7 %), 6/144 câu lệch quá 1 giây (5/144). Bài thử tự động nghe đoạn mẫu trong thư mục có dấu, cả khi giả làm máy không có AVX-512 (`hears` trong `thu_app.py`). **Bộ đo đủ 5 bài chưa chạy trên Windows.**

**C. Xếp cảnh xuống dòng thời gian ngay khi chọn xong** (người dùng chốt 30/12/2026):

- [x] Cảnh AI chấm chắc chắn đúng thì xếp ngay, đánh dấu "tạm". Cảnh còn nghi ngờ và tấm chữ để cuối bài mới xếp.
- [x] Duyệt cả bài xong thì đổi cảnh cần đổi rồi bỏ dấu "tạm". Không khóa cảnh sớm làm mất bước duyệt cuối. Hiện `Reviewed` bỏ qua cảnh đã đặt (`laid`): phải sửa chỗ này.
- [x] Cảnh người dùng đã sửa, dời hay xóa thì không đụng.
- [ ] Thử (chưa làm, chỉ mới xem lại mã): đổi cảnh tạm, hoàn tác, dừng giữa chừng, tắt app rồi mở lại, máy yếu vừa tìm vừa xem thử.

**D. Thêm ngày 30/12/2026:**

- [ ] Dòng "Gemini đã chia đoạn và viết từ khóa" (`footage.geminiDid`), "Gemini đang đọc kịch bản", "Gemini đang xem…" là chữ viết cứng: model nào làm cũng hiện "Gemini". Đổi thành tên model thật đã trả lời (người dùng hỏi khi chạy thử bản 36).
- [ ] **Nút "Tiếp tục"** (người dùng chốt 31/12/2026, bản cài số 37 phải có). Nay bấm Dừng rồi thì nút hiện lại chữ "Tự tìm và cắt" (`footage.auto`, `footage-page.slint`), không ai biết bấm vào là làm tiếp. Cần:
  - Còn đoạn chưa có cảnh sau khi dừng, tạm dừng hay tắt app mở lại thì nút ghi "Tiếp tục", kèm số đoạn còn lại. Bài mới tinh vẫn ghi "Tự tìm và cắt". Sửa cả câu `footage.autoPaused`, `footage.anewDone` cho khớp, đủ mọi tệp ngôn ngữ.
  - Làm tiếp chỉ tìm đoạn còn thiếu: giữ đoạn đã chia, cảnh đã chọn, cảnh đã xếp. Xem có giữ được kế hoạch của AI để khỏi tốn token hỏi lại không.
  - Lưu giờ đọc của từng đoạn (`script.voice`) vào tệp dự án. Nay `save_script` không lưu, nên tắt app mở lại là nghe giọng đọc lại từ đầu; bấm Dừng lúc đang nghe cũng mất phần đang nghe (người dùng gặp thật 31/12/2026). Giọng đọc và lời không đổi thì dùng lại, đổi thì mới nghe lại. Lúc làm tiếp phải hiện "Đã xong x/y đoạn, đang làm tiếp".
  - Làm tiếp không tốn token làm lại (người dùng hỏi 31/12/2026). Đo thật "test 36": lên lại kế hoạch chỉ 27 nghìn token; đáng kể hơn là lượt 2 chạy lại vòng `Same` từ đầu cho 17 đoạn đã qua vòng đó, tốn 255 nghìn (có lấp thêm 8 đoạn). Lưu vào dự án cho từng đoạn còn thiếu: `Open` (kế hoạch `plan`, `ideas`, vòng đang đứng `near`, câu đã tìm `tried`, `titles`) và những video, ảnh đã chấm kèm kết quả. Tiếp tục thì vào đúng vòng đang dở, không hỏi lại thứ đã chấm. Lời của đoạn đổi thì bỏ phần đã lưu của đoạn đó.
  - Thử thật: dừng ở từng bước (chia đoạn, tìm, cắt, duyệt cuối, đang xếp cảnh) rồi tiếp tục; tắt app mở lại rồi tiếp tục. Không mất cảnh, không xếp trùng, không đụng cảnh người dùng đã sửa.
- [x] TinyASR làm theo bảng gói (`PACKS` trong `concat-speech/src/tinyasr.rs`): thêm tiếng khác chỉ là thêm một dòng, một đoạn mẫu có lời đúng và tên gói trong các tệp ngôn ngữ. Bản 35 chỉ bật gói tiếng Việt, tên "Tiếng Việt nhanh (TinyASR)", đứng đầu danh sách.
- [ ] Gói tiếng khác (kho có riêng tiếng Trung, Hàn, Nhật; tiếng Anh đi chung với Tây Ban Nha, Ý, Bồ Đào Nha): làm khi người dùng cần. Phải đo trước khi bật.

Lưu ý: B làm phụ đề đúng và nhanh hơn, không làm hình chọn đúng hơn.

Mọi việc đã trao đổi mà chưa làm nằm ở đây, kể cả lỗi chưa sửa. Làm xong thì đánh dấu `[x]` và ghi số bản. Bàn thêm việc mới thì thêm dòng ngay lúc đó.
Trước khi bắt đầu một bản và trước khi đẩy lên `main` đều đọc lại tệp này. Lỗi đã gặp và cách sửa: `LOI-DA-GAP.md`. Kết quả đo từng bản: `TIEN-DO.md`.

`[x]` là đã có trong mã và qua kiểm tra tự động. Việc cần bài thật mới biết thì ghi thêm "chờ đo thật".

**E. Sau khi đo bài thật "test 36"** (người dùng đồng ý 31/12/2026, làm trong bản cài 37; số đo ở `TIEN-DO.md`):

- [ ] Cảnh đã xếp ngay mà duyệt cuối chê thì phải đổi. Đo thật: đoạn 10 xếp sớm, sau app tự ghi là không liên quan mà vẫn giữ; cả bài không cảnh nào được đổi. Tìm nguyên nhân trước (nhánh `ScriptMsg::Reviewed` trong `script.rs`, hay duyệt cuối không có cảnh thay).
- [ ] Vòng cuối dừng sớm khi tìm mãi không ra, không đặt lại trần token cứng. Đo thật lượt 2: `Akin` và `Kind` tốn 298 nghìn token, chỉ lấp thêm 3 đoạn. Đoạn còn lại dùng chữ động trên ảnh đúng nội dung.
- [ ] Chữ động không lên: 3 đoạn phải dùng chữ (20, 25, 32) đều ra kiểu cũ dù có ảnh nền. Ghi nhật ký vì sao `moved` không dùng (AI không soạn, thiếu ảnh, chữ quá dài, thiếu trình duyệt, đoạn gần cùng kiểu), rồi sửa. Tối đa 2 đến 3 tấm động một bài, chỉ cho đoạn hình yếu.
- [ ] Ba đoạn nên thay để làm bài thử: 10 (dự tiệc thay cho tuyên bố tập kích), 12 (người câu cá thay cho thiết bị không người lái), 13 (thành phố yên bình, dùng lại ảnh đoạn 1, thay cho kho vũ khí bị phá). Sửa bằng luật chung, không viết cứng chủ đề.
- [ ] Cuối lượt xếp nhiều cảnh cùng lúc: 8 dòng "a piece would not open: Busy". Xem có mất cảnh không.
- [ ] Nhật ký ghi số bản cài: nay chỉ có mã commit, không biết chắc là bản nào.
- [ ] (Đề xuất, người dùng chưa chốt) Giữ bản sao dự án: 10 phút một bản khi có thay đổi, 10 bản gần nhất, thêm một bản trước "Làm lại từ đầu".
- [ ] Dựng xong chạy một bài liền mạch, không dừng, để có số phút và token so được.

**F. Bản cài 38** (đề xuất, người dùng chưa chốt): tách thuật toán chọn cảnh thành bộ luật rời, thêm và đổi ở thẻ Tiện ích, luôn có bộ gốc không xóa được. Lần đầu chỉ dời chỗ, không đổi luật, chạy lại cùng một bài để so.

## Luật dựng hình người dùng đã dặn (bản nào cũng phải giữ)

Mỗi luật phải có chỗ kiểm tự động. Luật nào chưa có thì ghi rõ là chưa, không được để im. Trước mỗi lần phát hành soát lại từng dòng này.

| Luật | Trong mã | Kiểm tự động |
|---|---|---|
| Mở đầu tin tức phải có trang báo thật, bôi vàng và PHẢI lại gần câu đó | Có báo từ bản 30 (`paper_to_open`); lại gần từ bản 31 (`closer`): không tới 1,4 lần thì bỏ trang | Có báo: `a_paper_opens_it_whatever_was_answered`. Lại gần: `words_that_are_marked_are_gone_near_to_or_the_page_is_not_shown` và bài thử đọc mức lại gần trong nhật ký |
| Trang báo chỉ 1 đến 3 tờ cả bài, chỉ ở đoạn đầu (chốt 30/12) | Bản 31: `pages_for`, `front` (45 giây và 10 đoạn đầu) | `pages_of_papers_are_three_at_the_most`, `only_what_is_said_and_printed_is_put_up`, bài thử đếm trang |
| Tỷ lệ bài khoảng 5 phút: video đúng sự kiện 55–65 %, ảnh 25–35 %, tấm chữ tối đa 10 % và mỗi tấm không quá 7 giây (chốt 30/12) | Bản 31: `MOVING` 65 % (mềm: quá mức thì ảnh đứng trước, không có ảnh vẫn lấy video), `WORDS` 10 %, `laid_out` | 7 giây: `no_words_are_up_for_longer_than_seven_seconds` và bài thử. Tỷ lệ: app tự ghi vào nhật ký dòng `shown by` (`what_is_shown_by_what_is_counted`); 25–35 % ảnh **không có gì bắt buộc**, phải đo trên bài thật. Hết hình thật thì tấm chữ vẫn vượt 10 % còn hơn để trống |
| Sau đoạn đầu: video → ảnh (ảnh trong bài báo) → ảnh ghép nói cùng ý → tấm chữ; câu có số liệu cũng vậy (chốt 30/12) | Bản 31: thứ tự trong `by_sight`, `stood`, `of_the_whole` | `what_stands_for_a_passage_is_looked_for_in_its_place`, bài thử có một câu ra ảnh gạch chéo và một câu số liệu tới cuối mới ra tấm chữ |
| ~~Sự kiện, số liệu: tìm báo trước khi tìm video lượt hai~~ Bỏ từ 30/12, thay bằng luật trên | | |
| Hình trùng chỉ giữ một, so bằng HÌNH chứ không bằng mã video | Bản 30: `eye::Look`, `up_already` | `two_who_are_named_are_told_apart_by_more`; ngưỡng đo trên 234 ảnh |
| Trùng thì thay bằng video khác, ảnh, ảnh ghép, rồi mới tới tấm chữ | Bản 31: bỏ bước thay bằng trang báo, còn video → ảnh → ảnh cùng ý → tấm chữ | Bài thử (thứ tự chung với dòng trên) |
| Ảnh tự tạo đủ kiểu: câu lớn, con số, danh sách, mốc ngày | Bản 30: thẻ dài không còn bị ép về kiểu chạy chữ khi có ảnh nối sau | Bài thử: có thẻ con số |
| Không đoạn nào trống | Bản 30: `Card::spoken` tới 14 dòng, chữ lặp còn hơn trống | `a_long_passage_of_short_clauses…` và bài thử |
| Một video tối đa 3 đến 4 lần, kênh nên tránh không bao giờ dùng | Có từ trước | Có |
| Không sai người, sai nước, sai việc; trích báo đúng nguyên văn | Có từ trước; bản 31 thêm: không rõ nơi mà thiếu thứ được nhắc thì loại, chỗ sai kéo theo 10 giây quanh nó, sai hai lần thì bỏ video | `nothing_that_tells_of_it_is_nothing_of_it`, `what_is_beside_the_wrong_thing_is_wrong_for_that_passage`; phần còn lại do model chấm |

Bản 30 đo được 56 %, không hơn bản 28 (61 %). Người dùng chốt ngày 30/12: bản 31 lấy cách chọn hình của bản 28 (`bc33162`) làm gốc, giữ trang API, các sửa lỗi, bỏ hình trùng và không để đoạn trống.

## Bản 28 (đã phát hành 29/12/2026, thử trên Windows đạt hết, đã đo bằng bài thật)

- [x] Danh sách model của shop, chia nhóm, tích chọn, đề 30 câu, tự thi, gợi ý, dùng thử, tự về model cũ
- [x] Shop gỡ model thì chuyển sang con đã đạt; ô để trống không bị ghi đè
- [x] Gợi ý đổi model hiện ở đầu trang API, không nằm trong mục gập
- [x] Card màn hình không bị bỏ vĩnh viễn vì một video hỏng
- [x] Cảnh gần đạt giữ lại tệp đã cắt, không cắt hai lần
- [x] Khóa shop không xem được cả video thì không hỏi thử nữa
- [x] YouTube chặn thì nhận ra trên Windows, nghỉ hỏi, làm tiếp bằng báo, ảnh, thẻ (chờ đo thật)
- [x] Video bị loại vì sai lần thì không dùng lại cho đoạn đó
- [x] Trần 30 % thời lượng cho trang báo và thẻ chữ, tính cả cảnh có sẵn (chờ đo thật)
- [x] Thẻ chữ chỉ vẽ sau khi đã tìm hết video, ảnh, phim kho
- [x] Thẻ dài quá 8 giây thì nửa sau là ảnh, nếu có ảnh đúng
- [x] Thẻ bắt đầu giữa câu có dấu "…" ở đầu
- [x] Loại cảnh có chữ chìm của kho phim, dòng tên người làm, khung hẹp giữa viền mờ, phim cũ cho chuyện nay (chờ đo thật)
- [x] Loại video dọc và hình hẹp giữa hai viền đen, đo thẳng trên hình

## Bản 29

Chỉ bắt đầu khi đã có kết quả bài thật của bản 28 (người dùng dặn); có số rồi thì xếp lại thứ tự bên dưới.

Đã có kết quả bản 28 (xem `TIEN-DO.md`). Thêm từ bài đo ấy, làm trước các việc nhỏ:

- [x] (29) Hình trái với tên video, hay không có gì chứng tỏ nơi chốn, thì không coi là đúng nơi (tàu COSCO dùng ba lần cho cảng Havana)
- [x] (29) Vật quân sự của một nước không được đứng cho nước khác (UAV Nga cho UAV Cuba)
- [x] (29) Cảnh đã bị loại cho một đoạn thì không lấy lại từ đồ dư cho chính đoạn đó
- [x] (29) Thẻ chữ dài quá 7 giây thì chia hoặc thay bằng hình; trang báo và thẻ chữ không nối nhau quá lâu
- [x] (29) Ghi `Nguon tu lieu.txt` lần lượt từng dòng, hai cảnh ghi cùng lúc không trộn dòng
- [x] (29) Cắt khung không được cắt mất mặt người đang nói
- [x] (29) Phóng to trang báo không cắt cụt chữ hai bên
- [x] (29) Cảnh đầu bài phải có chuyển động: không mở bằng ảnh tĩnh nhạt rồi thẻ chữ
- [x] (29) Tìm YouTube đầu mỗi lô còn chờ tới 111 giây: nơi mất thời gian nhiều nhất, làm trước mọi việc tăng tốc khác
- [x] (29) Video đã một lần không chép nguyên được thì lần sau đọc thẳng (23 lần hỏng trên 10 video)

Từ hai bản nhận xét của người dùng, đã đối chiếu với nhật ký thật (`(29)` là đã làm ở bản 29, đạt bài thử giả; việc nào do model chấm thì còn chờ đo trên bài thật):

- [x] (29) Cảnh đã chấm đạt thì không đem chấm lại ở lượt cắt sau (đoạn 9 bản 28: 90 điểm rồi mất, thành thẻ chữ 11 giây)
- [x] (29) Lỗi của cả video (chữ chìm, viền, phim cũ) thì đoạn đó bỏ luôn cả video; hai đoạn khác nhau cùng thấy thì bỏ cho cả bài
- [x] (29) Đoạn đã loại một cảnh của video nào thì thử video khác trước, rồi mới thử chỗ khác của video đó
- [x] (29) Video chỉ gần đúng thì tối đa hai lần, cảnh mượn từ đồ dư một lần
- [x] (29) Câu phủ định: tả điều có thật, thứ bị phủ định vào ô `never`
- [x] (29) Chọn báo: tít nói thẳng về sự kiện đứng trước, bài chỉ nhắc qua thì thôi
- [x] (29) Phim tư liệu khung gần vuông được dùng cho lời kể chuyện ngày xưa
- [x] (29) Tối đa 12 lệnh tìm YouTube cùng lúc cho cả app. Tính từ mã: bản 28 lúc cao nhất khoảng 24 lệnh, bản 29 không có trần sẽ lên khoảng 28
- [x] (29) Mở đầu ưu tiên hình động trong 20 giây (trước là 15)
- [x] (29) Cảnh chỉ dựa vào tên video mới coi là đúng: mỗi video một cảnh, ở mọi vòng
- [x] (29) Chọn bài báo xét cả chú thích ảnh đầu bài; bài không có chú thích thì không bị trừ
- [x] (Bản 30, lỗi đo được ở bản 29, làm trước) Câu hỏi rớt mạng sau khi chờ lâu thì hỏi tiếp model khác, không bỏ luôn. Bài thử phải giả đúng kiểu rớt này (đã viết, chờ đo trên bài thật)
- [x] (Bản 30, lỗi đo được ở bản 29, làm trước) Không đoạn nào được để trống: hết cách thì ảnh, trang báo, thẻ chữ, sau cùng là kéo dài cảnh bên cạnh (đã viết, chờ đo trên bài thật)
- [x] (Bản 30, lỗi đo được ở bản 29) Video đã bị loại cho một đoạn thì không nhận lại cho chính đoạn đó (đã viết, chờ đo trên bài thật)
- [x] (Bản 30, lỗi đo được ở bản 29) Không quá 2 thẻ chữ liền nhau: bản 29 có 3 thẻ, 20,6 giây (đã viết, chờ đo trên bài thật)
- [ ] (Sau bản 30: người dùng cần chất lượng trước) Giảm token, làm sau khi có nhật ký bản 29, mỗi lần một việc và so lại chất lượng. Mốc so: 22,5 nghìn token một đoạn, 61 % đoạn dùng được ngay
  - [ ] Đo trước: cộng token theo từng loại câu hỏi (chọn khung, đọc báo, soát cảnh, chia bài) từ nhật ký; ghi thêm số token shop báo là đã nhớ sẵn, nếu có
  - [ ] Chọn khung: gửi 5-6 tấm sáng giá nhất trước, còn đoạn chưa có cảnh tốt mới gửi các tấm sau (nay gửi tới 14 tấm một lượt; câu duy nhất đọc được số là 21,6 nghìn token, cả bài có 21 câu)
  - [ ] Đọc báo: chỉ gửi tít, đoạn mở đầu, các đoạn có con số và các đoạn gần lời đọc nhất (nay tới 14 đoạn mỗi bài, câu nặng nhất 29,5 nghìn token)
  - [ ] Bỏ khung giống nhau trong một tấm bằng AI nhỏ trên máy; ngưỡng phải đo trên tấm thật, vì hai khung họp báo giống nhau vẫn có thể là hai người khác nhau
  - [ ] Chờ gộp cảnh ở lượt soát 2 và 3: lượt đầu đã gộp tới 6 cảnh, các lượt sau thường chỉ 1-3 cảnh một câu; gộp thêm thì phải chờ lâu hơn, cân với thời gian
- [ ] (Sau bản 30, làm riêng để so được; người dùng đề nghị) Chia đoạn và viết từ khóa bằng model việc khó; nay model việc thường làm theo 4 phần cùng lúc, model việc khó chỉ đọc lại cả bài.
      Thử trước: cùng một bài cho hai model chia, so chỗ cắt câu, từ khóa, tên nước. Phải có đường lui sang model việc thường: model mạnh viết dài hay chậm (bản 26 từng kẹt ở bước này)
- [x] (Bản 30, chờ đo thật) Hết phần cho tấm chữ thì hình giống được quay lại, cách ít nhất 8 đoạn, tối đa 3 lần; video một căn phòng trùng 3 lần thì thôi cắt
- [x] (Bản 30) Câu lập kế hoạch rớt cả hai model thì hỏi lại một lượt, chia đôi nhóm
- [x] Đo bản 30 bằng bài thật: 56 % dùng được ngay, bản 28 là 61 %. Số ở `TIEN-DO.md`
- [x] (Bản 31, chờ đo thật) Theo đúng hẹn: lấy cách chọn hình của bản 28 làm gốc, giữ trang API, các sửa lỗi, bỏ hình trùng và không để đoạn trống (đã chốt 30/12)
- [x] (Bản 31, chờ đo thật, người dùng dặn) Trang báo chỉ để xác nhận tin ở đoạn đầu: cả bài 1 đến 3 tờ. Phải là trần riêng cho trang báo; nay chỉ có trần chung 30 % cho báo và tấm chữ
- [x] (Bản 31, chờ đo thật, người dùng dặn) Trang báo đã bôi vàng thì phải lại gần câu đó. Nay cột chữ rộng hay trang có khoảng trắng bên phải thì mức lại gần tính ra gần bằng 1 (`paged`, `column` trong `drawn.rs`); lại không đủ gần thì bỏ trang đó
- [x] (Bản 31, chờ đo thật, người dùng dặn) Câu không có hình trực tiếp thì nghĩ hình thay thế: "cắt đứt quan hệ ngoại giao" tìm ảnh lãnh đạo hai nước gặp hoặc bắt tay, vẽ gạch chéo lên. Luật chung cho mọi chủ đề, không viết cứng tên nước
- [x] (Bản 31, chờ đo thật, người dùng dặn) Lấy ẢNH trong bài báo nhiều hơn là chụp TRANG báo; ảnh đứng trước tấm chữ
- [x] (Bản 31, chờ đo thật) Bước vẽ cuối bỏ qua trần: bản 30 vượt 42 giây, tấm chữ dài 13 đến 15,6 giây. Tấm chữ không quá 7 giây
- [x] (Bản 31, chờ đo thật) Nơi quay "không rõ" và hình không có thứ lời nhắc mà vẫn được 75 đến 85 điểm (đoạn 14, 23, 24); video đã loại 65 điểm lại được nhận 80 điểm 23 giây sau (đoạn 17)
- [ ] (Bản 31, chưa làm) Ghép hai ảnh cạnh nhau trong một khung. Bản 31 mới có ảnh một tấm, có hoặc không gạch chéo
- [x] (Đã đo 30/12, chưa đạt, xem `TIEN-DO.md`) Đo bản 31 đúng bài cũ, thả giọng đọc vào trước khi bấm. Mục tiêu: hơn 61 % dùng được ngay, dưới 809 nghìn token, 29 phút
- [x] (Bản 31, chờ người dùng bấm) Đề 37 câu, lỗi hay mắc của từng con, mục "Thi bằng cảnh của dự án này" cho vòng 2. Cách bấm, chia đợt và ước tính token: `THI-AI.md`
- [ ] (Chờ kết quả thi) Lập bảng, chọn con thắng. Lời dặn gốc: Chấm lại AI. Sửa luật trước, rồi thêm vào đề 30 câu (`exam.rs`) các bẫy giống lỗi thật ở bản 30: hình không có thứ lời nhắc (14, 23, 24), đúng người sai dịp (7, 18, 29), cảnh quảng cáo lẫn vào (17), dính chữ; hỏi một hình hai lần xem điểm có nhảy không (đoạn 17: 65 rồi 80). Chỉ dùng ảnh được phép để trong kho công khai. Người dùng muốn thi nhiều con hơn. Vòng 1, cả nhóm làm đề (hệ số ở shop ngày 30/12, đọc lại trước khi thi): `kimi-k3.2-flash` 0,15 (mốc), `gpt-6-sol` 1,5 (đang dùng), `gpt-6-luna` 0,3, `gpt-6.1-terra` 0,75, `gpt-6.2-sol` 1,5, `gemini-3.8-flash` 2, `grok-4.7` 2, `claude-haiku-5-5` 1,3, `claude-sonnet-5-6` 2, `deepseek-v4.1-flash-1214` 0,15, `glm-5.3-flash` 0,2, `minimax-m3.1-flash` 0,14, `mimo-v2.6-pro` 0,2, `step-5` 0,6, `hy4.1-flash` 0,001. Vòng 2, ba con khá nhất chấm lại đúng các cảnh sai và một số cảnh đúng của bản 30 ngay trên máy người dùng, hình không đưa vào kho công khai. Người dùng tự bấm và tự đổi model. Hướng nên xét nếu con đắt chấm tốt hơn: con rẻ lọc trước, con tốt chỉ duyệt lần cuối những cảnh sắp được dùng
- [x] (Bản 30) Biểu tượng HBH trong app, file cài và lối tắt. Tên app: xem dòng dưới
- [x] (Bản 31, đã viết, đi cùng bản kế tiếp) Đổi tên hiển thị thành HBHStudio: người dùng đã chốt. Cửa sổ, lối tắt, Cài đặt, trình cài đặt đổi tên; lối tắt cũ được dọn khi cài đè.
      Giữ nguyên: mã cài đặt, thư mục cài, thư mục dữ liệu, `concat.exe`, tên tệp cài (app tìm bản mới theo tên đó), thư mục dự án `Desktop/Concat`, tên dịch vụ Concat Hub và ghi công tác giả gốc.
      Bài thử trên Windows kiểm: cài đè chỉ còn một app tên HBHStudio, không còn lối tắt cũ
      Cho xem biểu tượng trước khi đưa vào. Giữ nguyên thư mục dữ liệu và mã cài đặt, thử cài đè bản 29: không thành hai app, khóa và dự án còn nguyên
- [x] (Bản 30, người dùng đã chốt) Mục API chỉ còn hai ô, ô nào cũng dán được nhiều khóa: (khóa chính hãng OpenAI và Claude chưa thử với khóa thật)
      (1) **Khóa API chính hãng**: dán là dùng, app nhìn dạng khóa mà biết Gemini, OpenAI hay Claude, tự điền địa chỉ và model; không chắc thì hỏi một câu, không đoán bừa.
      Khóa Gemini miễn phí và trả tiền trông giống nhau: mặc định coi là miễn phí, có nút tích "khóa trả tiền" ở từng khóa.
      (2) **Khóa trung gian**: dán khóa kèm địa chỉ shop. Khóa đang có phải tự chuyển sang ô mới, không bắt dán lại.
      Mỗi khóa một dòng: ô tích dùng hay không, của ai, bốn chữ cuối, miễn phí hay trả tiền, model đang dùng, còn dùng được hay không, nút xóa.
      Gọn lại mà KHÔNG bớt tính năng (người dùng dặn): ô tích ở từng khóa thay cho ba ô tích theo loại; giữ Tự động, Tiết kiệm, Tốt nhất; giữ model việc thường và
      việc khó, Thử khóa, danh sách model của shop, đề 30 câu, trần token mỗi tuần, Dùng thử và Quay về. Phần ít đụng tới nằm trong "Nâng cao" gập lại, riêng gợi ý cần
      bấm thì vẫn hiện ở đầu trang. Thứ tự giữa các loại do ba chế độ quyết; cùng loại thì từ trên xuống. Lựa chọn đang có phải được giữ khi lên bản mới.
      Dán khóa vào ô chính hãng thì hỏi "Đây là khóa ..., đúng không?" trước khi gửi đi: khóa shop cũng hay bắt đầu bằng `sk-`.
      Mỗi khóa mang địa chỉ và model riêng, để dùng hai nơi cùng lúc và nơi này hỏng thì sang nơi kia. Không đem khóa đi hỏi lần lượt nhiều nơi để dò: khóa `sk-` chỉ
      được gửi tới địa chỉ người dùng đã chọn. Thử thật với OpenAI và Claude chính hãng trước khi nói là dùng được
- [x] So cảnh trùng giữa hai video khác nhau bằng SigLIP: cần đo ngưỡng trên ảnh thật trước

- [ ] (Để sau) Ghi sổ từ cảnh đã soát: khóa shop không xem cả video nên sổ luôn trống. Ghi từ lời tả của bước soát; cảnh lấy lại từ sổ vẫn soát như thường
- [x] (29) Cảnh của lượt sau nằm cùng một hàng với lượt trước: mỗi lượt bấm Tự tìm và cắt đang tạo một hàng mới (`Laying.lane` bắt đầu là `None`), nên bài làm
      hai lượt bị xé thành hai hàng xen kẽ. Cần: tìm lại hàng cũ, kể cả khi mở lại dự án (`laid_on` chỉ nhớ khi app đang mở); chỗ trống thì đặt vào đó;
      chỗ đã có cảnh (đổi cảnh khác) mới đặt lên hàng trên, không xóa cảnh người dùng đã sửa. Thử: hai lượt, mở lại rồi làm tiếp, đổi một cảnh, Hoàn tác
- [x] (29) Dòng tiến độ đứng một số lâu làm người dùng tưởng app treo (bài đo bản 28: im 91 giây đầu chặng `Akin`). Ghi rõ hơn: đang tìm kênh thứ mấy,
      đã bao nhiêu giây, và "22/36 đoạn" khác "26/26 cảnh" ở chỗ nào
- [x] (29) (Chốt 29/12) Hạn giờ cho mỗi lô: quá hạn thì cất các đoạn khó xuống cuối, làm đoạn khác trước, cuối bài quay lại. Không bỏ hẳn đoạn nào.
      Thêm model chạy song song không giúp nhiều vì phần lớn thời gian là tìm YouTube và ảnh; có thể cho luồng rảnh tìm ảnh trong lúc luồng kia tìm video
- [x] (29) (Chốt 29/12) Đoạn đã tìm hai lượt không ra: gom lại hỏi model việc khó một câu, nghĩ cách khác để kể đoạn đó và từ khóa mới. Hiện `reword`
      dùng model việc thường. Đo: bao nhiêu đoạn được cứu so với token tốn thêm
- [x] (29) Nút "Gộp về một hàng" cho dự án cũ đã bị xé; hai cảnh chồng giờ nhau thì để nguyên
- [ ] (Để sau: bản 28 chỉ 2 đoạn ra thẻ ở cuối, một đoạn là do lỗi chấm lại) Kéo một cảnh dài qua đoạn sau khi cùng ý và hợp cả hai (`APART` 4 giây đang cấm). Tính là một lần dùng video
- [ ] Hết chỗ cho chữ thì kéo dài cảnh bên cạnh thay vì vẽ thẻ ở bước cuối: bản 28 thà vượt trần còn hơn để trống
- [ ] Nhìn lại cả bài ở cuối: ba hình tĩnh liền nhau; có cảnh tốt hơn mới thay
- [ ] Chữa chấm nhầm theo cảnh sai thật, trong đó có lễ mở đại sứ quán cho câu nói về Washington (đoạn 13 bài đo bản 27)
- [x] (29) Trang báo mở đầu bằng mảng quảng cáo trống màu xám (đoạn 6, 15, 16), và một bài báo hiện ba lần khi có cảnh từ lượt trước
- [x] (29) Hai cảnh đúng như nhau thì lấy nguồn nét hơn 720p (đoạn 13)
- [ ] Dải mờ ở mép phải còn nhìn thấy (đoạn 31)

**Nhanh hơn**: đo từ nhật ký bài thật bản 27 (20 phút, 25 đoạn). Chờ lệnh tìm YouTube và tìm ảnh cộng lại khoảng 7,7 phút, xếp hàng nối nhau:

| Việc | Chặng `Same` | Chặng `Akin` | Chặng `Kind` và cuối |
|---|---|---|---|
| Tìm video (chưa mở trang nào) | 64 và 21 giây | 81 giây | 49 giây |
| Tìm ảnh, hỏi từng từ khóa một | 118 và 25 giây | 76 giây | 30 giây |
| Mở trang video (6,5 giây mỗi trang, 5 trang một lúc) | 44 giây | bị chặn | bị chặn |
| Tải, cắt, soát | 90 giây | | |

Làm theo thứ tự này, đo lại sau mỗi việc:

- [x] (29) 1. Ghi giây từng bước trong `lot()`: tìm từng kênh, tìm chung, đọc trang, tìm ảnh theo từng nguồn, AI chọn, tải, cắt, soát
- [x] (29) 1b. Đếm số lệnh `yt-dlp` theo loại (tìm chung, tìm kênh, mở trang) và ghi số đó lúc YouTube chặn lần đầu. Có số của vài bài mới đặt trần
- [x] (29) 2. Tìm ảnh chạy nền ngay từ đầu lô, cùng lúc với tìm và mở video. Trong một lô, các từ khóa và các nguồn hỏi song song
- [x] (29) 3. GDELT đi riêng một hàng: có trước lúc hỏi AI thì dùng, chưa có thì thôi, không ai đứng chờ. Không đặt hạn 5 giây: nguồn này bắt cách nhau 5,6 giây nên hạn đó gần như tắt hẳn nó
- [x] (29) 4. Bộ nhớ từ khóa ảnh (`Asker::pictured`) đã có và dùng chung, nhưng khóa ghép cả từ tiếng Anh: cùng câu tiếng Việt, khác chữ tiếng Anh thì vẫn hỏi lại. Nhớ riêng từng nguồn theo đúng chữ gửi cho nguồn đó; gộp các đoạn cùng câu tiếng Việt
- [x] (29) 5. Xếp video vào bảng hình trước, ảnh sau. `choose()` đang xếp ảnh trước, trần 14 bảng (`SHEETS`), nên lô nhiều ảnh có thể đẩy video đã đọc ra ngoài, AI không được nhìn
- [x] (29) 6. Quét kênh ưa thích ít hơn mà không bỏ: `videos()` quét hết kênh, 4 kênh một lượt, cho từng cách viết của từng chủ đề. Chỉ quét bằng một cách viết; tìm chung YouTube cùng lúc chứ không chờ; kênh hai lần không có gì đúng chuyện thì thôi hỏi trong lượt đó. Bật "Chỉ lấy trong kênh ưa thích" thì giữ như cũ
- [ ] 7. Có số của việc 6 rồi mới xét tìm nhiều chủ đề một lúc. Còn quét nhiều kênh thì không tăng
- [x] (29) 8. Video đã một lần không chép nguyên được thì các cảnh sau đọc thẳng luồng gốc luôn (bản 27: 6 lần ở 2 video, tổng khoảng 13 giây)
- [ ] (Để sau: chỉ đỡ vài giây mỗi bài) 9. Giữ mẩu video vừa tải tới khi cảnh được duyệt, để cắt lại vì logo hay dải chữ khỏi tải lại (bản 27: chắc chắn 2 lần)
- [ ] 10. Mở ít trang hơn (`Topic::most` 3 đến 5): chỉ làm khi có số

Bớt cảnh cắt xong lại bỏ (bản 27: gần hết là sai lần, sai ý, sai việc; không cảnh nào bị bỏ vì chữ chìm hay hình dọc):

- [x] 11. (Đã có sẵn: bước chọn đã hỏi đúng lần, có tên và ngày đăng) Hỏi "có đúng lần này không" ngay ở bước chọn khung, kèm ngày đăng và tên video, thay vì cắt xong mới hỏi
- [x] (29) 12. Video bị hai đoạn cùng sự kiện báo sai lần thì thôi dùng cho cả sự kiện đó (bản 28 mới bỏ theo từng đoạn). Một đoạn báo thì chưa đủ: AI có lúc chấm nhầm
- [x] (29) 13. Lượt tìm trang báo thứ hai (`papered(…, false)`) đang chạy trước `Same`. Đoạn kể sự kiện thì để video trước, báo sau; đoạn số liệu, chính sách vẫn báo trước

Đã xét, không làm:

- Hỏi kho cảnh dư trước khi tìm mới (gợi ý "ProjectPool"): bản 28 mượn 3 cảnh thì 2 cảnh hỏng. Mượn sớm hơn là thêm cảnh sai
- Cứ hình khác tên video là loại: đoạn 26 bản 28 là ông Díaz-Canel phát biểu, rất đúng, trong video tên "Trump tuyên bố…". Tin tức nào cũng ghép
  nhiều cảnh. Chỉ coi là điều ngờ, để model mạnh quyết
- Đọc ít video đi: 32 phút của bản 28 mất ở lúc tìm, không ở lúc đọc; ít ứng viên thì phải tìm thêm vòng
- Đặt trần cứng 25-35 video mỗi bài: đọc video là việc của máy, chỉ tấm được chọn gửi mới tốn token; trần cứng làm đoạn khó thiếu cảnh
- Lọc cảnh tối, đen trắng bằng điểm ảnh để giảm token: nhật ký bản 28 không có cảnh nào bị loại vì tối; lý do loại nhiều nhất là sai ý, điểm ảnh không biết được
- Bỏ lời tả của AI ở cảnh đạt: phần viết chỉ khoảng 7 % token, mà viết ra điều mắt thấy trước rồi mới chấm giúp chấm đúng hơn
- Tạo ảnh bằng AI cho đoạn không tìm ra hình: người dùng quyết không làm, vì một ảnh tốn gần 3/4 token của cả bài và dễ thành hình giả của chuyện thật
- Lấy video của kênh ưa thích qua RSS thay `yt-dlp`: RSS chỉ có khoảng 15 video mới nhất, không tìm theo chữ được
- Tải bản nhẹ để duyệt rồi mới tải 1080p: app đã duyệt bằng ảnh nhỏ của video và chỉ tải mẩu vài giây; thêm lượt nữa thì cảnh đạt phải tải hai lần
- Một đoạn loại là cấm video cho cả bài: AI có lúc chấm nhầm, đoạn khác mất cảnh đúng

- Trần cứng 40 đến 50 lệnh `yt-dlp` cả bài: riêng bước tìm video cùng chuyện đã được tới 40 lượt tìm kênh (`ASKED`), và chưa có số nào nói mức đó là an toàn
- Phim kho đứng trước ảnh thật cho mọi đoạn: lỗi cũ "quá nhiều Pixabay", SỰ KIỆN không lấy phim kho
- Bắt mọi cảnh đầu bài qua model mạnh: đoạn 1 bản 27 đã được model mạnh soát hai lần mà vẫn cho qua chữ chìm. Cái chữa được là hỏi riêng từng lỗi, bản 28 đã có
- Cho AI xem video trước, đoạn nào thiếu mới tìm ảnh: thêm một câu hỏi khoảng 20 giây mỗi lô rồi vẫn phải chờ ảnh. Từng gặp lỗi "ảnh gần như không dùng" vì chỉ tìm ảnh khi đã thiếu. Việc 2 và 5 được cả hai mặt
- Bỏ hẳn quét kênh ưa thích sau bước tìm video cùng chuyện: bước đó tìm theo tên câu chuyện, không theo từng cảnh, nên mất cảnh từ kênh người dùng đã chọn

- [ ] App đứng 21 giây khi mở hộp chọn thư mục: mã đã mở hộp ở luồng riêng, chưa tìm ra vì sao đứng; cần nhật ký lúc bị

## Bản 32

- [x] (32) Bỏ hẳn tấm chữ nền trắng bôi vàng; người dùng dặn không bao giờ dùng lại. Ba kiểu mới đã duyệt mẫu: chữ trắng trên ảnh thật; ảnh bên trái, danh sách bên phải; con số
      hay mốc thời gian thật lớn. Không có ảnh thì nền xanh đậm
- [x] (32) Không có tấm chữ ở 45 giây đầu, chỉ còn khi mọi cách khác đều hết (nhật ký ghi rõ). Câu dài 12 đến 24 giây: trang báo nửa đầu, ảnh nửa sau. Trước khi dùng chữ thì tìm báo lại
- [x] (32) Câu có tên người mà không có hình đúng dịp thì lấy ảnh người đó, dịp nào cũng được, vẫn phải đúng người
- [x] (32) Câu gọi bằng chức danh thì tra ra tên người; hình ngược ý câu, vật cùng tên mà khác công dụng thì loại (sửa ở câu hỏi cho AI)
- [x] (32) Tấm chữ được soát lại với lời đọc trước khi vẽ, sai nghĩa thì dùng nguyên văn lời đọc
- [x] (32) Nguồn ảnh báo bận thì hỏi lại một lần ở cuối bài, trước tấm chữ
- [x] (32) Đầu hay cuối cảnh dính cú máy khác (logo, chuyển cảnh) thì dời cảnh 0,9 giây; ảnh đứng cắt phần dưới nhiều hơn để khỏi mất đỉnh đầu
- [x] (32) Tích model xong nhóm vẫn mở, tích liền được nhiều con
- [x] (32) Nút X: đang mở dự án thì lưu rồi về trang chủ, ở trang chủ mới tắt app; đang tìm cảnh thì hỏi trước. Alt+F4 và thanh tác vụ như cũ
- [x] (32) Không gạch chéo đỏ lên hình có lãnh đạo hay cờ Việt Nam
- [x] (32) Thi bằng cảnh của dự án: hỏi đúng ý đã dùng để chọn cảnh, nhật ký ghi AI thấy gì; con không xem được ảnh ghi "Không thi"
- Sáu ý từ bài phân tích của ChatGPT, người dùng dặn gộp hết vào bản 32, không bỏ ý nào:
  - [x] (32) 1. Khóa điều bắt buộc của từng đoạn (`Must`): đạo diễn AI soát người, nước rồi giữ nguyên qua mọi vòng; vòng sau chỉ đổi cách tìm. Câu không nêu tên ai mới được minh họa
  - [x] (32) 2. Thiếu chủ thể bắt buộc thì loại, dù chấm 95 điểm; còn ngờ mà không ai soát lại thì để dành, chỉ dùng khi hết cách
  - [x] (32) 3. Model việc khó soát điều bắt buộc của cả bài, soát lại mọi cảnh có tên người, nơi mà model thường đã cho qua (tối đa 45), và duyệt cả bài
  - [x] (32) 4. Cảnh đã cắt được dò điểm chuyển cảnh trên máy: dời tới khúc liền mạch dài nhất, và mỗi cú máy đều có khung cho AI xem
  - [x] (32) 5. Chọn xong hết mới đặt; trước đó duyệt cả bài một lượt, đổi tối đa 6 cảnh sang hình dự phòng, hình đổi vào cũng phải qua soát
  - [x] (32) 6. Bài thử chặn tấm chữ quá 10 %; bài kho giả ghi rõ KHÔNG ĐO. App ghi `bao-cao-chon-canh.txt` cạnh dự án: từng đoạn dùng hình gì, vì sao, đoạn nào nên xem lại
  - [x] (32) Nhật ký ghi token từng chặng. Nhớ video đã xem và dùng chung cảnh giữa các đoạn: đã có từ trước
  - [ ] Thử năm chủ đề (thời sự, lịch sử, kinh tế, khoa học, đời sống): phải chạy với AI và YouTube thật của người dùng
- [x] (33) Tách kịch bản và ghi mỗi đoạn cần thấy gì bằng model việc khó (`read_in_parts`)
- [x] (33) Dán cả danh sách kênh cần tránh, mỗi dòng một kênh
- [x] (33) Màn hình nói rõ đủ cảnh và duyệt cả bài rồi mới xếp xuống dòng thời gian
- Xếp tạm từng cảnh ngay khi chọn xong: chuyển sang bản 35, mục C
- [x] (33) Chọn "Tốt nhất" thì app tự tích khóa Gemini miễn phí làm dự phòng, khóa trả tiền dùng trước (`Preferences::reserve`); người dùng bỏ tích thì giữ nguyên
- [ ] (Chưa làm) Khung cắt của VIDEO còn có thể mất đỉnh đầu; mở đầu bằng một ảnh tối đứng lâu; một chuyện hiện lại hai lần bằng hai video gần giống. Xem ở bài thật bản 32
- [ ] (Đề xuất, chờ người dùng chốt) Cảnh model việc thường loại mà còn lưỡng lự thì cho model việc khó xem lại: `checked` nay chỉ xem lại cảnh được cho qua. Kết quả thi: kimi loại
      nhầm 5 trong 10 cảnh đúng, gpt-6-sol 2. Đo trên bài thật trước, vì tốn thêm token

## Thử thuật toán không cần cài app (người dùng chốt 02/01/2027)

Mục tiêu trên 70 % dùng ngay, cả số đoạn lẫn số giây; chính xác, nhanh, ít token. Cách làm và cách đọc số: [DOC.md](../scripts/thu-thuat-toan/DOC.md).

- [x] Hàm chia cảnh tách riêng (`auto/dealing.rs`), app và bộ thử dùng chung. Cách chọn của app không đổi.
- [x] App ghi mọi ứng viên, kể cả cái bị loại và lý do (`auto/record.rs`, thư mục `ban-ghi`).
- [x] So nhiều cách một lệnh, tính cả số đoạn và số giây; trang chấm giấu tên; nhãn dùng lại.
- [ ] **Có bản ghi thật đầu tiên**: cần một lần chạy bài thật bằng bản có phần ghi. Chưa có thì mọi số dưới đây chỉ để định hướng.
- [ ] Giữ riêng một bài chưa từng xem để đo lần cuối.
- [ ] Ảnh đầu, giữa, cuối của từng cảnh cắt: nay chỉ ghi tên tệp cắt, ảnh vẫn theo ô "giữ hình đã soát".
- [ ] Cách `chung-ky` (chọn cho cả bài, hai đoạn biết nhường nhau, cho nối liền, số lượt mỗi video theo độ dài bài) đưa vào app sau khi hơn trên bản ghi thật.

Thấy được khi thử (bài gieo và 4 bài dựng tay, **không phải điểm của app**). Chênh so với app, điểm phần trăm, đoạn / giây:

| Thay đổi | 4 bài dựng tay: giây dùng ngay (trần 56 %) | Gieo dễ | Gieo vừa | Gieo khó như bản 42, AI chỉ xem ảnh | Kết luận |
|---|---|---|---|---|---|
| Như app | 45,3 % | mốc | mốc | mốc | |
| Hai khúc của một video được nối liền, bỏ chừa 4 giây | 48,3 % | +2,6 / +2,7 | +1,7 / +1,4 | ngang | Giữ |
| Thêm: bài dài thì một video được dùng nhiều lượt hơn | 51,2 % | +5,5 / +5,4 | +3,1 / +2,8 | ngang | Giữ |
| Một khúc dài tới 40 giây | 46,8 % | -0,8 / -4,0 | -0,3 / -3,7 | ngang | Bỏ |
| Chọn chung cả bài, biết nhường nhau (`chung`) | 52,0 % | +8,8 / +5,6 | +4,8 / +0,8 | ngang | Thua `chung-ky` |
| Như trên, và coi trọng điểm cao hơn (`chung-ky`) | 52,0 % | +11,1 / +8,0 | +6,7 / +2,3 | +3,2 / 0, cắt ít hơn 13 % | Tốt nhất, chờ bản ghi thật |
| Bộ chọn GPT 45 | 42,7 % | +0,6 / -3,1 | -7,1 / -10,0 | -12,6 / -12,1 | Không lấy |

**Riêng cách chia cảnh không đưa bản 42 lên 70 % được**: ở mức khó, số giây không tăng. Phải có nhiều ứng viên đúng hơn và AI soát đúng hơn, rồi mới tới cách chia.
Ở bản 42 thật, tấm chữ làm hỏng 31 % thời lượng, hình lệch ý 16 %, chỗ trống 2 %: bản 44 đã nhắm vào tấm chữ, chưa đo.

## Lỗi chưa sửa xong

- [ ] `Can't write packet with unknown timestamp` khi chép nguyên cảnh YouTube (bản 27: 6 lần). App có đường dự phòng nên cảnh vẫn ra, chỉ chậm hơn. `+igndts`
      có thể làm sai thứ tự hình, phải thử trên video bị lỗi thật
- [ ] "Nothing was written into output file" (bản 18: 4 cảnh), chưa gặp lại
- [ ] Nguồn ảnh báo hay bận (bản 27: 4 lần)
- [ ] Ảnh Pixabay chỉ rộng 1280, hơi mờ ở 1080p
- [ ] Wikimedia có lần trả 0 kết quả, chưa rõ vì sao

## Bản 44 (người dùng chốt 02/01/2027: bỏ bản 43, đi tiếp cách "tích" của bản 42)

- [x] (44, chờ đo) Nước khách trong sự kiện; người phát biểu khác ngày; cùng người trở lại sau 3 đoạn; video thay chữ đứng liền nhau; nền chữ rõ; không ngắt giữa từ
- [x] (44, chờ đo) Nền chữ không bao giờ quay về nền mờ khi bài còn cảnh rõ; tấm con số thôi làm nhòe ảnh (người dùng nhắc lại 02/01/2027)
- [ ] Người dùng chạy bài Cuba và bài DFEE có tích, chấm như lần trước. Hơn ở cả hai bài thì mới bàn việc tích sẵn
- [ ] Lượt "duyệt cả bài" phải xem hình, không chỉ đọc tên video
- [ ] Trang báo mở bài đứng 16,5 giây (Cuba có tích): cho động hoặc cắt ngắn

## Bản 43 (người dùng dặn nhớ làm, sau khi đo bản 42)

Đề bài đầy đủ: [BAN-43-THUAT-TOAN.md](BAN-43-THUAT-TOAN.md). Đọc hết trước khi viết mã, thử từng nấc đã ghi trong đó.
**02/01/2027: người dùng bảo bỏ bản 43.** Nút của nấc 1 đã gỡ ở bản 44. Các việc dưới đây chỉ làm khi người dùng bảo lại.

- [x] (43, đã gỡ ở bản 44) Nấc 1: chia chuyện, xếp loại từng câu, viết sẵn các bậc, in ra bảng. Chưa đụng tới cách chọn hình
- [ ] Nấc 2: chỉ làm khi bảng của nấc 1 đã được người dùng đồng ý
- [ ] Lỗi tấm chữ của bản 42: nền mờ dùng chung, chữ cụt đầu, ngắt giữa từ, lặp, chép lời đọc (ghi ở LOI-DA-GAP.md)
- [ ] Chọn hình theo câu chuyện: tìm video xương sống, lập kho cảnh một lần, rồi chia cảnh cho lời đọc
- [ ] Câu cốt lõi phải đúng người, đúng việc; câu tự do chỉ cần hợp ý, đúng nước. Không chắc thì là cốt lõi
- [ ] Bậc thay thế viết sẵn trước khi tìm; nới ngày trước, không nới người, nước, sự kiện
- [ ] Hộp trích dẫn đè lên người đang nói, thay tấm chữ đứng riêng
- [ ] Video ghép nhiều cảnh thì cắt một cảnh bên trong; video bị loại nhiều lần vì cùng lý do thì thôi thử lại (A3, chuyển từ bản 42)
- [ ] Ghi lại cảnh người dùng tự thay để app học dần

## Để sau, chưa hẹn bản

- [ ] Lời đọc nói số khác số trên báo thì báo cho người dùng
- [ ] Chấm tay một bài thật làm bộ chuẩn; thử 5 kịch bản khác lĩnh vực
- [ ] Kho hình dùng chung cho các đoạn cùng chuyện
- [ ] Vừa nghe giọng đọc vừa tìm cảnh

## Chỉ làm khi chủ app bảo

- [ ] Công tắc bật tắt cập nhật (biểu tượng đã đổi ở bản 30, đổi tên app ở bản 31)
- [ ] Bản đồ 2D có đủ Hoàng Sa, Trường Sa: phải duyệt mẫu trước
- [ ] Brave, Serper: tốn phí

## Đã xét và không làm

Lập mục lục cả video bằng ảnh xem trước; lọc tên video bằng đếm chữ; bắt xen kẽ video và báo ở mở đầu; bỏ một video cho cả bài chỉ vì sai lần ở một đoạn (đoạn khác
có thể đang kể chuyện cũ); chặn theo cỡ tệp dọc (người dùng vẫn cắt Shorts bằng tay được); hạ `SHEETS`; ép `response_format`; `Arc` thay `Box::leak`; dừng ngay ở đường
đầu tiên báo sai khóa. Lý do từng cái ở `LOI-DA-GAP.md`.
