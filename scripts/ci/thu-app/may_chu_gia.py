# SPDX-License-Identifier: AGPL-3.0-or-later
"""Stand-ins for YouTube's files and for Gemini, on this machine only.

A runner asks neither the real one: YouTube turns data centres away, and a
key to Gemini has no business here. What is tested is all the rest: search,
reading, choosing, cutting with the shipped FFmpeg, and laying.
"""
import base64
import http.server
import json
import os
import pathlib
import re
import threading
import time
import urllib.parse


def files(folder, port):
    """Serves `folder`, a range at a time where one is asked for."""

    class Files(http.server.BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def do_GET(self):
            if self.path.startswith("/api/v2/doc/doc"):
                self.papers()
                return
            if self.path.startswith(("/w/api.php", "/search?", "/v1/images/")):
                self.libraries()
                return
            if self.path.startswith("/api/"):
                self.pixabay()
                return
            if self.path.startswith(("/tim-kiem/", "/bai-dan-tri")):
                self.home_paper()
                return
            path = os.path.join(folder, os.path.basename(self.path))
            if not os.path.isfile(path):
                self.send_response(404)
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            size = os.path.getsize(path)
            asked = re.match(r"bytes=(\d+)-(\d*)", self.headers.get("Range") or "")
            first = int(asked[1]) if asked else 0
            last = min(int(asked[2]) if asked and asked[2] else size - 1, size - 1)
            self.send_response(206 if asked else 200)
            if asked:
                self.send_header("Content-Range", f"bytes {first}-{last}/{size}")
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Content-Length", str(max(0, last - first + 1)))
            self.end_headers()
            with open(path, "rb") as file:
                file.seek(first)
                left = last - first + 1
                while left > 0:
                    data = file.read(min(1 << 16, left))
                    if not data:
                        return
                    try:
                        self.wfile.write(data)
                    except OSError:
                        return
                    left -= len(data)

        def papers(self):
            """The papers' photographs, as GDELT lists them."""
            at = f"http://127.0.0.1:{port}"
            names = [
                ("anh1.jpg", "Bộ trưởng Quốc phòng Nhật Bản tới Hà Nội"),
                ("anh2.jpg", "Nhật Bản và Việt Nam hội đàm"),
                ("anh4.jpg", "Lãnh đạo Nhật Bản và Việt Nam bắt tay"),
                ("anh5.jpg", "Hội nghị thương mại Việt Nam Nhật Bản"),
                ("anh3.jpg", "Ảnh bé tí"),
                ("khong-co.jpg", "Ảnh đã gỡ"),
            ]
            found = [
                {"url": f"{at}/bai{n}", "title": title, "socialimage": f"{at}/{name}", "domain": "bao-thu.vn",
                 "seendate": "20261104T000000Z", "language": "Vietnamese"}
                for n, (name, title) in enumerate(names)
            ]
            data = json.dumps({"articles": found}).encode()
            self.send_response(200)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def libraries(self):
            """What anybody may use: photographs as Commons lists them, others
            first for other words; the other libraries have nothing."""
            at = f"http://127.0.0.1:{port}"
            asked = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query)
            words = asked.get("gsrsearch", [""])[0]
            pages = []
            if words.endswith("filetype:bitmap") and asked["gsroffset"][0] == "0":
                shift = sum(words.encode()) % FREE
                pages = [
                    {"pageid": 900 + n, "title": f"File:Nhật Bản và Việt Nam, ảnh kho {n}.jpg", "index": (n + shift) % FREE + 1,
                     "videoinfo": [{"width": 3000, "height": 2000, "url": f"{at}/kho{n}.jpg", "thumburl": f"{at}/kho{n}.jpg", "descriptionurl": f"{at}/trang-kho{n}",
                                    "extmetadata": {"LicenseShortName": {"value": "CC0"}, "Artist": {"value": "nguoi-chup"}}, "derivatives": []}]}
                    for n in range(FREE)
                ]
            data = json.dumps({"query": {"pages": pages}, "collection": {"items": []}, "results": []}).encode()
            self.send_response(200)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def home_paper(self):
            """A Vietnamese paper: what its search finds, and a piece of it."""
            at = f"http://127.0.0.1:{port}"
            asked = urllib.parse.unquote(self.path.rsplit("/", 1)[-1]).removesuffix(".htm")
            with open(os.path.join(folder, "..", "bao.log"), "a", encoding="utf-8") as file:
                file.write(f"{self.path.split('/')[1]} {asked}\n")
            if self.path.startswith("/tim-kiem/"):
                page = f'<article class="article-item"><a href="/bai-dan-tri-1.htm"><img alt="{asked} ở Việt Nam và Nhật Bản" data-src="x"></a></article>'
            else:
                page = (
                    f'<html><head><meta property="og:image" content="{at}/anh2.jpg"></head><body><figure class="image">'
                    f'<img src="data:image/svg+xml,x" data-original="{at}/anh1.jpg"><figcaption><p>Hai đoàn Nhật Bản, Việt Nam</p></figcaption>'
                    "</figure><h1>Kim ngạch Việt Nam Nhật Bản lập kỷ lục</h1><time datetime=\"2026-12-20 08:00\">20/12/2026</time>"
                    "<p>Theo ngành hải quan, tính đến giữa tháng mười hai, kim ngạch thương mại giữa hai nước đạt 46 tỷ USD, cao nhất từ trước tới nay.</p>"
                    "<p>Hai bên đặt mục tiêu tiếp tục mở rộng thương mại, đầu tư và hợp tác công nghiệp trong những năm tới.</p>"
                    "</body></html>"
                )
            data = page.encode()
            self.send_response(200)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def pixabay(self):
            """Films by a word, as Pixabay lists them; no photographs. The
            first is shorter than what is said over it."""
            at = f"http://127.0.0.1:{port}"
            asked = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query)["q"][0]
            with open(os.path.join(folder, "..", "pixabay.log"), "a", encoding="utf-8") as file:
                file.write(f"{'phim' if '/videos/' in self.path else 'ảnh'} {asked}\n")
            first = sum(asked.encode()) * 10
            films = [("ngan.mp4", 5), ("dai.mp4", 30)] if "/videos/" in self.path else []
            hits = [
                {"id": first + n, "tags": f"{asked}, phim {n}", "user": "nguoi-quay", "pageURL": f"{at}/trang{n}", "duration": long,
                 "videos": {size: {"url": f"{at}/{name}", "width": 1920, "height": 1080, "thumbnail": f"{at}/to{n + 1}.jpg"}
                            for size in ("tiny", "small", "medium", "large")}}
                for n, (name, long) in enumerate(films)
            ]
            data = json.dumps({"totalHits": len(hits), "hits": hits}).encode()
            self.send_response(200)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, *_):
            pass

    return start(Files, port)


def gemini(port, log):
    """Answers as Gemini would, always the same."""
    asked = []
    lock = threading.Lock()

    def answer(question, parts):
        films = sum("fileData" in part for part in parts)
        sheets = sum("inlineData" in part for part in parts)
        needed = [int(n) for n in re.findall(r"^CẢNH CẦN (\d+): ", question, re.M)]
        # Those no film shows: one that a photograph says the same as, and one
        # that comes to words in the end.
        each = dict(re.findall(r"^CẢNH CẦN (\d+): (.*?)(?=^CẢNH CẦN |\Z)", question, re.M | re.S))
        filmed = [n for n in needed if not re.search(UNSEEN, each.get(str(n), ""))]
        posed = [n for n in needed if "chấm dứt" not in each.get(str(n), "") or "ĐỨNG THAY" in each[str(n)]]
        if "CÁC MẨU:" in question:
            # Each some sentences long; of any of its kind every third, and the
            # rest by thirds of three events. The first time the end is left out.
            pieces = re.findall(r"^\[(\d+)\] \(\d+s\) (.*)$", question.rsplit("CÁC MẨU:", 1)[1], re.M)
            blocks, begins, words = [], 1, 0
            for n, text in pieces:
                words += len(text.split())
                if text[-1] in ".!?" and words >= 12 or n == pieces[-1][0]:
                    blocks.append({"from": begins, "to": int(n), "subject": "hai đoàn", "keep": False, "claim": "that", "why": "sang việc khác"})
                    begins, words = int(n) + 1, 0
            for n, block in enumerate(blocks):
                kind = n % 3 == 0
                block.update(event=4 if kind else 1 + n * 3 // len(blocks), kind="binh_luan" if kind else "su_kien")
            if HOLES["left"] and len(blocks) > 1:
                HOLES["left"] -= 1
                blocks.pop()
            events = [("đoàn Nhật Bản thăm Việt Nam", "hien_truong"), ("ký kết hợp tác quốc phòng", "tin_tuc"),
                      ("nhà máy đóng tàu Nhật Bản", "tin_tuc"), ("cờ và phố Nhật Bản", "kho")]
            return "CUT", [{"blocks": blocks, "events": [
                {"id": n + 1, "name": name, "source": source, "vi": name, "en": "Japan Vietnam", "wide": "Japan Vietnam relations", "stock": "japan flag"}
                for n, (name, source) in enumerate(events)]}]
        if "CÁC CÂU CẦN XẾP LOẠI:" in question:
            # Every third is told to be free, whatever it speaks of: the app is
            # to find out which of those are not.
            listed = question.rsplit("CÁC CÂU CẦN XẾP LOẠI:", 1)[1]
            return "NEEDS", [
                {"n": int(n), "loai": "tu_do" if int(n) % 3 == 2 else "su_kien", "who": "", "land": "Nhật Bản", "event": "chuyến thăm",
                 "thing": "", "when": "", "giu_ngay": False, "vi_sao": "thử",
                 "bac": [{"kieu": "khong_khi" if int(n) % 3 == 2 else "dung", "see": "đoàn Nhật Bản thăm Việt Nam", "vi": "đoàn Nhật Bản", "en": "Japan delegation"}]}
                for n in re.findall(r"^\[(\d+)\] \(chuyện ", listed, re.M)
            ]
        if "CÁC KHỐI:" in question:
            return "TELL", [
                {"n": int(n), "A": "hai đoàn bắt tay", "B": "đoàn Nhật Bản ở dịp khác", "C": "cờ Nhật Bản", "who": "", "land": "",
                 "when": "", "never": "", "key": f"japan flag {n}"}
                for n in re.findall(r"^\[(\d+)\] \(kind ", question, re.M)
            ]
        if "TRỌN BÀI:" in question:
            # The first passage is given another picture, and a paper.
            idea = lambda what: {"see": f"đoàn Nhật Bản {what}", "vi": f"đoàn Nhật Bản {what}", "en": "Japan delegation Vietnam"}
            empty = {"ideas": [], "who": "", "nation": "", "common": False, "paper": "", "also": [], "looks": ""}
            return "DIRECT", [
                {**empty, "n": 0, "who": "quan hệ Việt Nam Nhật Bản", "also": ["Nhật Bản"], "looks": "quan hệ giữa hai nước"},
                {**empty, "n": 1, "ideas": [idea("xuống máy bay"), idea("bắt tay chủ nhà")], "nation": "Nhật Bản"},
            ]
        if "CẢ BÀI:" in question:
            names = ["đoàn Nhật Bản thăm Việt Nam", "ký kết hợp tác quốc phòng", "nhà máy đóng tàu Nhật Bản"]
            return "TOPICS", [
                {"name": n, "vi": n, "en": "Japan Vietnam", "who": "", "nation": "Nhật Bản, Việt Nam"}
                for n in names
            ]
        if "CÁC CẢNH:" in question:
            lines = re.findall(r"^\[(\d+)\] ", question, re.M)
            return "SCENES", [
                {"n": int(n), "topic": 1 + (int(n) - 1) * 3 // len(lines), "see": "hai đoàn bắt tay", "who": "",
                 "kind": "thing" if int(n) % 3 == 1 else "event", "key": f"japan flag {n}", "signs": ["tokyo street", "cargo ship"]}
                for n in lines
            ]
        if "CÁC ĐOẠN CẦN DỰNG:" in question:
            # One for a paper, one for a number; the others are for films.
            plans = []
            for n, said in re.findall(r"^\[(\d+)\] \(\d+ giây(?:, MỞ ĐẦU)?\) (.*)$", question, re.M):
                paper, number, over = "bốn mươi sáu" in said, "sáu mươi tỷ" in said, "chấm dứt" in said
                # Not of Vietnam: nothing of its is ever struck through.
                stand = {"see": "lãnh đạo hai nước bắt tay", "vi": "Nhật Bản Hoa Kỳ bắt tay", "en": "Japan United States handshake", "who": "", "nation": "", "cross": True}
                plans.append({"n": int(n), "paper": "kim ngạch Việt Nam Nhật Bản" if paper else "", "want": "46 tỷ USD", "first": paper,
                              "card": "said" if number else "none", "lead": "Cả hai bên đều muốn đưa thương mại lên", "main": "60 tỷ đô la", "tail": "trong vài năm tới",
                              "lines": [], "dates": [], "strong": number, **({"stand": stand} if over else {}),
                              **({"motion": {"kind": "beats", "beats": [{"lead": "Cả hai bên", "main": "đưa con số ấy lên"}, {"lead": "", "main": "trong vài năm tới"}]}}
                                 if number and "Đà Nẵng" in said else
                                 # Words with a photograph seen through them: not drawn any more, whoever asks for it.
                                 {"motion": {"kind": "place", "word": "TIỀN", "main": "đều muốn đưa con số ấy lên"}} if number else {})})
            return "PLAN", plans
        if "Tấm ảnh này màu gì" in question:
            return "COLOUR", [{"colour": "red" if sheets else "none"}]
        if "ĐOẠN ĐÃ XẾP 1 " in question:
            # The first that has another is given it, and one is to be looked at.
            spare = re.search(r"^ĐOẠN ĐÃ XẾP (\d+) (?:(?!^ĐOẠN).)*?dự phòng 1:", question, re.M | re.S)
            return "OVERALL", [{"n": int(spare[1]), "take": 1, "doubt": False, "why": "giống đoạn bên cạnh"}] if spare else []
        if "TẤM CHỮ 1:" in question:
            return "TRUE TO", [{"n": int(n), "true": True} for n in re.findall(r"^TẤM CHỮ (\d+): ", question, re.M)]
        if "ĐOẠN TÌM BÁO 1:" in question:
            return "HEADED", [{"n": int(n), "best": [1]} for n in re.findall(r"^ĐOẠN TÌM BÁO (\d+): ", question, re.M)]
        if "ĐOẠN CẦN BÁO 1:" in question:
            return "QUOTE", [{"n": 1, "piece": 1, "quote": "kim ngạch thương mại giữa hai nước đạt 46 tỷ USD", "fit": 95}]
        if "5 câu tìm" in question:
            return "TALE WORDS", [{"words": "Nhật Bản Việt Nam"}, {"words": "bộ trưởng Nhật"}]
        if "BÀI CỦA TÔI:" in question:
            return "TALES", [{"n": n, "news": n < 4} for n in (1, 2, 3, 4, 5)]
        if "CÁC ĐOẠN:" in question:
            # Two of them are told nowhere.
            told = dict(re.findall(r"^\[(\d+)\] (.*)$", question, re.M))
            count = len(told)
            tales = len(re.findall(r"^VIDEO \d+: ", question, re.M))
            return "MATCH", [
                {"n": n, "video": 1 + n % tales, "from": f"00:{10 + 6 * (n % 6):02d}", "to": f"00:{20 + 6 * (n % 6):02d}", "near": 85}
                for n in range(3, count + 1)
                if not re.search(UNSEEN, told.get(str(n), ""))
            ]
        if "KHÚC ĐÃ BIẾT:" in question:
            count = len(re.findall(r"^\d+\. .*video: ", question, re.M))
            return "RECALL", [
                {"n": n, "best": [{"piece": 1 + (n - 1) % count, "fit": 88, "right": True}]} for n in filmed
            ]
        if re.search(r"^NGUỒN 1:", question, re.M):
            most = re.findall(r"^NGUỒN (\d+):.*lấy tối đa (\d+)", question, re.M)
            return "FIT", [{"n": int(n), "best": list(range(1, 1 + min(int(m), 8)))} for n, m in most]
        if films:
            pieces = [
                {
                    "n": n,
                    "film": 1 + (n + k) % films,
                    "from": f"00:{1 + 6 * ((n + k) % 6):02d}",
                    "to": f"00:{23 + 6 * ((n + k) % 6):02d}",
                    "fit": 90 - 5 * k,
                    "right": True,
                    "nation": "Nhật Bản, Việt Nam",
                    "calm": n % 2 == 0,
                    "what": f"hai đoàn bắt tay, cảnh {n}",
                }
                # Nothing shows the last of them: a photograph has to.
                for n in (needed[:-1] if len(needed) > 1 else [])
                if n in filmed
                for k in range(2)
            ]
            # What was seen is told of all the same: it is what is known of
            # the video another time.
            pieces.append({"n": needed[-1], "film": 1, "from": "00:08", "to": "00:20", "fit": 20, "right": False,
                           "nation": "Nhật Bản", "calm": False, "what": "phòng họp trống"})
            return "WATCH", pieces
        if needed:
            stills = [n for n, part in enumerate(p for p in parts if "TẤM " in p.get("text", "")[:4]) if "kho ảnh" in part["text"]]
            free = [n for n, part in enumerate(p for p in parts if "TẤM " in p.get("text", "")[:4]) if "kho phim" in part["text"]]
            if free:
                return "SEEN FILMS", [
                    {
                        "n": n,
                        "best": [
                            {"as_seen": "cờ", "sheet": 1 + free[0], "frame": 1 + (2 * n + k) % 4, "fit": 90 - k, "right": True, "clean": True,
                             "nation": "Nhật Bản"}
                            for k in range(4)
                        ],
                    }
                    for n in filmed
                ]
            if stills:
                return "SEEN PHOTOS", [
                    {
                        "n": n,
                        "best": [
                            {"sheet": 1 + stills[0], "frame": 1 + (n + k) % 4, "fit": 92 - k, "right": True, "clean": True, "nation": "Nhật Bản, Việt Nam", "as_seen": "hai đoàn"}
                            for k in range(4)
                        ],
                    }
                    for n in posed
                ]
            return "SEEN", [
                {
                    "n": n,
                    "best": [
                        {"sheet": 1 + (n + k) % sheets, "frame": 2 + 3 * ((n + k) % 6), "fit": 88 - k, "right": True, "clean": True, "nation": "Nhật Bản", "as_seen": f"hai đoàn {n} {k}"}
                        for k in range(4)
                    ],
                }
                for n in filmed
            ]
        if question.startswith("ĐỀ CHỌN ẢNH"):
            return "CHOOSE", [
                {"n": int(n), "picture": next((at for words, at in RIGHT.items() if words in said), 0)}
                for n, said in re.findall(r"^CÂU (\d+): (.*)", question, re.M)
            ]
        if "duyệt lần cuối" in question:
            # One of them has a mark left on it: it is to be cut again.
            # And those cut from videos have somebody's words along their foot,
            # the first times: a head goes with them, but for the last time.
            told = [part["text"] for part in parts if part.get("text", "").startswith("CẢNH DUYỆT")]
            films = ["Lấy từ" in one for one in told] + [False] * sheets
            covered = [TITLED in str(part["inlineData"]) for part in parts if "inlineData" in part] + [False] * sheets
            left = WORDED["left"]
            # The number has no photograph of its own, and one is right under
            # the words: only what is offered by itself is told of a channel.
            seen = ["sáu mươi tỷ" in one and "(kênh" in one for one in told]
            if any(films):
                WORDED["left"] = max(0, left - 1)
            steps = lambda n: {"step": "B" if n % 2 and n < len(told) and "Mức B" in told[n] else "A", "misleads": False} if '"step"' in question else {}
            return "CHECK", [
                {**steps(n), "n": n + 1, "as_seen": "hai đoàn", "reads": "", "named": "", "thing": "yes", "deed": "none", "fit": 80, "ok": not (n < len(told) and (re.search(WRONG, told[n]) or n < len(seen) and seen[n] or covered[n])), "logo": "top-right" if n == 0 else "none",
                 "band": "bottom" if left and films[n] else "none", "size": 14 if left and films[n] else 0, "cuts": left > 1}
                for n in range(sheets)
            ]
        if "CẢNH TÌM LẠI 1" in question:
            again = re.findall(r"^CẢNH TÌM LẠI (\d+)", question, re.M)
            return "REWORD", [
                {"n": int(n), "vi": f"đoàn Nhật Bản {n}", "en": "Japan", "see": "hai đoàn", "who": ""} for n in again
            ]
        return "???", []

    class Gemini(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            """What the shop sells, and its first page, which tells everybody."""
            if self.path == "/":
                assert not self.headers["Authorization"], "the key is not for the page"
                told = [{"id": name, "multiplier": times, "modalities": "vt", "quality": 100, "mediaKind": ""} for name, times in SOLD.items()]
                self.reply(200, "<html><script>m=" + json.dumps(told, separators=(",", ":")) + "</script></html>")
                return
            good = self.path == "/v1/models" and self.headers["Authorization"] == "Bearer khoa-trung-gian-gia"
            self.reply(200 if good else 401, {"data": [{"id": name} for name in SOLD]} if good else {"error": "?"})

        def do_POST(self):
            body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            # Shop bán khóa được hỏi theo kiểu OpenAI, đúng địa chỉ nó cho.
            shop = self.path == "/v1/chat/completions"
            if shop:
                assert self.headers["Authorization"] == "Bearer khoa-trung-gian-gia" and body["model"] in SOLD
                parts = [
                    {"text": part["text"]} if part["type"] == "text" else {"inlineData": part["image_url"]["url"]}
                    for part in body["messages"][0]["content"]
                ]
            else:
                parts = body["contents"][0]["parts"]
            kind, passages = answer(parts[0]["text"], parts)
            with lock:
                asked.append(kind)
                # The first video it is to watch is turned away: pictures
                # of it have to do.
                refused = kind == "WATCH" and asked.count("WATCH") == 1
                with open(log, "a", encoding="utf-8") as file:
                    file.write(f"{time.strftime('%H:%M:%S')} {kind}{' refused' if refused else ''}\n")
            # A bad day at the shop: some of its models say nothing for longer
            # than anyone waits, time after time.
            if shop and kind != "COLOUR":
                with lock:
                    mute = MUTE.get(body["model"], 0) > 0
                    if mute:
                        MUTE[body["model"]] -= 1
                        MUTE["now"] += 1
                if mute:
                    time.sleep(125)
                    with lock:
                        MUTE["now"] -= 1
                    self.close_connection = True
                    return
            # It hears what is to be drawn, thinks, and the line is cut: not
            # busy and not refused. Whoever is next is to be asked.
            if shop and kind == "PLAN":
                with lock:
                    cut, CUT["left"] = CUT["left"], 0
                if cut:
                    time.sleep(50)
                    self.close_connection = True
                    return
            # Once the shop is slower than the app has patience for.
            if shop and body["model"].startswith("gemini-") and kind not in ("COLOUR", "TALES"):
                with lock:
                    slow, SLOW["left"] = SLOW["left"], 0
                if slow:
                    SLOW["now"] = True
                    time.sleep(125)
                    SLOW["now"] = False
                    self.close_connection = True
                    return
            time.sleep(0.5)
            # Too busy, for as long as the app has patience for one question.
            if kind == "TALES" and BUSY["left"] > 0:
                BUSY["left"] -= 1
                self.reply(503, {"error": {"message": "The model is overloaded", "status": "UNAVAILABLE"}})
                return
            if refused:
                self.reply(403, {"error": {"message": "The caller does not have permission"}})
                return
            text = json.dumps({"passages": passages}, ensure_ascii=False)
            if shop:
                self.reply(200, {"choices": [{"message": {"role": "assistant", "content": text}}],
                                 "usage": {"prompt_tokens": 1000, "completion_tokens": 300}})
                return
            self.reply(200, {"candidates": [{"finishReason": "STOP", "content": {"parts": [{"text": text}]}}],
                             "usageMetadata": {"promptTokenCount": 1000, "candidatesTokenCount": 200, "thoughtsTokenCount": 100}})

        def reply(self, code, said):
            data = said.encode() if isinstance(said, str) else json.dumps(said).encode()
            self.send_response(code)
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, *_):
            pass

    start(Gemini, port)
    return asked


# How many more times it says it is busy when asked who tells the same story.
BUSY = {"left": 0}
# What is wrong in the test the app brings for the models of a shop.
WRONG = "Su-35|cảnh quay thật|phụt lửa|Hàn Quốc|Bộ trưởng Quốc phòng Nga lên tiếng|tàu sân bay Hornet|nhìn không rời|honors teachers|tàu cá|Nuclear submarine"
# Two are of the same words, and what is over one of them tells.
TITLED = base64.b64encode((pathlib.Path(__file__).resolve().parents[3] / "src/crates/concat-host/assets/exam/titled.jpg").read_bytes()).decode()
# How many photographs the free library has, `kho0.jpg` and on.
FREE = 14
# What is said of what no film shows.
UNSEEN = "sáu mươi tỷ|chấm dứt"
# Which picture is right for what is said there; none for the rest.
RIGHT = {"SR-71": 1, "hạ cánh": 10, "Phi hành gia": 11, "màu xám": 9, "cánh quạt": 12, "đường ray": 6, "Quảng trường Đỏ": 2}
# What the shop sells, and how many tokens of the key one of each takes.
SOLD = {"gemini-3.8-flash": 2, "gpt-6-luna": 0.3, "model-viec-kho": 1.5, "glm-5.3-flash": 0.2, "gpt-6-sol": 1.5, "claude-sonnet-5-6": 2, "grok-4.7": 2}
# How often what is cut by what is seen has its end left out.
HOLES = {"left": 1}
SLOW = {"left": 0, "now": False}
# How many more questions each model says nothing to, and how many wait now.
MUTE = {"now": 0}
# Whether the line is cut once when it is asked what is to be drawn.
CUT = {"left": 0}
WORDED = {"left": 4}


class Server(http.server.ThreadingHTTPServer):
    def handle_error(self, *_):
        """FFmpeg hangs up when it has what it came for."""


def start(handler, port):
    server = Server(("127.0.0.1", port), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server
