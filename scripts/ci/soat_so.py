#!/usr/bin/env python3
"""Soát các sổ trong docs trước khi dựng app. Thiếu gì thì báo và thoát 1.

    python3 scripts/ci/soat_so.py

Ba luật, đúng như CLAUDE.md đã dặn:

1. Mã trong src/ đổi so với bản đã dựng gần nhất thì bảng ở TIEN-DO.md phải có
   dòng cho bản mới, số lớn hơn bản đó.
2. Dòng ngay trước dòng mới nhất không được còn "Chờ đo": đo xong mới làm tiếp.
   Cố ý không đo thì ghi "Không đo: <lý do>".
3. LOI-DA-GAP.md phải có đoạn "Bản N (ngày/tháng/năm): ..." cho bản mới nhất,
   ở mục "Soát trước mỗi lần dựng".

Bản đã dựng gần nhất đọc từ thẻ git, nên cần đủ lịch sử và thẻ (fetch-depth: 0).
"""

import re
import subprocess
import sys
from pathlib import Path

GOC = Path(__file__).resolve().parents[2]
SO = ["CLAUDE.md", "docs/LOI-DA-GAP.md", "docs/TIEN-DO.md", "docs/CAN-LAM.md"]


def git(*lenh):
    return subprocess.run(["git", "-C", str(GOC), *lenh], capture_output=True, text=True)


def cac_dong(tien_do):
    """Mỗi dòng của bảng bản: (số bản, kết quả với bài thật)."""
    dong = []
    for chu in tien_do.splitlines():
        o = [x.strip() for x in chu.strip().strip("|").split("|")]
        if chu.startswith("|") and len(o) == 3 and o[0].isdigit():
            dong.append((int(o[0]), o[2]))
    return sorted(dong)


def soat(tien_do, loi, the, ma_doi):
    """Những gì còn thiếu. `the` là số của bản đã dựng gần nhất."""
    dong = cac_dong(tien_do)
    if len(dong) < 2:
        return ["TIEN-DO.md: không đọc được bảng các bản."]
    thieu = []
    moi, _ = dong[-1]
    truoc, ket_qua = dong[-2]
    if ma_doi and moi <= the:
        thieu.append(
            f"TIEN-DO.md: mã đã đổi sau bản {the} mà bảng mới tới bản {moi}. "
            f"Thêm dòng cho bản sắp dựng (từ {the + 1} trở lên)."
        )
    if not ket_qua or ket_qua.lower().startswith("chờ"):
        thieu.append(
            f"TIEN-DO.md: bản {truoc} chưa có kết quả đo trên bài thật. "
            'Ghi kết quả, hoặc "Không đo: <lý do>".'
        )
    muc = re.search(r"^## Soát trước mỗi lần dựng$(.*?)(?=^## |\Z)", loi, re.M | re.S)
    if not muc or not re.search(rf"^Bản {moi} \(\d+/\d+/\d{{4}}\): \S", muc.group(1), re.M):
        thieu.append(
            f'LOI-DA-GAP.md: mục "Soát trước mỗi lần dựng" chưa có "Bản {moi} (ngày/tháng/năm): ...".'
        )
    return thieu


def main():
    for ten in SO:
        if not (GOC / ten).is_file():
            sys.exit(f"Thiếu tệp {ten}.")
    the = git("describe", "--tags", "--abbrev=0", "--match", "v*-thu-*", "--match", "v*-audio-*")
    if the.returncode:
        sys.exit("Không thấy thẻ của bản đã dựng gần nhất: lấy đủ lịch sử và thẻ git (git fetch --tags).")
    the = the.stdout.strip()
    doi = git("diff", "--quiet", the, "HEAD", "--", "src")
    if doi.returncode not in (0, 1):
        sys.exit(f"Không so được mã với {the}: {doi.stderr.strip()}")
    thieu = soat(
        (GOC / "docs/TIEN-DO.md").read_text(encoding="utf-8"),
        (GOC / "docs/LOI-DA-GAP.md").read_text(encoding="utf-8"),
        int(the.rsplit("-", 1)[1]),
        doi.returncode == 1,
    )
    print(f"Bản đã dựng gần nhất: {the}")
    for cau in thieu:
        print(f"CHƯA ĐỦ: {cau}")
    if thieu:
        sys.exit(1)
    print("Các sổ đã đủ.")


if __name__ == "__main__":
    main()
