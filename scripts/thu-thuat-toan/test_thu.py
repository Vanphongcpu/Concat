"""Bài kiểm của bộ thử thuật toán. Cần rustc. `python3 -m unittest discover -s scripts/thu-thuat-toan`"""
import json, sys, tempfile, unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import thu


def hinh(nguon, tu, den, gia=90, loai="video", **them):
    return {"nguon": nguon, "tu": tu, "den": den, "gia": gia, "loai": loai, **them}


def bai(*doan, **them):
    return {"ten": "mau", "loai": "gia-lap",
            "cac_doan": [{"doan": n, "giay": g, "loi": f"câu {n}", "co": co} for n, (g, co) in enumerate(doan, 1)], **them}


class Chia(unittest.TestCase):
    def test_moi_cach_khong_chong_va_khong_keo_anh_qua_muoi_giay(self):
        ca = bai((8, [hinh("a", 0, 30), hinh("b", 0, 12, 80)]), (12, [hinh("a", 0, 30)]),
                 (18, [hinh("x", 0, 0, 95, "anh")]), (10, [hinh("a", 0, 30, 85), hinh("c", 5, 40, 60)]))
        for cach in ("doi-cho", "chung", "chung-ky"):
            chon = thu.chia(cach, [ca])[0]
            diem = thu.cham_ca(ca, chon, {})
            self.assertEqual(diem["trung"], 0, cach)
            self.assertEqual(chon[3], [], f"{cach}: một ảnh không đứng 18 giây")
            self.assertEqual(chon, thu.chia(cach, [ca])[0], "chạy lại phải ra như cũ")

    def test_nhuong_canh_hiem_cho_cau_can_no(self):
        ca = bai((8, [hinh("buc", 0, 12, 98), hinh("phong", 0, 8, 85)]), (12, [hinh("buc", 0, 12, 98)]))
        for cach in ("chung", "chung-ky"):
            chon = thu.chia(cach, [ca])[0]
            self.assertEqual([chon[1][0][0], chon[2][0][0]], [1, 0])

    def test_hai_khuc_sat_nhau_cua_mot_video_duoc_dung(self):
        ca = bai((10, [hinh("a", 0, 20)]), (10, [hinh("a", 0, 20)]))
        self.assertEqual(thu.chia("app", [ca])[0][2], [], "app còn chừa bốn giây")
        self.assertTrue(all(thu.chia("chung", [ca])[0].values()))

    def test_canh_ai_chi_xem_anh_van_duoc_dung_cho_doan_dai(self):
        # Khóa của shop không xem được phim: cảnh nào cũng chỉ biết một giây. App chịu tới 16 giây rồi soát lại.
        ca = bai((12.2, [hinh("a", 38, 0, 80)]))
        for cach in ("app", "chung", "chung-ky"):
            self.assertEqual(len(thu.chia(cach, [ca])[0][1]), 1, cach)
        # Đoạn 17 giây mà chỉ có một cảnh như vậy thì vẫn cắt thử, không bỏ trống.
        ca = bai((17, [hinh("a", 38, 0, 70)]))
        for cach in ("app", "chung", "chung-ky"):
            self.assertEqual(len(thu.chia(cach, [ca])[0][1]), 1, cach)

    def test_nhan_khong_lot_vao_thuat_toan(self):
        ca = bai((8, [hinh("a", 0, 30, that="thay"), hinh("b", 0, 12, 80, that="dung")]))
        doi = json.loads(json.dumps(ca))
        for c in doi["cac_doan"][0]["co"]:
            c["that"] = "dung" if c["that"] == "thay" else "thay"
        for cach in thu.cac_cach():
            self.assertEqual(thu.chia(cach, [ca]), thu.chia(cach, [doi]), cach)


class Cham(unittest.TestCase):
    def test_trong_va_chua_cham_van_nam_trong_mau_so(self):
        ca = bai((10, [hinh("a", 0, 10)]), (10, [hinh("b", 0, 10)]), (10, []))
        nhan = {(thu.khoa("câu 1"), "a"): [{"tu": 0, "den": 10, "cham": "dung"}]}
        d = thu.cham_ca(ca, {1: [(0, 0.0)], 2: [(0, 0.0)], 3: []}, nhan)
        self.assertEqual((d["doan_dung"], d["doan"], d["giay"]), (1, 3, 30))
        self.assertEqual((d["giay_cham"]["dung"], d["giay_cham"]["chua"], d["trong"]), (10, 10, 10))

    def test_phan_keo_qua_khuc_dung_khong_duoc_tinh(self):
        ca = bai((10, [hinh("a", 0, 6, that="dung")]))
        d = thu.cham_ca(ca, {1: [(0, 0.0)]}, {})
        self.assertEqual((d["giay_cham"]["dung"], d["qua_dai"], d["doan_dung"]), (6, 4, 0))

    def test_nhan_cho_khoang_khac_thi_la_chua_cham(self):
        doan = {"loi": "câu 1"}
        nhan = {(thu.khoa("Câu 1."), "a"): [{"tu": 0, "den": 10, "cham": "dung"}]}
        self.assertEqual(thu.nhan_cua(nhan, doan, "a", 2, 9), "dung")
        self.assertEqual(thu.nhan_cua(nhan, doan, "a", 8, 16), "chua")


class BanGhi(unittest.TestCase):
    def test_giu_ca_canh_bi_loai_va_chiu_duoc_dong_cut(self):
        dong = [
            {"viec": "bai", "dang": 1, "luc": 9, "ban": "1", "lan_dung": None, "ve": "Cuba đêm", "s": 0,
             "cach": {"anh": 0.3, "tat_ca_giay": 10},
             "cac_doan": [{"doan": 5, "loi": "Mất điện", "giay": 10, "phut_dau": False}]},
            {"viec": "ung-vien", "doan": 5, "nguon": "a", "tu": 3.8, "den": 30, "diem": 80, "gia": 86, "loai": "video",
             "dai": 26.2, "la": {"viec": "nguon", "id": "a", "ten": "Havana", "loai": "video"}, "s": 1},
            {"viec": "ung-vien", "doan": 5, "nguon": "a", "tu": 18.3, "den": 30, "diem": 80, "gia": 86, "loai": "video", "s": 1},
            {"viec": "ung-vien", "doan": 5, "nguon": "b", "tu": 7, "den": 0, "diem": 70, "bo": "sai nước", "s": 1},
            {"viec": "soat", "doan": 5, "nguon": "a", "tu": 3.8, "duoc": False, "thay": "wrong time", "s": 2}]
        with tempfile.TemporaryDirectory() as o:
            tep = Path(o) / "9-1.jsonl"
            tep.write_text("\n".join(json.dumps(d) for d in dong) + '\n{"viec": "da', encoding="utf-8")
            ca = thu.tu_ban_ghi(tep)
        co = ca["cac_doan"][0]["co"]
        self.assertEqual([(c["nguon"], c["tu"], c["gia"], c.get("bo")) for c in co],
                         [("a", 3.8, 86, None), ("b", 7, None, "sai nước")])
        self.assertEqual(co[0]["soat"][0]["thay"], "wrong time")
        self.assertEqual(ca["ten"], "9-cuba-dem")
        self.assertEqual(thu.chia("chung", [ca])[0][5], [], "AI đã soát và loại")
        thu.TIN_SOAT = False
        self.addCleanup(setattr, thu, "TIN_SOAT", True)
        self.assertEqual(thu.chia("chung", [ca])[0][5][0][0], 0, "muốn thử lại cả cái bị loại thì được")


if __name__ == "__main__":
    unittest.main()
