# SPDX-License-Identifier: AGPL-3.0-or-later
"""Answers as yt-dlp would, of videos that are only on this machine."""
import hashlib
import json
import os
import pathlib
import sys
import urllib.parse

url = sys.argv[-1]
at = "http://127.0.0.1:8770/"
names = [
    "Bộ trưởng Quốc phòng Nhật Bản thăm Việt Nam",
    "Lễ đón đoàn Nhật Bản tại Hà Nội",
    "Việt Nam và Nhật Bản ký kết hợp tác",
    "Nhà máy đóng tàu ở Nhật Bản",
]


def title(video):
    return names[int(hashlib.md5(video.encode()).hexdigest(), 16) % len(names)]


def maker(video):
    """Whose it is: the favourite channel's own are told by how they begin."""
    return ("Kênh yêu thích thử", "@kenhyeuthich") if video.startswith("FAV") else ("Kênh thử", "@kenhthu")


# No network while this file is there, said as on Windows.
if os.path.exists(os.environ.get("CONCAT_NETWORK_TEST_FILE", "")):
    print("ERROR: [youtube] x: Unable to download API page: HTTPSConnection(host='www.youtube.com', port=443): "
          "Failed to resolve 'www.youtube.com' ([Errno 11001] getaddrinfo failed)", file=sys.stderr)
    sys.exit(1)
# From some page on everyone is taken for a robot, said as on Windows.
robot = os.environ.get("CONCAT_THU_ROBOT")
if robot and "watch?v=" in url:
    with open(robot, "a", encoding="utf-8") as told:
        told.write(url + "\n")
    if len(pathlib.Path(robot).read_text(encoding="utf-8").splitlines()) > 8:
        sys.stderr.buffer.write(b"ERROR: [youtube] x: Sign in to confirm you\x92re not a bot. Use --cookies\n")
        sys.exit(1)
if "watch?v=" in url:
    video = url.split("v=")[1][:11]
    sheets = [{"url": f"{at}to{n}.jpg", "duration": 18.0} for n in range(1, 6)]
    found = {
        "id": video,
        "title": title(video),
        "channel": maker(video)[0],
        "uploader_id": maker(video)[1],
        "duration": 90,
        "upload_date": "20261104",
        "description": "Việt Nam và Nhật Bản",
        "formats": [
            {"format_id": "sb0", "protocol": "mhtml", "vcodec": "none", "acodec": "none", "rows": 3, "columns": 3,
             "width": 320, "height": 180, "fps": 0.5, "fragments": sheets},
            {"url": f"{at}tieng.m4a", "protocol": "https", "vcodec": "none", "acodec": "mp4a.40.2", "ext": "m4a", "abr": 128},
            {"url": f"{at}tieng.webm", "protocol": "https", "vcodec": "none", "acodec": "opus", "ext": "webm", "abr": 130},
            {"url": f"{at}hinh1080.mp4", "protocol": "https", "vcodec": "avc1.640028", "acodec": "none", "width": 1920,
             "height": 1080, "fps": 25, "ext": "mp4"},
            {"url": f"{at}hinh1440.webm", "protocol": "https", "vcodec": "vp9", "acodec": "none", "width": 2560,
             "height": 1440, "fps": 25, "ext": "webm"},
        ],
        "automatic_captions": {"vi-orig": [{"ext": "json3", "url": f"{at}loi.json"}]},
    }
else:
    asked = hashlib.md5(urllib.parse.unquote_plus(url).encode()).hexdigest()
    entries = []
    for n in range(8):
        video = hashlib.md5(f"{asked}{n}".encode()).hexdigest()[:11]
        if "/@kenhyeuthich/" in url:
            video = "FAV" + video[:8]
        entries.append({"ie_key": "Youtube", "id": video, "title": title(video), "channel": maker(video)[0],
                        "uploader_id": maker(video)[1], "duration": 90, "view_count": 5})
    found = {"entries": entries}
sys.stdout.reconfigure(encoding="utf-8")
print(json.dumps(found))
