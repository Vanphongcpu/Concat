# SPDX-License-Identifier: AGPL-3.0-or-later
"""Asks the photograph lists the app asks, once each, and says what came."""
import json
import sys
import time
import urllib.parse
import urllib.request

WORDS = "Japan defense minister Vietnam visit"
words = urllib.parse.quote(WORDS)
asked = {
    "GDELT": "https://api.gdeltproject.org/api/v2/doc/doc?query=" + words
    + "&mode=artlist&format=json&maxrecords=40&sort=hybridrel&timespan=3m",
    "Openverse": "https://api.openverse.org/v1/images/?q=" + urllib.parse.quote("Japan destroyer") + "&page_size=20",
    "Wikimedia": "https://commons.wikimedia.org/w/api.php?action=query&format=json&formatversion=2&generator=search"
    "&gsrnamespace=6&gsrlimit=10&gsrsearch=" + urllib.parse.quote("Japan destroyer filetype:bitmap")
    + "&prop=videoinfo&viprop=url%7Csize&viurlwidth=400",
}
agent = {"User-Agent": "Concat/0.2.14 (https://github.com/Vanphongcpu/Concat)"}


def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers=agent), timeout=40) as answer:
        return answer.read()


lines = []
for name, url in asked.items():
    for _ in range(3):
        try:
            answer = json.loads(get(url))
            found = answer.get("articles") or answer.get("results") or answer.get("query", {}).get("pages") or []
            lines.append(f"{name}: {len(found)} mục")
            lines.append("   " + json.dumps(found[:2], ensure_ascii=False)[:1200])
            if name == "GDELT":
                shown = [one["socialimage"] for one in found if one.get("socialimage")]
                lines.append(f"   {len(shown)} có ảnh")
                came = 0
                for one in shown[:8]:
                    try:
                        came += len(get(one)) > 5000
                    except Exception as error:  # noqa: BLE001
                        lines.append(f"   {one[:90]}: {error}")
                lines.append(f"   tải được {came}/{min(8, len(shown))}")
            break
        except Exception as error:  # noqa: BLE001 - told, not failed
            lines.append(f"{name}: {error}")
            time.sleep(12)
# Vietnam's papers, as press.rs asks them: a page, not a list.
for name, url, sign in [
    ("Dân trí", "https://dantri.com.vn/tim-kiem/" + urllib.parse.quote("Koizumi Shinjiro") + ".htm", b"<article"),
    ("VnExpress", "https://vnexpress.net/rss/thoi-su.rss", b"<item>"),
    ("Tuổi Trẻ", "https://tuoitre.vn/rss/thoi-su.rss", b"<item>"),
    ("Thanh Niên", "https://thanhnien.vn/rss/thoi-su.rss", b"<item>"),
    ("VietNamNet", "https://vietnamnet.vn/thoi-su.rss", b"<item>"),
]:
    try:
        lines.append(f"{name}: {get(url).count(sign)} mục")
    except Exception as error:  # noqa: BLE001 - told, not failed
        lines.append(f"{name}: {error}")
text = "\n".join(lines)
print(text)
with open(sys.argv[1], "w", encoding="utf-8") as file:
    file.write(text)
