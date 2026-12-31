"""Bài kiểm của soat_so.py: python3 -m unittest discover -s scripts/ci -p 'test_*.py'"""

import unittest

from soat_so import soat

LOI = "## Soát trước mỗi lần dựng\n\nBản 38 (1/1/2027): đủ các ô.\n\n## Khác\n"


def bang(*dong):
    return "\n".join(f"| {so} | gì đó | {ket_qua} |" for so, ket_qua in dong)


class Soat(unittest.TestCase):
    def test_du(self):
        self.assertEqual(soat(bang((37, "21/35 (60 %)"), (38, "Chờ đo")), LOI, 37, True), [])

    def test_ma_doi_ma_thieu_dong(self):
        thieu = soat(bang((37, "60 %"), (38, "Chờ đo")), LOI, 38, True)
        self.assertEqual(len(thieu), 1)
        self.assertIn("từ 39", thieu[0])

    def test_ma_khong_doi_thi_khong_doi_dong_moi(self):
        self.assertEqual(soat(bang((37, "60 %"), (38, "Chờ đo")), LOI, 38, False), [])

    def test_ban_truoc_chua_do(self):
        for chua in ("Chờ đo trên bài thật", ""):
            self.assertIn("bản 37 chưa có", soat(bang((37, chua), (38, "Chờ đo")), LOI, 37, True)[0])

    def test_khong_do_co_ly_do(self):
        self.assertEqual(soat(bang((37, "Không đo: gộp vào 38"), (38, "Chờ đo")), LOI, 37, True), [])

    def test_chua_ghi_ket_qua_soat(self):
        for loi in ("", LOI.replace("38", "37"), LOI.replace("(1/1/2027)", "(chưa soát)")):
            self.assertIn("LOI-DA-GAP", soat(bang((37, "60 %"), (38, "Chờ đo")), loi, 37, True)[0])

    def test_khong_co_bang(self):
        self.assertEqual(len(soat("", LOI, 37, True)), 1)


if __name__ == "__main__":
    unittest.main()
