#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Thử thuật toán chọn cảnh mà không cần app, mạng hay AI. Cách dùng: DOC.md.

Kho dữ liệu ở `kho-thu/` (git bỏ qua: có lời đọc và hình của người dùng):
  ca/*.json    một bài: các đoạn lời và mọi ứng viên, cả cái bị loại
  nhan/*.jsonl người dùng chấm: cặp (lời, khoảng hình) là dung, sua hay thay
  ban/*.json   kết quả chấm từng bản đã chạy thật, để biết hỏng vì đâu
Thuật toán không bao giờ được đưa nhãn: nhãn chỉ đọc sau khi đã chọn xong.
"""
import argparse, csv, hashlib, html, json, random, re, subprocess, sys, tempfile
from pathlib import Path

O_DAY = Path(__file__).resolve().parent
KHO = O_DAY.parents[1] / "kho-thu"
CHAM = ("dung", "sua", "thay", "chua")
TEN_CHAM = {"dung": "Dùng ngay", "sua": "Phải sửa", "thay": "Phải thay", "chua": "Chưa chấm"}
VUA_DU = 0.7


# --- gọi đúng hàm của app -------------------------------------------------

def dung_may():
    """Dựng `chia_lai` khi mã của nó đổi; trả về đường dẫn."""
    nguon = [O_DAY / "chia_lai.rs", O_DAY / "cach.rs", O_DAY / "gpt45.rs",
             O_DAY.parents[1] / "src/crates/concat/src/panes/footage/auto/dealing.rs"]
    dau = hashlib.sha256(b"".join(p.read_bytes() for p in nguon)).hexdigest()[:16]
    ra = Path(tempfile.gettempdir()) / f"chia-lai-{dau}{'.exe' if sys.platform == 'win32' else ''}"
    if not ra.exists():
        tam = ra.with_suffix(".moi")
        subprocess.run(["rustc", "--edition", "2024", "-O", str(nguon[0]), "-o", str(tam)], check=True)
        tam.replace(ra)
    return ra


def cac_cach():
    return subprocess.check_output([dung_may(), "--cac-cach"], text=True).split()


def chia(cach, cac_ca):
    """Mỗi ca: {mã đoạn: [(ứng viên thứ mấy, từ giây)]}."""
    def sach(chu):
        return re.sub(r"\s+", " ", str(chu))
    dong = []
    for ca in cac_ca:
        dong.append(f"B\t{ca.get('moi_video', 3)}\t{ca.get('anh_con', 1e6)}")
        for id_, cac in ca.get("da_dung", {}).items():
            dong += [f"U\t{sach(id_)}\t{a}\t{b}" for a, b in cac]
        for d in ca["cac_doan"]:
            dong.append(f"D\t{d['doan']}\t{d['giay']}\t{int(d.get('dung', True))}\t{int(d.get('dong', False))}")
            # Cái đã bị loại từ vòng xem ảnh thì không có giá: chỉ giữ để tra cứu.
            for c in con_lai(d):
                dong.append("\t".join(map(str, ("C", sach(c["nguon"]), c["tu"], c.get("den", 0), c["gia"],
                                                c["loai"], sach(c.get("ten", ""))))))
    ra = subprocess.run([dung_may(), cach], input="\n".join(dong), text=True, encoding="utf-8",
                        capture_output=True, check=True).stdout
    tat = [dict() for _ in cac_ca]
    for d in ra.splitlines():
        ca, doan, *roi = d.split("\t")
        tat[int(ca)][int(doan)] = [(int(a), float(b)) for a, b in
                                   (x.split(":") for x in (roi[0].split() if roi else []))]
    return tat


# Cái AI đã soát và loại trong lần chạy thật thì mọi cách đều không được lấy lại.
TIN_SOAT = True


def con_lai(doan):
    """Những ứng viên thuật toán được chọn trong đó."""
    return [c for c in doan["co"] if c.get("gia") is not None
            and not (TIN_SOAT and c.get("soat") and not any(x["duoc"] for x in c["soat"]))]


def dai_dung(c, tu):
    """Từ `tu`, hình còn đúng được bao lâu."""
    if c["loai"] == "anh":
        return 10.0
    return c["den"] - tu if c.get("den", 0) > c["tu"] else 8.0


# --- chấm ------------------------------------------------------------------

def dai_that(c, tu, moi):
    """Trong `moi` giây cắt từ `tu`, hình đúng được mấy giây. Bài gieo biết cả phần AI không nói tới."""
    if c.get("duoi"):
        return moi
    return min(moi, max(c.get("het", 0) - tu, 0) if "het" in c else dai_dung(c, tu))


def khoa(loi):
    return hashlib.sha256(re.sub(r"\W+", " ", loi.lower()).strip().encode()).hexdigest()[:12]


def doc_nhan(kho):
    nhan = {}
    for tep in sorted((kho / "nhan").glob("*.jsonl")):
        for dong in tep.read_text(encoding="utf-8").splitlines():
            if dong.strip():
                n = json.loads(dong)
                nhan.setdefault((n["loi"], n["nguon"]), []).append(n)
    return nhan


def nhan_cua(nhan, doan, nguon, tu, den):
    """Nhãn phủ trọn khoảng này, tính lần chấm sau cùng; không có thì chưa chấm."""
    for n in reversed(nhan.get((khoa(doan.get("loi", "")), nguon), [])):
        if n["tu"] - VUA_DU <= tu and den <= n["den"] + VUA_DU:
            return n["cham"]
    return "chua"


def cham_ca(ca, chon, nhan):
    """Một ca đã chọn xong: số đoạn và số giây theo từng loại, cùng các lỗi luật."""
    ra = {"doan": 0, "giay": 0.0, "trong": 0.0, "qua_dai": 0.0, "trung": 0.0, "canh": 0, "nguon": set(),
          "giay_cham": dict.fromkeys(CHAM, 0.0), "doan_dung": 0, "chi_tiet": []}
    da_dat = {k: [tuple(x) for x in v] for k, v in ca.get("da_dung", {}).items()}
    for d in ca["cac_doan"]:
        ra["doan"] += 1
        ra["giay"] += d["giay"]
        duoc = chon.get(d["doan"], [])
        moi = d["giay"] / max(1, len(duoc))
        co = con_lai(d)
        if not duoc:
            ra["trong"] += d["giay"]
        tot, hinh = bool(duoc), []
        for thu, tu in duoc:
            c = co[thu]
            vung = dai_that(c, tu, moi)
            if vung >= moi - VUA_DU:
                vung = moi
            ra["qua_dai"] += moi - vung
            for a, b in da_dat.get(c["nguon"], []):
                ra["trung"] += max(0.0, min(tu + moi, b) - max(tu, a))
            da_dat.setdefault(c["nguon"], []).append((tu, tu + moi))
            loai = c.get("that") or nhan_cua(nhan, d, c["nguon"], tu, tu + vung)
            ra["giay_cham"][loai] += vung
            tot &= loai == "dung" and vung == moi
            ra["canh"] += 1
            ra["nguon"].add(c["nguon"])
            hinh.append({"nguon": c["nguon"], "ten": c.get("ten", ""), "tu": tu, "den": tu + moi, "cham": loai,
                         "loai": c["loai"], "thay": c.get("thay", ""), "gia": c["gia"], "qua": moi - vung})
        ra["doan_dung"] += tot
        ra["chi_tiet"].append({"doan": d["doan"], "giay": d["giay"], "loi": d.get("loi", ""), "hinh": hinh, "dat": tot})
    return ra


def cong(cac):
    tong = {"doan": 0, "giay": 0.0, "trong": 0.0, "qua_dai": 0.0, "trung": 0.0, "canh": 0, "doan_dung": 0,
            "giay_cham": dict.fromkeys(CHAM, 0.0), "nguon": 0}
    for c in cac:
        for k in ("doan", "giay", "trong", "qua_dai", "trung", "canh", "doan_dung"):
            tong[k] += c[k]
        for k in CHAM:
            tong["giay_cham"][k] += c["giay_cham"][k]
        tong["nguon"] += len(c["nguon"])
    return tong


COT = ("cách", "đoạn dùng ngay", "giây dùng ngay", "sửa/thay s", "chưa chấm s", "quá khúc đúng s", "trống s",
       "trùng s", "cảnh", "nguồn")


def dong_bang(cach, t):
    return (cach, f"{t['doan_dung']}/{t['doan']} ({100 * t['doan_dung'] / max(1, t['doan']):.1f} %)",
            f"{t['giay_cham']['dung']:.0f}/{t['giay']:.0f} ({100 * t['giay_cham']['dung'] / max(.01, t['giay']):.1f} %)",
            f"{t['giay_cham']['sua']:.0f}/{t['giay_cham']['thay']:.0f}", f"{t['giay_cham']['chua']:.0f}",
            f"{t['qua_dai']:.0f}", f"{t['trong']:.0f}", f"{t['trung']:.0f}", str(t["canh"]), str(t["nguon"]))


def in_bang(dau, cac_dong):
    print(f"\n{dau}")
    rong = [max(len(x[i]) for x in [COT, *cac_dong]) for i in range(len(COT))]
    for d in [COT, *cac_dong]:
        print("  " + "  ".join(x.ljust(r) for x, r in zip(d, rong)))


def app_dat(ca):
    """Lần chạy thật app đã đặt gì, gồm cả trang báo và tấm chữ: hai thứ này không qua khâu chia cảnh."""
    if ca["loai"] != "that":
        return
    giay = {}
    for d in ca["cac_doan"]:
        cac = d["app_dat"] or [{"loai": "trống"}]
        for c in cac:
            giay[c["loai"]] = giay.get(c["loai"], 0) + d["giay"] / len(cac)
    tong = sum(giay.values())
    print(f"\n{ca['ten']}: bản {ca['ban']}, {ca['giay_chay'] / 60:.1f} phút, {ca['token']} token; app đã đặt "
          + ", ".join(f"{k} {100 * g / tong:.0f} %" for k, g in sorted(giay.items(), key=lambda x: -x[1])))


def doc_ca(kho, loc=""):
    return [json.loads(p.read_text(encoding="utf-8")) for p in sorted((kho / "ca").glob("*.json")) if loc in p.stem]


def chay(kho, loc="", cach=None, trang=None):
    cac_ca, nhan = doc_ca(kho, loc), doc_nhan(kho)
    if not cac_ca:
        sys.exit(f"Chưa có bài nào trong {kho / 'ca'}")
    cach = cach or cac_cach()
    tat = {c: [cham_ca(ca, chon, nhan) for ca, chon in zip(cac_ca, chia(c, cac_ca))] for c in cach}
    for thu, ca in enumerate(cac_ca):
        app_dat(ca)
        in_bang(f"{ca['ten']} ({ca['loai']})", [dong_bang(c, cong([tat[c][thu]])) for c in cach])
    for loai in sorted({ca["loai"] for ca in cac_ca}):
        o = [i for i, ca in enumerate(cac_ca) if ca["loai"] == loai]
        if len(o) > 1:
            in_bang(f"CỘNG {len(o)} bài loại {loai}", [dong_bang(c, cong([tat[c][i] for i in o])) for c in cach])
    if trang:
        viet_trang(Path(trang), cac_ca, tat, cach)
    return tat


# --- nhập dữ liệu -----------------------------------------------------------

def ghi(kho, phan, ten, gi):
    o = kho / phan / f"{ten}.json"
    o.parent.mkdir(parents=True, exist_ok=True)
    o.write_text(json.dumps(gi, ensure_ascii=False, indent=1), encoding="utf-8")
    return o


def tu_ban_ghi(tep):
    """Một tệp `ban-ghi/*.jsonl` của app thành một ca: gộp mọi vòng tìm, giữ cả cái bị loại."""
    bai, doan, nguon, soat, dat, chia_, token, giay = None, {}, {}, {}, {}, [], None, 0
    for dong in Path(tep).read_text(encoding="utf-8").splitlines():
        try:
            v = json.loads(dong)
        except ValueError:
            continue  # dòng cuối dở dang: app bị tắt giữa chừng
        viec, giay = v["viec"], v.get("s", giay)
        if viec == "bai":
            if v["dang"] != 1:
                raise ValueError(f"{tep}: dạng {v['dang']}, công cụ này đọc dạng 1")
            bai = v
            doan = {d["doan"]: d for d in v["cac_doan"]}
        elif viec == "tim":
            for id_, ten, cua, dai in v["ra"]:
                nguon.setdefault(id_, {"ten": ten, "cua": cua, "giay": dai, "loai": "video"})
        elif viec == "ung-vien":
            if v.get("la"):
                nguon[v["nguon"]] = {**nguon.get(v["nguon"], {}), **v["la"]}
            doan.setdefault(v["doan"], {"doan": v["doan"], "giay": 0, "loi": ""}).setdefault("ung", []).append(v)
        elif viec == "soat":
            soat.setdefault((v["doan"], v["nguon"]), []).append(v)
        elif viec == "dat":
            dat[v["doan"]] = v["canh"]
        elif viec == "chia":
            chia_.append(v)
        elif viec == "xong":
            token = v["token"]
    if not bai:
        raise ValueError(f"{tep}: không phải bản ghi của app")
    dung = {c["doan"]: c["dung"] for v in chia_ for c in v["cac_doan"]}
    cac = []
    for d in doan.values():
        co = {}
        for u in d.pop("ung", []):
            # Các khúc của một khoảng đã xem là một khoảng: cắt ở đâu là việc của thuật toán.
            k = (u["nguon"], u["den"]) if u.get("den") else (u["nguon"], u["tu"])
            cu = co.get(k)
            moi = {"nguon": u["nguon"], "tu": u["tu"], "den": u.get("den", 0), "gia": u.get("gia"),
                   "loai": u.get("loai") or nguon.get(u["nguon"], {}).get("loai", "video"),
                   "ten": nguon.get(u["nguon"], {}).get("ten", ""), "thay": u.get("thay", ""), "diem": u["diem"]}
            if moi["loai"] == "kho" and u.get("dai"):
                moi["den"] = u["dai"]
            if u.get("bo"):
                moi["bo"] = u["bo"]
            if cu:
                moi["tu"] = min(moi["tu"], cu["tu"])
                if (cu["gia"] or -1) > (moi["gia"] or -1):
                    moi["gia"] = cu["gia"]
                    moi.pop("bo", None)
            co[k] = moi
        for (ma, id_), cac_lan in soat.items():
            if ma == d["doan"]:
                for c in co.values():
                    trong = [x for x in cac_lan if c["tu"] - 1 <= x["tu"] <= max(c["den"], c["tu"] + 1)]
                    if c["nguon"] == id_ and trong:
                        c["soat"] = [{k: x.get(k) for k in ("tu", "giay", "duoc", "diem", "thay", "bo", "tep")}
                                     for x in trong]
        cac.append({**{k: d.get(k) for k in ("doan", "giay", "loi", "can_thay", "ai", "nuoc", "cam", "loai", "khoi")},
                    "dung": dung.get(d["doan"], True), "dong": d.get("phut_dau", False), "co": list(co.values()),
                    "app_dat": dat.get(d["doan"], [])})
    ten = f"{bai['luc']}-{re.sub(r'[^a-z0-9]+', '-', khong_dau(bai['ve']).lower())[:30].strip('-')}"
    return {"ten": ten, "loai": "that", "ban": bai.get("lan_dung") or bai["ban"], "cach": bai["cach"], "token": token,
            "giay_chay": giay, "anh_con": bai["cach"]["anh"] * bai["cach"]["tat_ca_giay"], 
            "moi_video": max([v["moi_video"] for v in chia_], default=3),
            "cac_doan": [d for d in cac if d["giay"]], "cac_lan_chia": chia_}


def khong_dau(chu):
    import unicodedata
    chu = chu.replace("đ", "d").replace("Đ", "D")
    return "".join(c for c in unicodedata.normalize("NFD", chu) if not unicodedata.combining(c))


def giay_cua(chu):
    return sum(float(x) * 60 ** i for i, x in enumerate(reversed(chu.split(":"))))


def nhap_filmora(kho, bang):
    """`02-Tung-canh.csv`: chỉ có cảnh người dựng ĐÃ CHỌN. Không có ứng viên bị bỏ, và không bịa ra."""
    bai, nhan = {}, {}
    cham = {"Dùng ngay": "dung", "Cần chỉnh": "sua", "Cần thay": "thay", "Chờ xác minh": "chua"}
    for d in csv.DictReader(open(bang, encoding="utf-8-sig")):
        cac = bai.setdefault(d["Bài"], [])
        loai = {"Video": "video", "Ảnh": "anh", "Kho": "kho"}[d["Loại nền"]]
        nguon = hashlib.sha256(d["Đường dẫn trong dự án"].encode()).hexdigest()[:10]
        tu, den = (giay_cua(d["IN nguồn"]), giay_cua(d["OUT nguồn"])) if loai == "video" else (0.0, 0.0)
        loi = d["Lời máy nhận từ MP3 đã ghép theo track, có lỗi"]
        giay = float(d["Giây"])
        cac.append({"doan": len(cac) + 1, "ma": d["Mã"], "giay": giay, "loi": loi, "dung": True, "dong": False,
                    "co": [{"nguon": nguon, "tu": tu, "den": den, "gia": 90, "loai": "video" if loai == "kho" else loai,
                            "goc": loai, "ten": Path(d["Đường dẫn trong dự án"].replace("\\", "/")).stem,
                            "thay": d["Hình quan sát từ nguồn và lớp phủ"]}]})
        if loai == "video" and tu > 0.5:
            # App lùi 0,8 giây vì AI chỉ nói giờ gần đúng; điểm cắt tay thì đã đúng.
            cac[-1]["co"][0]["tu"] = tu - 0.8
        if loai == "kho":  # nền kho không có điểm IN, OUT thật
            cac[-1]["co"][0].update(tu=0.0, den=giay)
        nhan.setdefault(d["Bài"], []).append(
            {"loi": khoa(loi), "nguon": nguon, "tu": tu, "den": den if loai == "video" else max(10.0, giay),
             "cham": cham[d["Khả năng dùng (ước tính)"]], "ai_cham": "ước tính của bộ bàn giao 45, chưa phải người dựng"})
    for ten, cac in bai.items():
        ma = "filmora-" + re.sub(r"[^a-z0-9]+", "-", khong_dau(ten).lower()).strip("-")
        ghi(kho, "ca", ma, {"ten": ma, "loai": "dung-tay", "moi_video": 3, "cac_doan": cac,
                            "thieu": "chỉ có cảnh đã chọn, không có ứng viên bị bỏ"})
        (kho / "nhan").mkdir(parents=True, exist_ok=True)
        (kho / "nhan" / f"{ma}.jsonl").write_text(
            "".join(json.dumps(n, ensure_ascii=False) + "\n" for n in nhan[ten]), encoding="utf-8")
        print(f"{ma}: {len(cac)} đoạn")


HONG = (("tấm chữ", r"nền mờ|chữ|chép"), ("trống", r"trống"))


def nhap_bao_cao(kho, tep):
    """Bảng chấm tay một bản (`Kiem-tra-test-NN.md`): mỗi đoạn được, sửa hay thay, vì sao."""
    chu = Path(tep).read_text(encoding="utf-8-sig")
    so = re.search(r"test (\d+)", chu).group(1)
    cac = []
    for d in chu.splitlines():
        o = [x.strip() for x in d.strip().strip("|").split("|")]
        if len(o) == 6 and re.fullmatch(r"\d+", o[0]) and re.fullmatch(r"\d+:\d\d", o[1]):
            cham = {"Được": "dung", "SỬA": "sua", "THAY": "thay"}[o[3]]
            vi = "" if cham == "dung" else next((t for t, m in HONG if re.search(m, o[4].lower())), "hình lệch ý")
            cac.append({"doan": int(o[0]), "giay": float(o[2]), "cham": cham, "vi": vi, "nhan_xet": o[4], "loi": o[5]})
    ghi(kho, "ban", f"ban-{so}", {"ban": so, "cac_doan": cac, "thieu": "chỉ có cảnh đã đặt, không có ứng viên"})
    print(f"bản {so}: {len(cac)} đoạn")


def xem_ban(kho):
    """Mỗi bản đã chạy thật hỏng vì đâu, theo giây."""
    for tep in sorted((kho / "ban").glob("*.json")):
        b = json.loads(tep.read_text(encoding="utf-8"))
        tong = sum(d["giay"] for d in b["cac_doan"])
        dung = [d for d in b["cac_doan"] if d["cham"] == "dung"]
        print(f"\nBản {b['ban']}: dùng ngay {len(dung)}/{len(b['cac_doan'])} đoạn "
              f"({100 * len(dung) / len(b['cac_doan']):.0f} %), {sum(d['giay'] for d in dung):.0f}/{tong:.0f} giây "
              f"({100 * sum(d['giay'] for d in dung) / tong:.0f} %)")
        vi = {}
        for d in b["cac_doan"]:
            if d["vi"]:
                vi.setdefault(d["vi"], []).append(d)
        for ten, cac in sorted(vi.items(), key=lambda x: -sum(d["giay"] for d in x[1])):
            g = sum(d["giay"] for d in cac)
            print(f"  hỏng vì {ten}: {len(cac)} đoạn, {g:.0f} giây ({100 * g / tong:.0f} %)")


# --- bài giả lập: chỉ để soi thuật toán, không phải điểm của app -------------

# Phần ứng viên đúng trong những cái AI đưa lên, điểm trung bình AI cho cái đúng, cái sai, và phần video AI
# chỉ xem ảnh chứ không xem cả phim: khóa của shop thì video nào cũng vậy, như lần đo bản 42.
MUC = {"de": (0.60, 84, 62, 0.0), "vua": (0.40, 82, 66, 0.5), "nhu-ban-42": (0.22, 80, 70, 1.0)}


# AI soát cảnh đã cắt: cho qua cái đúng, và cho qua nhầm cái sai.
SOAT = (0.85, 0.15)


def gia_lap(kho, hat, so_bai, muc="vua"):
    """Đoạn lời và độ dài khúc hình lấy từ bài dựng tay; ứng viên do máy gieo, biết trước cái nào đúng.

    Mức gieo theo số đo thật của bản 42: cắt 152, loại 126. Điểm của AI có nhiễu.
    """
    phan_dung, cao, thap, chi_anh = MUC[muc]
    that = [ca for ca in doc_ca(kho, "filmora-")]
    khuc = [d["co"][0]["den"] - d["co"][0]["tu"] for ca in that for d in ca["cac_doan"]
            if d["co"][0].get("goc") == "video"]
    cac_ca = []
    for thu in range(so_bai):
        r = random.Random(f"{hat}-{thu}")
        goc = that[thu % len(that)]
        doan, chuyen, con = [], 0, 0
        for d in goc["cac_doan"]:
            if con == 0:
                chuyen, con = chuyen + 1, r.choice((2, 3, 4, 5, 6))
            con -= 1
            # App cắt lời ngắn hơn người dựng: bài Cuba bản 42, 30 đoạn trong 293 giây.
            phan = max(1, round(d["giay"] / r.uniform(9, 17)))
            doan += [(chuyen, d["giay"] / phan)] * phan
        nguon = {}
        for c in range(1, chuyen + 1):
            nguon[c] = []
            for n in range(r.choice((1, 2, 3, 4))):
                tu = r.uniform(0, 30)
                for _ in range(r.choice((1, 1, 2, 3))):
                    dai = r.choice(khuc)
                    nguon[c].append((f"c{c}v{n}", tu, tu + dai))
                    tu += dai + r.choice((0, 0, 5, 20))
        cac = []
        for thu_d, (c, giay) in enumerate(doan, 1):
            co = []
            xem = [(x, phan_dung) for x in nguon[c]] + [(x, phan_dung / 8) for k in (c - 1, c + 1) for x in nguon.get(k, [])]
            for (id_, tu, den), p in xem:
                dung = r.random() < p
                diem = r.gauss(cao if dung else thap, 9)
                if diem >= 45 and r.random() < 0.85:
                    c_ = {"nguon": id_, "tu": tu, "den": den, "gia": int(min(99, diem)), "loai": "video",
                          "duoi": r.random() < 0.5, "that": "dung" if dung else "thay"}
                    if random.Random(f"{hat}-{thu}-{id_}").random() < chi_anh:
                        # AI chỉ thấy một khung: biết một giây, không biết hình còn đúng tới bao giờ.
                        c_.update(tu=round(r.uniform(tu, max(tu, den - 4)), 1), den=0.0, het=den)
                    co.append(c_)
            for a in range(r.choice((0, 0, 1, 2))):
                dung = r.random() < min(0.5, phan_dung)
                co.append({"nguon": f"d{thu_d}a{a}", "tu": 0.0, "den": 0.0, "loai": "anh",
                           "gia": int(min(95, max(45, r.gauss(80 if dung else 62, 9)))), "that": "dung" if dung else "thay"})
            cac.append({"doan": thu_d, "giay": giay, "dung": True, "dong": False, "co": co})
        cac_ca.append({"ten": f"gia-lap-{thu}", "loai": "gia-lap", "moi_video": 3, "cac_doan": cac,
                       "anh_con": 0.3 * sum(g for _, g in doan)})
    return cac_ca


def soat_lai(cach, cac_ca, hat, vong=6):
    """Như app: cắt xong thì AI soát, cái bị loại thì bỏ và chia lại đoạn đó. AI soát cũng có lúc sai."""
    r_ = {}
    def qua(ca, d, c, tu, moi):
        k = (ca["ten"], d["doan"], c["nguon"], c["tu"], round(tu))
        if k not in r_:
            r = random.Random(f"{hat}-{k}")
            tron = dai_that(c, tu, moi) >= moi - VUA_DU
            r_[k] = r.random() < SOAT[not (c["that"] == "dung" and tron)]
        return r_[k]
    goc = [json.loads(json.dumps(ca)) for ca in cac_ca]
    xong = [dict() for _ in cac_ca]
    cat = loai = 0
    for _ in range(vong):
        con = []
        for ca, da in zip(goc, xong):
            con.append({**ca, "cac_doan": [d for d in ca["cac_doan"] if d["doan"] not in da]})
        for thu, (ca, chon) in enumerate(zip(con, chia(cach, con))):
            for d in ca["cac_doan"]:
                duoc, co = chon.get(d["doan"], []), con_lai(d)
                if not duoc:
                    continue
                moi = d["giay"] / len(duoc)
                hong = [thu_c for thu_c, tu in duoc if not qua(ca, d, co[thu_c], tu, moi)]
                cat, loai = cat + len(duoc), loai + len(hong)
                if hong:
                    for thu_c in hong:
                        co[thu_c]["gia"] = None
                    continue
                xong[thu][d["doan"]] = [(next(i for i, g in enumerate(con_lai(cac_ca[thu]["cac_doan"][d["doan"] - 1]))
                                              if (g["nguon"], g["tu"]) == (co[t]["nguon"], co[t]["tu"])), tu)
                                        for t, tu in duoc]
                for t, tu in duoc:
                    goc[thu].setdefault("da_dung", {}).setdefault(co[t]["nguon"], []).append((tu, tu + moi))
                    if co[t]["loai"] == "anh":
                        goc[thu]["anh_con"] -= moi
    return xong, cat, loai


def chay_gia_lap(kho, hat, so_bai, cach=None, muc="vua"):
    cac_ca = gia_lap(kho, hat, so_bai, muc)
    cach = cach or cac_cach()
    bang, moc = [], None
    for c in cach:
        xong, cat, loai = soat_lai(c, cac_ca, hat)
        cac = [cham_ca(ca, chon, {}) for ca, chon in zip(cac_ca, xong)]
        bang.append(dong_bang(c, cong(cac)))
        ty = [(100 * x["doan_dung"] / x["doan"], 100 * x["giay_cham"]["dung"] / x["giay"]) for x in cac]
        if moc is None:
            moc = ty
        else:
            lech = []
            for o in (0, 1):
                hieu = [a[o] - b[o] for a, b in zip(ty, moc)]
                tb = sum(hieu) / len(hieu)
                do = (sum((h - tb) ** 2 for h in hieu) / max(1, len(hieu) - 1) / len(hieu)) ** .5
                lech.append(f"{tb:+.1f} ± {1.96 * do:.1f}")
            print(f"  {c:10} so với {cach[0]}: đoạn {lech[0]}, giây {lech[1]} điểm; cắt {cat}, loại {100 * loai / max(1, cat):.0f} %")
    tat = [d for ca in cac_ca for d in ca["cac_doan"]]
    co = [d for d in tat if any(c["that"] == "dung" for c in con_lai(d))]
    print(f"  TRẦN của khâu tìm: {len(co)}/{len(tat)} đoạn ({100 * len(co) / len(tat):.0f} %) có ít nhất một ứng viên đúng")
    in_bang(f"GIẢ LẬP {so_bai} bài mức {muc}, hạt {hat} (không phải điểm của app)", bang)


# --- trang so sánh giấu tên ---------------------------------------------------

def viet_trang(ra, cac_ca, tat, cach):
    """Hai cách cạnh nhau, chỉ những đoạn chọn khác nhau, giấu tên; chấm xong thì lưu nhãn."""
    a, b = (cach + cach)[:2]
    muc = []
    for thu, ca in enumerate(cac_ca):
        for x, y in zip(tat[a][thu]["chi_tiet"], tat[b][thu]["chi_tiet"]):
            if [(h["nguon"], round(h["tu"])) for h in x["hinh"]] == [(h["nguon"], round(h["tu"])) for h in y["hinh"]]:
                continue
            dao = int(hashlib.sha256(f"{ca['ten']}{x['doan']}".encode()).hexdigest(), 16) % 2
            muc.append((ca["ten"], x, (y, x) if dao else (x, y), (b, a) if dao else (a, b)))

    def the(h, loi):
        id_ = html.escape(h["nguon"])
        xem = (f'<a href="https://www.youtube.com/watch?v={id_}&t={int(h["tu"])}s" target="_blank" rel="noreferrer">'
               f'<img src="https://i.ytimg.com/vi/{id_}/mqdefault.jpg" alt=""></a>'
               if h["loai"] == "video" and re.fullmatch(r"[\w-]{11}", h["nguon"]) else "")
        nut = "".join(f'<label><input type="radio" name="{{}}" value="{k}">{TEN_CHAM[k]}</label>' for k in CHAM[:3])
        ma = hashlib.sha256(f'{loi}{h["nguon"]}{h["tu"]:.1f}'.encode()).hexdigest()[:12]
        du = html.escape(json.dumps({"loi": khoa(loi), "nguon": h["nguon"], "tu": h["tu"], "den": h["den"]}))
        return (f'<div class="canh" data-n="{du}">{xem}<b>{html.escape(h["ten"] or h["nguon"])}</b>'
                f'<p>{h["tu"]:.1f}–{h["den"]:.1f} s · {html.escape(h["thay"])}</p>{nut.replace("{}", ma)}</div>')
    than = "".join(
        f'<section><h2>{html.escape(ten)} · đoạn {x["doan"]} · {x["giay"]:.1f} s</h2><blockquote>{html.escape(x["loi"])}</blockquote>'
        f'<div class="hai">' + "".join(
            f'<div><h3>Phương án {"AB"[i]}</h3>' + ("".join(the(h, x["loi"]) for h in p["hinh"]) or "<p class=trong>Thiếu hình</p>")
            + "</div>" for i, p in enumerate(cap)) + "</div></section>"
        for ten, x, cap, _ in muc)
    ra.write_text(f"""<!DOCTYPE html><html lang="vi"><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>So hai phương án</title><style>
body{{font:16px/1.5 system-ui,sans-serif;max-width:1000px;margin:auto;padding:16px;color:#1b1f24;background:#fff}}
section{{border-top:1px solid #ccc;padding:16px 0}}h2{{font-size:18px}}h3{{font-size:16px}}.hai{{display:grid;grid-template-columns:1fr 1fr;gap:16px}}
.canh{{border:1px solid #ccc;border-radius:6px;padding:8px;margin:8px 0;overflow-wrap:anywhere}}img{{width:100%;border-radius:4px}}
label{{margin-right:12px;white-space:nowrap}}.trong{{color:#a30000}}button{{font:inherit;padding:8px 16px;position:sticky;top:8px}}
@media(max-width:600px){{.hai{{grid-template-columns:1fr}}}}</style>
<h1>{len(muc)} đoạn hai phương án chọn khác nhau</h1><p>Tên phương án được giấu và đảo chỗ từng đoạn. Chấm xong bấm nút để lưu nhãn,
rồi bỏ tệp vào <code>kho-thu/nhan/</code>.</p><button id="luu">Lưu nhãn</button>{than}<script>
document.getElementById("luu").onclick=()=>{{const d=[];document.querySelectorAll(".canh").forEach(c=>{{const i=c.querySelector("input:checked");
if(i)d.push(JSON.stringify({{...JSON.parse(c.dataset.n),cham:i.value,ai_cham:"nguoi-dung"}}))}});
const a=document.createElement("a");a.href=URL.createObjectURL(new Blob([d.join("\\n")+"\\n"]));a.download="nhan-"+Date.now()+".jsonl";a.click()}};
</script></html>""", encoding="utf-8")
    print(f"\n{ra}: {len(muc)} đoạn khác nhau giữa {a} và {b}")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--kho", type=Path, default=KHO)
    v = p.add_subparsers(dest="viec", required=True)
    for ten, giup in (("nhap", "bản ghi của app (ban-ghi/*.jsonl)"), ("nhap-filmora", "02-Tung-canh.csv"),
                      ("nhap-bao-cao", "Kiem-tra-test-NN.md")):
        v.add_parser(ten, help=giup).add_argument("tep", nargs="+")
    c = v.add_parser("chay", help="so mọi cách trên mọi bài trong kho")
    c.add_argument("--loc", default="", help="chỉ bài có chữ này trong tên")
    c.add_argument("--cach", nargs="+")
    c.add_argument("--khong-tin-soat", action="store_true", help="cho chọn lại cả cảnh AI đã soát và loại")
    c.add_argument("--trang", help="viết trang HTML so hai cách đầu, giấu tên")
    g = v.add_parser("gia-lap", help="bài gieo, biết trước đáp án; chỉ để soi thuật toán")
    g.add_argument("--hat", default="1")
    g.add_argument("--bai", type=int, default=80)
    g.add_argument("--muc", choices=MUC, default="nhu-ban-42")
    g.add_argument("--soat", type=float, nargs=2, metavar=("DUNG", "NHAM"), default=SOAT,
                   help="AI soát cho qua bao nhiêu phần cái đúng và cái sai")
    g.add_argument("--cach", nargs="+")
    v.add_parser("ban", help="các bản đã chạy thật hỏng vì đâu")
    a = p.parse_args()
    if a.viec == "nhap":
        for tep in a.tep:
            ca = tu_ban_ghi(tep)
            bo = sum(c.get("gia") is None for d in ca["cac_doan"] for c in d["co"])
            tat = sum(len(d["co"]) for d in ca["cac_doan"])
            print(f"{ghi(a.kho, 'ca', ca['ten'], ca).name}: {len(ca['cac_doan'])} đoạn, {tat} ứng viên, {bo} bị loại khi xem ảnh")
    elif a.viec == "nhap-filmora":
        for tep in a.tep:
            nhap_filmora(a.kho, tep)
    elif a.viec == "nhap-bao-cao":
        for tep in a.tep:
            nhap_bao_cao(a.kho, tep)
    elif a.viec == "chay":
        globals()["TIN_SOAT"] = not a.khong_tin_soat
        chay(a.kho, a.loc, a.cach, a.trang)
    elif a.viec == "gia-lap":
        globals()["SOAT"] = a.soat
        chay_gia_lap(a.kho, a.hat, a.bai, a.cach, a.muc)
    else:
        xem_ban(a.kho)


if __name__ == "__main__":
    main()
