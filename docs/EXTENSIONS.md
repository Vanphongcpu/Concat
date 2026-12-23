# Viết tiện ích cho Concat

Tiện ích là một file chữ, đuôi `.concatx`. Trong Concat: thẻ **Tiện ích** >
**Thêm tiện ích**, chọn file là dùng được ngay. File được chép vào thư mục
`extensions` cạnh file cài đặt nên còn nguyên khi cập nhật Concat hoặc khôi
phục cài đặt.

Mẫu để làm theo:
[`auto-transitions.concatx`](../src/crates/concat-ext/extensions/auto-transitions.concatx).

## Phần đầu file

```
// @id      ten-tien-ich        chữ thường không dấu, số, gạch ngang. File trùng id sẽ thay file cũ
// @name    Tên hiện trong app
// @version 1.0
// @about   Một câu nói nó làm gì.
// @ask     giay | number | Dài bao nhiêu giây | 0.5 | 0.1..3
// @ask     bat  | switch | Bật mục này | on
// @ask     cho  | choice | Ở đâu | all | all = Tất cả; selected = Đang chọn
// @ask     kieu | transition | Kiểu chuyển cảnh | concat.dissolve
```

Mỗi dòng `@ask` là một ô hỏi hiện trên thẻ: `tên | loại | chữ hiện | giá trị
ban đầu | khoảng hoặc danh sách`. App nhớ câu trả lời lần trước.

## Phần mã

Viết bằng [Rhai](https://rhai.rs/book), cú pháp gần giống JavaScript. Ngoài
bản thân ngôn ngữ, có các hàm:

| Hàm | Trả về |
|---|---|
| `answer("giay")` | câu trả lời của ô hỏi. Loại `transition` có thể là `"*"`: mỗi lần một kiểu |
| `clips()` | các đoạn trên dòng thời gian đang mở, từ làn dưới lên, theo thứ tự thời gian: `id`, `kind`, `track`, `start`, `end`, `duration`, `name`, `selected`, `cutIn`, và `media` hoặc `text` nếu có. `kind` là `video`, `image`, `audio`, `text`, `shape`, `layer`, `soundLayer`, `transition` hoặc `other` |
| `tracks()` | các làn, dưới cùng trước: `id`, `index`, `visible`, `muted`, `captions`, `locked` |
| `transitions()` | các kiểu chuyển cảnh: `id`, `name` |
| `playhead()`, `frame()` | vị trí đầu phát, độ dài một khung hình (giây) |
| `edit(#{op: "...", ...})` | sửa dự án, trả về id của thứ vừa tạo nếu có |
| `say("...")` | lời báo khi chạy xong |
| `throw "..."` | dừng và báo lý do, dự án giữ nguyên |

`edit` nhận đúng bộ lệnh của Concat API, danh sách ở `enum Command` trong
[`wire.rs`](../src/crates/concat-api/src/wire.rs), tên viết kiểu
`addTransitionClip`, `splitClips`, `trimClip`, `updateClip`. Thời gian tính
bằng giây.

## Giới hạn

- Chạy trên một bản sao của dự án. Chạy xong mới đưa vào dự án thật, gộp thành
  một bước hoàn tác. Lỗi giữa chừng thì dự án không đổi gì.
- Không có đường đọc file, lên mạng hay mở chương trình khác. Các lệnh kéo file
  từ máy vào dự án (`addMedia`, `addFont`, `replaceClipMedia`...) bị từ chối.
  File ghi `@needs` để đòi thêm quyền sẽ không được nhận.
- Tối đa 20 giây mỗi lần chạy và 20.000 lệnh sửa.
