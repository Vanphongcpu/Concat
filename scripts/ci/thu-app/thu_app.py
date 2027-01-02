# SPDX-License-Identifier: AGPL-3.0-or-later
"""Tries the installer the way its user does, on a machine that never saw it.

    thu_app.py --setup Concat-…-setup.exe --out FOLDER      (Windows)
    thu_app.py --exe path/to/concat --out FOLDER            (Linux, to try the trial)

Installs it silently, opens it with nothing set, then opens a project,
pastes a short script, presses "Tự tìm và cắt" and waits for the scenes to
be on the timeline. Pictures of the window and every log are left in
FOLDER; what is wrong is said, all of it, and the exit code is 1.

YouTube and Gemini are stood in for: see may_chu_gia.py.
"""
import argparse
import glob
import gzip
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import threading
import time
import urllib.request

import may_chu_gia

HERE = pathlib.Path(__file__).resolve().parent
WINDOWS = os.name == "nt"
IDENTIFIER = "app.concat.editor"
SCRIPT = (
    "Sáng nay, Bộ trưởng Quốc phòng Nhật Bản đã tới Hà Nội, bắt đầu chuyến thăm chính thức Việt Nam kéo dài ba ngày. "
    "Lễ đón diễn ra trọng thể, hai bên duyệt đội danh dự rồi bước vào hội đàm ngay sau đó.\n"
    "Tại cuộc hội đàm, hai nước ký kết thỏa thuận hợp tác về đào tạo, quân y và chuyển giao thiết bị. "
    "Đây là bước đi tiếp theo sau nhiều năm trao đổi đoàn cấp cao giữa hai bộ quốc phòng.\n"
    "Phía Nhật Bản cũng giới thiệu các nhà máy đóng tàu của mình, nơi làm ra những con tàu tuần tra hiện đại. "
    "Những con tàu ấy được dùng để tuần tra, cứu hộ và bảo vệ các tuyến hàng hải trong khu vực."
)
# As an assistant cuts it, asked with the request the app gives: each line
# says what it is shown by, and of what sort that is.
# What is told by a number comes after 45 seconds: before that no words are up. A film
# goes before it, or there would be three in a row that do not move.
TABLE = (
    "Bộ trưởng Quốc phòng Nhật Bản đã tới Hà Nội sáng nay, bắt đầu chuyến thăm chính thức Việt Nam kéo dài ba ngày liền theo lời mời. | Bộ trưởng Quốc phòng Nhật Bản thăm Việt Nam | Japan defense minister visit Vietnam | SỰ KIỆN\n"
    "Đoàn cũng ghé cảng Cát Lái, nơi hàng hóa Nhật Bản vào Việt Nam mỗi ngày, trước khi trở lại khách sạn ở trung tâm thành phố. | cảng Cát Lái | Cat Lai port Vietnam | NƠI\n"
    "Trong khi đó, bản thỏa thuận cũ giữa hai bên từ thập niên trước thì nay đã chính thức chấm dứt hẳn, sau nhiều năm. | chấm dứt thỏa thuận cũ | old agreement ended | SỰ KIỆN\n"
    "Những tờ tiền yên Nhật ấy rồi sẽ thành cầu, thành đường, thành những nhà máy sáng đèn ở khắp nơi trên cả hai đất nước. | tiền yên Nhật | Japanese yen banknotes | VẬT\n"
    "Kim ngạch thương mại giữa hai nước năm nay đã vượt bốn mươi sáu tỷ đô la Mỹ, cao nhất từ trước tới nay, theo ngành hải quan. | kim ngạch Việt Nam Nhật Bản | Vietnam Japan trade | SỰ KIỆN\n"
    "Những con tàu chở hàng cỡ lớn ngày đêm nối các bến cảng của hai nước, đưa máy móc sang bên này rồi chở nông sản và quần áo về. | tàu chở hàng | cargo ship | VẬT\n"
    "Cả hai bên đều muốn đưa con số ấy lên sáu mươi tỷ đô la trong vài năm tới. | thương mại Việt Nam Nhật Bản | Vietnam Japan trade | SỰ KIỆN"
)
# Within the first minute there are films and pages of papers alone: what is
# shown by a photograph, struck through or by words is told after it.
LINES = TABLE.split("\n")
FILMED = (
    "Trước giờ hội đàm, hai bên cùng duyệt đội danh dự trên thảm đỏ, rồi chụp ảnh lưu niệm với hai đoàn ở ngay trước thềm nhà khách. | duyệt đội danh dự Nhật Bản | honor guard Japan Vietnam | SỰ KIỆN\n"
    "Ngay sau đó, hai đoàn bước vào phòng họp lớn, bắt tay nhau rồi ngồi đối diện qua một chiếc bàn dài có cắm cờ của hai nước. | hội đàm Việt Nam Nhật Bản | Vietnam Japan talks | SỰ KIỆN\n"
    "Buổi chiều cùng ngày, đại diện hai bên ký vào các văn bản hợp tác mới, trước sự chứng kiến của đông đảo quan khách và báo chí. | ký kết hợp tác Nhật Bản | Japan Vietnam signing | SỰ KIỆN\n"
    "Đoàn khách cũng tới thăm một học viện, nơi các học viên trẻ đang học tiếng Nhật để chuẩn bị sang bên ấy học tiếp vào năm sau. | học viện đón đoàn Nhật Bản | Japan delegation academy | SỰ KIỆN\n"
    "Tối hôm đó, chủ nhà mở tiệc chiêu đãi, hai bên nâng ly chúc mừng rồi cùng xem một chương trình văn nghệ kéo dài gần một giờ. | tiệc chiêu đãi đoàn Nhật Bản | Japan delegation banquet | SỰ KIỆN"
).split("\n")
LONG = "\n".join([LINES[0], LINES[5], LINES[4], *FILMED, LINES[1], LINES[2], LINES[3], LINES[6]])
# Seven of them, every one with a film: this is what is looked over.
SEVEN = "\n".join([*LINES[:2], FILMED[0], *LINES[3:6], FILMED[1]])
# The pictures the app tries models with, which anybody may use.
EXAM = pathlib.Path(__file__).resolve().parents[3] / "src/crates/concat-host/assets/exam"
FREE = ("ship", "square", "rocket", "control", "storm", "propeller", "spacewalk", "airfield", "medal", "shuttle", "plane", "speech", "visit", "advert")
SETTINGS = {
    "pixabayKey": "khoa-thu",
    "locale": "vi",
    "footageTongue": "vi",
    "geminiKey": "khoa-thu-khong-that",
    # Khóa mua qua trung gian: cùng máy chủ giả, hỏi qua đường riêng.
    "geminiRelayKey": "khoa-trung-gian-gia",
    "geminiRelayBase": "http://127.0.0.1:8765/v1",
    "geminiRelayHard": "model-viec-kho",
    "footageLooksKept": True,
    "layout": {"width": 1400.0, "height": 900.0, "maximized": False},
}
wrong = []


def say(text):
    print(f"[{time.strftime('%H:%M:%S')}] {text}", flush=True)


def check(good, text):
    say(("ĐẠT   " if good else "HỎNG  ") + text)
    if not good:
        wrong.append(text)
    return good


# ── the window ───────────────────────────────────────────────────────────────


class WindowsScreen:
    def __init__(self):
        import ctypes
        from ctypes import wintypes

        self.c, self.w, self.user = ctypes, wintypes, ctypes.WinDLL("user32", use_last_error=True)
        self.user.SetProcessDPIAware()
        self.hwnd = None

    def larger(self):
        """The runner's screen is 1024 by 768: too small for the window."""
        code = """
        Add-Type @"
        using System; using System.Runtime.InteropServices;
        public class Screen1 {
          [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Ansi)] public struct DM {
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string name; public short v1,v2,size,extra; public int fields;
            public int x,y,o,f; public short c1,c2,c3,c4,c5; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string form;
            public short log; public int bits,w,h,flags,hz,a,b,c,d,e,g,i,j; }
          [DllImport("user32.dll", CharSet=CharSet.Ansi)] public static extern int EnumDisplaySettingsA(string n, int m, ref DM d);
          [DllImport("user32.dll", CharSet=CharSet.Ansi)] public static extern int ChangeDisplaySettingsA(ref DM d, int f);
          public static string Set() { string all = ""; foreach (var one in new int[][]{ new[]{1920,1080}, new[]{1600,1200}, new[]{1600,900} }) {
            var d = new DM(); d.size = (short)Marshal.SizeOf(typeof(DM)); EnumDisplaySettingsA(null, -1, ref d);
            d.w = one[0]; d.h = one[1]; d.fields = 0x180000; int r = ChangeDisplaySettingsA(ref d, 0);
            all += one[0] + "x" + one[1] + ":" + r + " "; if (r == 0) break; } return all; } }
"@
        [Screen1]::Set()
        """.replace("\n        ", "\n")
        done = subprocess.run(["powershell", "-NoProfile", "-Command", code], capture_output=True, text=True)
        time.sleep(3)
        size = self.user.GetSystemMetrics(0), self.user.GetSystemMetrics(1)
        say(f"màn hình {size[0]}x{size[1]} ({done.stdout.strip()} {done.stderr.strip()[:300]})")
        return size

    def find(self, pid):
        found = []
        kind = self.c.WINFUNCTYPE(self.w.BOOL, self.w.HWND, self.w.LPARAM)

        def each(hwnd, _):
            owner = self.w.DWORD()
            self.user.GetWindowThreadProcessId(hwnd, self.c.byref(owner))
            if owner.value == pid and self.user.IsWindowVisible(hwnd):
                box = self.box(hwnd)
                if box[2] - box[0] > 500:
                    found.append(hwnd)
            return True

        self.user.EnumWindows(kind(each), 0)
        self.hwnd = found[0] if found else None
        return self.hwnd is not None

    def box(self, hwnd):
        box = self.w.RECT()
        self.user.GetWindowRect(hwnd, self.c.byref(box))
        return box.left, box.top, box.right, box.bottom

    def place(self):
        self.user.ShowWindow(self.hwnd, 9)
        self.user.SetWindowPos(self.hwnd, 0, 0, 0, 1400, 900, 0x0040)
        self.user.SetForegroundWindow(self.hwnd)
        time.sleep(2)
        origin = self.w.POINT(0, 0)
        self.user.ClientToScreen(self.hwnd, self.c.byref(origin))
        self.at = origin.x, origin.y
        inside = self.w.RECT()
        self.user.GetClientRect(self.hwnd, self.c.byref(inside))
        say(f"cửa sổ {self.box(self.hwnd)}, trong lòng {inside.right}x{inside.bottom} từ {self.at}")

    def click(self, x, y):
        self.user.SetCursorPos(int(self.at[0] + x), int(self.at[1] + y))
        time.sleep(0.4)
        self.user.mouse_event(2, 0, 0, 0, 0)
        time.sleep(0.08)
        self.user.mouse_event(4, 0, 0, 0, 0)
        time.sleep(1)

    def keys(self, *codes):
        for code in codes:
            self.user.keybd_event(code, 0, 0, 0)
            time.sleep(0.05)
        for code in reversed(codes):
            self.user.keybd_event(code, 0, 2, 0)
            time.sleep(0.05)
        time.sleep(1)

    def paste(self, text, out):
        held = out / "kich-ban.txt"
        held.write_text(text, encoding="utf-8")
        subprocess.run(
            ["powershell", "-NoProfile", "-Command", f"Set-Clipboard -Value (Get-Content -Raw -Encoding UTF8 '{held}')"],
            check=True,
        )
        self.keys(0x11, 0x56)

    def save(self):
        self.keys(0x11, 0x53)

    def undo(self):
        self.keys(0x11, 0x5A)

    def wheel(self, x, y):
        self.user.SetCursorPos(int(self.at[0] + x), int(self.at[1] + y))
        self.user.mouse_event(0x0800, 0, 0, -120, 0)
        time.sleep(0.2)

    def picture(self, to):
        from PIL import ImageGrab

        picture = ImageGrab.grab()
        picture.save(to)
        return picture

    def answers(self):
        return not self.user.IsHungAppWindow(self.hwnd)

    def close(self):
        self.user.PostMessageW(self.hwnd, 0x0010, 0, 0)


class LinuxScreen:
    def larger(self):
        return 1500, 950

    def run(self, *args, **more):
        return subprocess.run(["xdotool", *map(str, args)], capture_output=True, text=True, **more)

    def find(self, _):
        self.id = (self.run("search", "--onlyvisible", "--name", ".").stdout.split() or [None])[-1]
        return self.id is not None

    def place(self):
        self.run("windowfocus", self.id)

    def click(self, x, y):
        self.run("mousemove", x, y)
        time.sleep(0.3)
        self.run("click", 1)
        time.sleep(1)

    def paste(self, text, _):
        subprocess.run(["xclip", "-selection", "clipboard", "-i"], input=text.encode(), stdout=subprocess.DEVNULL,
                       stderr=subprocess.DEVNULL, check=True)
        self.run("key", "ctrl+v")
        time.sleep(1)

    def save(self):
        self.run("key", "ctrl+s")
        time.sleep(1)

    def undo(self):
        self.run("key", "ctrl+z")
        time.sleep(1)

    def wheel(self, x, y):
        self.run("mousemove", x, y)
        self.run("click", 5)
        time.sleep(0.2)

    def picture(self, to):
        from PIL import Image

        subprocess.run(["import", "-window", "root", str(to)], check=True)
        return Image.open(to)

    def answers(self):
        return True


# ── what is needed ───────────────────────────────────────────────────────────


def install(setup, out):
    say(f"cài im lặng {setup.name}")
    done = subprocess.run(
        [setup, "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CURRENTUSER", f"/LOG={out / 'cai-dat.log'}"], timeout=600
    )
    check(done.returncode == 0, f"cài xong, mã {done.returncode}")
    exe = pathlib.Path(os.environ["LOCALAPPDATA"]) / "Programs" / "Concat" / "concat.exe"
    check(exe.is_file() and (exe.parent / "ffmpeg.exe").is_file(), f"có concat.exe và ffmpeg.exe ở {exe.parent}")
    return exe


def installed():
    """How many times Windows thinks the app is there."""
    import winreg
    names = []
    for root in (winreg.HKEY_CURRENT_USER, winreg.HKEY_LOCAL_MACHINE):
        try:
            held = winreg.OpenKey(root, r"Software\Microsoft\Windows\CurrentVersion\Uninstall")
        except OSError:
            continue
        for nth in range(winreg.QueryInfoKey(held)[0]):
            try:
                name = winreg.QueryValueEx(winreg.OpenKey(held, winreg.EnumKey(held, nth)), "DisplayName")[0]
            except OSError:
                continue
            # Its name up to version 30, and since.
            if str(name).startswith(("Concat", "HBHStudio")):
                names.append(name)
    return names


def install_over(before, setup, out, screen):
    """The last version with its keys, and this one put over it, the way
    whoever has the app gets the next."""
    say("cài bản trước rồi cài đè")
    exe = install(before, out)
    old = hashlib.sha256(exe.read_bytes()).hexdigest()
    config = pathlib.Path(os.environ["APPDATA"]) / IDENTIFIER
    config.mkdir(parents=True, exist_ok=True)
    kept = config / "settings.json"
    keys = {"geminiKey": "AQ.khoacumot1111", "geminiPaidKey": "AQ.khoacuhai2222", "geminiRelayKey": "sk-gia-cuba3333"}
    kept.write_text(json.dumps({**SETTINGS, **keys}), encoding="utf-8")
    project(out.parent / "thu-lam-cu")
    exe = install(setup, out)
    check(hashlib.sha256(exe.read_bytes()).hexdigest() != old, "cài đè thì app là bản mới")
    names = installed()
    check(len(names) == 1, f"cài đè không thành hai app: {names}")
    links = pathlib.Path(os.environ["APPDATA"]) / "Microsoft" / "Windows" / "Start Menu" / "Programs"
    links = sorted(link.stem for link in links.glob("*.lnk") if link.stem.startswith(("Concat", "HBHStudio")))
    check(names == ["HBHStudio"] and links == ["HBHStudio", "HBHStudio (safe graphics)"], f"tên mới ở mọi chỗ, lối tắt cũ không còn: {links}")
    child, there = opened(screen, exe, ["--project", str(out.parent / "thu-lam-cu")])
    if there:
        screen.picture(out / "0-sau-khi-cai-de.png")
        check(ended(screen, child), "cài đè xong mở được, đóng được")
    elif child.poll() is None:
        child.kill()
    text = read(kept)
    check(there and all(key in text for key in keys.values()), "cài đè xong khóa cũ còn nguyên")
    check((out.parent / "thu-lam-cu" / "project.concat").is_file(), "cài đè xong dự án cũ còn nguyên")
    # What follows is of a machine that has nothing.
    kept.unlink()
    return exe


def media(cutter, folder):
    """A video of ninety seconds with a cut every six, in the two kinds
    YouTube has, its sheet of small pictures, and what is said."""
    folder.mkdir(parents=True, exist_ok=True)
    # Six things that look like nothing of one another, in turn: a scene that
    # looks like one that is up already is not laid.
    looks = ["testsrc2=s=640x360:r=25", "mandelbrot=s=640x360:r=25", "life=s=640x360:r=25:mold=10:ratio=0.3:death_color=#203080:life_color=#ffd060",
             "sierpinski=s=640x360:r=25", "zoneplate=s=640x360:r=25:ku=512:kt=10,drawgrid=w=80:h=72:t=6:c=white", "color=c=#3070c0:s=640x360:r=25,drawgrid=w=106:h=106:t=14:c=orange"]
    source = (";".join(f"{look},trim=duration=6,setpts=PTS-STARTPTS,format=yuv420p[a{n}]" for n, look in enumerate((looks * 3)[:15]))
              + ";" + "".join(f"[a{n}]" for n in range(15)) + "concat=n=15,scale={}")
    sound = ["-f", "lavfi", "-i", "sine=f=330:d=90:r=48000"]
    makes = [
        ["-f", "lavfi", "-i", source.format("1920:1080"), "-c:v", "libopenh264", "-b:v", "4M", "-pix_fmt", "yuv420p",
         "-g", "50", "-movflags", "+faststart", "hinh1080.mp4"],
        ["-f", "lavfi", "-i", source.format("2560:1440"), "-c:v", "libvpx-vp9", "-deadline", "realtime", "-cpu-used", "8",
         "-row-mt", "1", "-b:v", "5M", "-pix_fmt", "yuv420p", "-g", "125", "-cues_to_front", "1", "hinh1440.webm"],
        # The libraries': one shorter than what is said over it, one longer.
        ["-f", "lavfi", "-i", "testsrc=s=1920x1080:r=25:d=5", "-c:v", "libopenh264", "-b:v", "3M", "-pix_fmt", "yuv420p", "ngan.mp4"],
        ["-f", "lavfi", "-i", "smptehdbars=s=1920x1080:r=25:d=30", "-c:v", "libopenh264", "-b:v", "3M", "-pix_fmt", "yuv420p", "dai.mp4"],
        [*sound, "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart", "tieng.m4a"],
        [*sound, "-c:a", "libopus", "-b:a", "128k", "tieng.webm"],
        ["-f", "lavfi", "-i", source.format("1920:1080"), "-vf", "fps=0.5,scale=320:180,tile=3x3", "to%d.jpg"],
        # The papers': one that covers the frame, one that stands on itself, one too small.
        ["-f", "lavfi", "-i", "mandelbrot=s=3000x2000", "-frames:v", "1", "-q:v", "2", "anh1.jpg"],
        ["-f", "lavfi", "-i", "mandelbrot=s=1200x1700:start_scale=1", "-frames:v", "1", "-q:v", "2", "anh2.jpg"],
        ["-f", "lavfi", "-i", "mandelbrot=s=640x400", "-frames:v", "1", "anh3.jpg"],
        # Two that are of something: the small model here looks at them, and what is drawn is no handshake.
        ["-i", str(EXAM / "shake.jpg"), "-vf", "scale=3000:-2", "-q:v", "2", "anh4.jpg"],
        # The free library's: none like another.
        *(["-i", str(EXAM / f"{name}.jpg"), "-vf", "scale=3000:-2", "-q:v", "3", f"kho{n}.jpg"] for n, name in enumerate(FREE)),
        ["-i", str(EXAM / "accord.jpg"), "-vf", "crop=512:264:0:10,scale=3000:-2", "-q:v", "2", "anh5.jpg"],
    ]
    for args in makes:
        begun = time.time()
        done = subprocess.run([cutter, "-hide_banner", "-loglevel", "error", "-y", *args], cwd=folder,
                              capture_output=True, text=True, errors="replace")
        if done.returncode:
            sys.exit(f"không tạo được video thử {args[-1]}: {done.stderr[-1500:]}")
        say(f"tạo {args[-1]} trong {time.time() - begun:.0f} giây")
    said = [{"tStartMs": at * 1000, "dDurationMs": 5000, "segs": [{"utf8": "đoàn Nhật Bản thăm Việt Nam ký kết hợp tác"}]}
            for at in range(0, 90, 6)]
    (folder / "loi.json").write_text(json.dumps({"events": said}), encoding="utf-8")


def stand_in(tools):
    """yt-dlp's stand-in where the app keeps its own, looked at just now."""
    tools.mkdir(parents=True, exist_ok=True)
    script = HERE / "ytdlp_gia.py"
    if WINDOWS:
        code = tools / "gia.cs"
        code.write_text(
            "using System; using System.Diagnostics; class Gia { static int Main(string[] all) {\n"
            f'var start = new ProcessStartInfo(@"{sys.executable}", "\\"{str(script).replace(chr(92), "/")}\\" \\"" + all[all.Length - 1] + "\\"");\n'
            "start.UseShellExecute = false; var one = Process.Start(start); one.WaitForExit(); return one.ExitCode; } }\n",
            encoding="utf-8",
        )
        maker = r"C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
        subprocess.run([maker, "/nologo", f"/out:{tools / 'yt-dlp.exe'}", str(code)], check=True)
        (tools / "deno.exe").write_bytes(b"not asked for anything")
    else:
        (tools / "yt-dlp").write_text(f"#!/bin/sh\nexec {sys.executable} {script} \"$@\"\n")
        (tools / "yt-dlp").chmod(0o755)
        (tools / "deno").touch()
    (tools / "yt-dlp.sha256").write_text("0" * 64)


def claude(folder):
    """Claude Code's stand-in, in a folder with marks in its name."""
    home = folder / "Máy của tôi"
    home.mkdir(parents=True, exist_ok=True)
    script = HERE / "claude_gia.py"
    if WINDOWS:
        program, code = home / "claude.exe", home / "gia.cs"
        code.write_text(
            "using System; using System.Diagnostics; class Gia { static int Main(string[] all) {\n"
            f'var line = "\\"{str(script).replace(chr(92), "/")}\\""; foreach (var one in all) line += " \\"" + one + "\\"";\n'
            f'var start = new ProcessStartInfo(@"{sys.executable}", line);\n'
            "start.UseShellExecute = false; var it = Process.Start(start); it.WaitForExit(); return it.ExitCode; } }\n",
            encoding="utf-8",
        )
        maker = r"C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
        subprocess.run([maker, "/nologo", f"/out:{program}", str(code)], check=True)
    else:
        program = home / "claude"
        program.write_text(f"#!/bin/sh\nexec {sys.executable} {script} \"$@\"\n")
        program.chmod(0o755)
    return program


def project(folder):
    folder.mkdir(parents=True)
    frame = {"width": 1920, "height": 1080, "rate": {"num": 30, "den": 1}}
    empty = {
        "concat-project": 1,
        "mint": {"0": 5},
        "view": {"showing": "tl1", "tabs": ["tl1"]},
        "media": {},
        "sequences": {"tl1": {"name": "Timeline 1", "frame": frame}},
        "lanes": {f"t{n}": {"sequence": "tl1", "order": order} for n, order in zip(range(2, 6), "irvx")},
        "items": {},
    }
    video = {"width": 1920, "height": 1080, "rateNum": 30, "rateDen": 1}
    meta = {"concat": "0.2.14", "name": folder.name, "video": video}
    (folder / "concat.json").write_text(json.dumps(meta), encoding="utf-8")
    (folder / "project.concat").write_text(json.dumps(empty), encoding="utf-8")


def newest(logs):
    all_of = sorted(glob.glob(str(logs / "concat-*.log")), key=os.path.getmtime)
    return pathlib.Path(all_of[-1]) if all_of else None


def read(path):
    return path.read_text(encoding="utf-8", errors="replace") if path and path.is_file() else ""


def colours(picture, box):
    return len(set(picture.convert("RGB").crop(box).resize((60, 40)).tobytes()[::3]))


def opened(screen, exe, args, more=None):
    child = subprocess.Popen([exe, *args], env={**os.environ, **(more or {})}, stdout=subprocess.DEVNULL,
                             stderr=subprocess.DEVNULL)
    for _ in range(60):
        time.sleep(1)
        if child.poll() is not None:
            check(False, f"app tắt ngay khi mở, mã {child.returncode}")
            return child, False
        if screen.find(child.pid):
            time.sleep(6)
            screen.find(child.pid)
            screen.place()
            return child, True
    check(False, "sau 60 giây không thấy cửa sổ app")
    return child, False


def ended(screen, child):
    if not WINDOWS:
        # No window manager to ask it by.
        child.terminate()
        child.wait()
        return True
    screen.close()
    try:
        child.wait(25)
        return True
    except subprocess.TimeoutExpired:
        child.kill()
        child.wait()
        return False


def out_by_the_x(screen, child, out, logs):
    """The window's own X, which is there on Windows alone: from a project to
    the launch screen, and from there out of the app."""
    left, _, right, _ = screen.box(screen.hwnd)
    at = right - left - 23, 16
    screen.click(*at)
    check(until(lambda: "out of the project, to the launch screen" in read(newest(logs)), 20), "bấm X trong dự án thì về trang chủ")
    time.sleep(2)
    screen.picture(out / "8-bam-x-ve-trang-chu.png")
    check(child.poll() is None, "bấm X trong dự án không tắt app")
    screen.click(*at)
    try:
        child.wait(25)
        return check(True, "bấm X ở trang chủ thì tắt app")
    except subprocess.TimeoutExpired:
        child.kill()
        child.wait()
        return check(False, "bấm X ở trang chủ thì tắt app")


# ── the trial ────────────────────────────────────────────────────────────────


def main():
    said = argparse.ArgumentParser()
    said.add_argument("--setup", type=pathlib.Path)
    said.add_argument("--exe", type=pathlib.Path)
    said.add_argument("--before", type=pathlib.Path, help="the installer of the last version, to put this one over it (Windows)")
    said.add_argument("--out", type=pathlib.Path, required=True)
    said.add_argument("--minutes", type=float, default=12)
    said.add_argument("--bad-day", action="store_true", help="only a long narration, with a shop that is slow again and again")
    said.add_argument("--go-on", action="store_true", help="only a run that is stopped and gone on with, again and again")
    said.add_argument("--review", action="store_true", help="only a narration that is looked over by Claude's stand-in and mended")
    said.add_argument("--needs", action="store_true", help="only the table of what each sentence needs")
    said = said.parse_args()
    # On Windows the app keeps what it has where the user's own is: this
    # writes settings over it, and is for GitHub's throwaway machines alone.
    if WINDOWS and os.environ.get("GITHUB_ACTIONS") != "true":
        sys.exit("Chỉ chạy trên máy của GitHub: bài thử ghi đè cài đặt và khóa của Concat trên máy này.")
    out = said.out.resolve()
    shutil.rmtree(out, ignore_errors=True)
    out.mkdir(parents=True)
    screen = WindowsScreen() if WINDOWS else LinuxScreen()
    screen.larger()

    if said.setup and said.before:
        exe = install_over(said.before.resolve(), said.setup.resolve(), out, screen)
    else:
        exe = install(said.setup.resolve(), out) if said.setup else said.exe.resolve()
    if not exe.is_file():
        return
    if WINDOWS:
        config = pathlib.Path(os.environ["APPDATA"]) / IDENTIFIER
        data = pathlib.Path(os.environ["LOCALAPPDATA"]) / IDENTIFIER
        cutter = exe.parent / "ffmpeg.exe"
    else:
        config = data = exe.parent / "portable"
        # What an earlier trial here drew would be taken as it is, and nothing drawn.
        for kind in ("Tấm chữ*", "127.0.0.1*", "* [[]b?????????? *"):
            for old in (data / "footage" / "youtube").glob(kind):
                old.unlink()
        # Nor is what it learnt of the shop to be known on the first day.
        # There is one for each shop, and that of the one in use.
        for known in config.glob("shop*.json"):
            known.unlink()
        cutter = shutil.which("ffmpeg")
    logs = data / "logs"
    work = out.parent / "thu-lam"
    shutil.rmtree(work, ignore_errors=True)
    # There while the trial has the network gone.
    os.environ["CONCAT_NETWORK_TEST_FILE"] = str(out.parent / "mat-mang.txt")
    pathlib.Path(os.environ["CONCAT_NETWORK_TEST_FILE"]).unlink(missing_ok=True)

    try:
        say("mở app lần đầu, chưa có cài đặt gì")
        child, there = opened(screen, exe, [])
        if there:
            seen = screen.picture(out / "1-mo-lan-dau.png")
            check(colours(seen, (0, 0, 1000, 700)) > 8, "cửa sổ có hình, không trắng trơn")
            check(screen.answers(), "cửa sổ trả lời")
            check(ended(screen, child), "đóng app được")
        elif child.poll() is None:
            child.kill()

        (work / "youtube").mkdir(parents=True, exist_ok=True)
        # Nothing is looked for there: the films take a minute to make.
        if not said.needs:
            media(cutter, work / "youtube")
        stand_in(data / "tools")
        may_chu_gia.files(str(work / "youtube"), 8770)
        may_chu_gia.gemini(8765, str(out / "gemini-gia.log"))
        config.mkdir(parents=True, exist_ok=True)
        (config / "settings.json").write_text(json.dumps(SETTINGS), encoding="utf-8")
        if said.go_on:
            goes_on(screen, exe, work, out, logs, said.minutes)
            return
        if said.needs:
            needed(screen, exe, work, out, logs)
            return
        if said.review:
            reviewed(screen, exe, work, out, logs, config, said.minutes)
            return
        if not said.bad_day:
            hears(exe, work, out)
        if said.bad_day:
            bad_day(screen, exe, work, out, logs, config, said.minutes)
            return
        where = work / "bai-thu"
        project(where)

        say("mở dự án thử")
        if not run(screen, exe, where, out, logs, said.minutes, ""):
            return
        first = re.search(r" gemini     (.*) answered in \d+ s, (\w+)", read(newest(logs)))
        check(first and first[1].startswith("model-viec-kho") and first[2] == "Deep", f"model việc khó đọc và tách kịch bản ({first and first[1]})")
        results(where, cutter)
        text = read(newest(logs))
        journal(text)
        check("chosen for as version 31 did" in text and "block 1 (" not in text, "mặc định: chia bài và chọn cảnh theo cách bản 31")
        kept_looks(data)
        check("words bottom 14 %" in text, "đọc ra dải chữ người khác chèn lên hình để cắt đi")
        check(re.search(r"tell the same story", text), "tìm được video của kênh khác kể cùng chuyện")
        told = re.search(r"(\d+) of (\d+) passages are told in (\d+) videos too", text)
        check(told and int(told[1]) > 0, f"so ý với phụ đề của họ: {told[0] if told else 'không có'}")

        say("làm bài thứ hai cùng chủ đề, tích chia bài theo chuyện: video đã xem thì không xem lại")
        kept = json.loads(read(config / "settings.json"))
        (config / "settings.json").write_text(json.dumps({**kept, "footageByStory": True}), encoding="utf-8")
        before = read(out / "gemini-gia.log").count("WATCH")
        again = work / "bai-hai"
        project(again)
        if run(screen, exe, again, out, logs, said.minutes, "-bai-hai", first="CUT"):
            text = read(newest(logs))
            by_story(text, read(out / "gemini-gia.log"), data)
            known = re.findall(r"(\d+) of \d+ videos known from before", text)
            more = read(out / "gemini-gia.log").count("WATCH") - before
            # Nothing is known where nothing had to be watched: the libraries
            # and the same story elsewhere were enough, or it was turned away.
            had = len(re.findall(r"WATCH$", read(out / "gemini-gia.log"), re.M)) - more
            check(any(int(one) for one in known) or had <= 0, f"nhớ video đã xem {known}, xem thêm {more} lượt")
            journal(text)

        (config / "settings.json").write_text(json.dumps(kept), encoding="utf-8")

        say("bài thứ ba: dán bảng đã tách sẵn, có cột loại hình")
        table = work / "bai-ba"
        project(table)
        before = read(out / "gemini-gia.log").count("SCENES")
        may_chu_gia.BUSY["left"] = 12
        may_chu_gia.SLOW["left"] = 1
        (config / "settings.json").write_text(json.dumps({**kept, "footageChannels": ["@kenhyeuthich"]}), encoding="utf-8")
        if run(screen, exe, table, out, logs, said.minutes, "-bai-ba", LONG, "PLAN"):
            # How often it asks before it goes on without is its own affair;
            # that it was busy to the last, and was gone on without, is not.
            check(may_chu_gia.BUSY["left"] < 12 and "who tells the same story is not told: Busy" in read(newest(logs)), "có lúc Gemini báo bận mà bài vẫn làm đến hết")
            check(read(out / "gemini-gia.log").count("SCENES") == before, "bảng tách sẵn thì không nhờ Gemini chia lại")
            asked = read(work / "bao.log")
            check("cảng Cát Lái" in asked and "bai-dan-tri" in asked, "hỏi báo Việt Nam và mở bài lấy ảnh")
            check("phim japanese yen banknotes" in read(work / "pixabay.log").lower(), "vật thì tìm ở Pixabay")
            check("phim cat lai" not in read(work / "pixabay.log").lower(), "nơi có tên thì không lấy phim Pixabay")
            files = [file.name for file in (table / "footage").glob("*.mp4")]
            # Coloured bars are no banknotes: where the small model is here by
            # now it says so, and the film is rightly not laid.
            told = "is nothing like" in read(newest(logs))
            check(any("Ảnh" in name for name in files) and (told or any("Pixabay" in name for name in files)), f"có cảnh từ ảnh và từ Pixabay{' (AI trên máy loại phim sọc màu)' if told else ''}: {files}")
            text = read(newest(logs))
            check(re.search(r"passage \d+: drawn here, Said", text) and re.search(r"s of Said", text), "có tấm chữ ghi con số")
            check(re.search(r"drawn here, Said.*over \[\"", text), "tấm chữ nằm trên một tấm ảnh")
            ours = re.search(r"kênh yêu thích: dùng (\d+) cảnh, loại (\d+); kênh ngoài: dùng (\d+) cảnh, loại (\d+)", text)
            check(ours and int(ours[1]) > 0, f"kênh yêu thích đi trước và có cảnh được dùng: {ours[0] if ours else 'không có bảng kênh'}")
            check(re.search(r"of Kênh yêu thích thử \(yêu thích\)", text), "nhật ký ghi tên kênh của từng cảnh")
            check("Moving(Place" not in text, "chữ khoét ảnh không được vẽ nữa, dù AI có xin")
            check(re.search(r"trung gian gemini-3\.8-flash: \d+ questions", text), "khóa trung gian được dùng, đếm riêng")
            check("is steered" in text and "it is of" in text, "đạo diễn đọc cả bài và đổi hình đoạn mở đầu")
            check(re.search(r"model-viec-kho, passed on, answered in \d+ s, Deep, \d+ tokens read", text), "model việc khó nhận câu đạo diễn, có ghi giây và token")
            check(not re.search(r"model-viec-kho, passed on, answered in \d+ s, (Light|Rather|Heavy|Chosen)", text), "model việc khó không làm việc thường")
            slow = re.search(r"gemini-3\.8-flash, passed on, gave nothing in \d{2,3} s, (\w+): Busy", text)
            after = text[slow.end():] if slow else ""
            check(slow and re.search(r"gpt-6-luna, passed on, answered in \d+ s, " + slow[1], after), "model chậm một câu thì app chuyển ngay sang model sau, không dừng bài")
            check("gemini-3.1-pro" not in text, "không gọi bản Pro cũ nữa")
            check("questions are passed on as OpenAi has them" in text, "khóa trung gian được hỏi đúng kiểu shop hướng dẫn")
            check(re.search(r" gemini-3\.8-flash: \d+ questions, \d+ tokens read", text) and "in all $" in text, "có đếm token và tiền Gemini")
            check(re.search(r"passage \d+: a paper, ", text) and re.search(r"s of Page", text), "có trang báo bôi vàng")
            near = [float(one) for one in re.findall(r"is gone near to, ([\d.]+) times", text)]
            check(near and min(near) >= 1.4, f"trang báo lại gần câu bôi vàng {near} lần")
            check(re.search(r"looked for by what says the same", text) and re.search(r"s of Struck", text), "câu không quay được: ảnh nói cùng ý, gạch chéo đỏ")
            shares(text, 1)
            struck = [file for file in (table / "footage").glob("*.mp4") if re.search(r" \[b\w{10} ", file.name) and not file.name.startswith(("Tấm chữ", "127.0.0.1"))]
            for kind, at, made in (("chu", 3, next((table / "footage").glob("Tấm chữ*.mp4"), None)),
                                   ("bao", 5, next((table / "footage").glob("127.0.0.1*.mp4"), None)),
                                   ("gach-cheo", 3, next(iter(struck), None))):
                if check(made, f"có tệp cảnh {kind}"):
                    subprocess.run([cutter, "-y", "-loglevel", "error", "-ss", str(at), "-i", made, "-frames:v", "1", out / f"5-{kind}.png"], check=False)
            journal(text)

        (config / "settings.json").write_text(json.dumps(kept), encoding="utf-8")

        say("bài thứ tư: có tấm chữ động, nhìn ảnh qua tên một nơi")
        moves = work / "bai-bon"
        project(moves)
        out_of_reach(logs)
        if run(screen, exe, moves, out, logs, said.minutes, "-bai-bon", LONG.replace("\nCả hai bên", "\nỞ Đà Nẵng, cả hai bên"), "PLAN"):
            text = read(newest(logs))
            check("there is none, and it is waited for" in text and "it is back after" in text, "rớt mạng giữa chừng thì chờ, có lại thì làm tiếp")
            check("would not be cut" not in text and "nothing will do" not in text, "rớt mạng không làm mất cảnh nào")
            check(re.search(r"all of it done in \d+ s", text), "ghi thời gian làm xong vào nhật ký")
            told = read(moves / "bao-cao-chon-canh.txt")
            check(re.search(r"\d\d:\d\d \d\d/\d\d/\d{4}", told), "báo cáo có giờ hoàn thành")
            check(re.search(r"passage \d+: drawn here, Moving\(Beats", text), "chọn tấm chữ động")
            check(re.search(r"s of Moving\(Beats", text) and "does not move" not in text, "tấm chữ động vẽ được, không rơi về kiểu đứng yên")
            made = next((moves / "footage").glob("Tấm chữ*.mp4"), None)
            if check(made, "có tệp cảnh chữ động"):
                subprocess.run([cutter, "-y", "-loglevel", "error", "-ss", "3", "-i", made, "-frames:v", "1", out / "5-chu-dong.png"], check=False)
            journal(text)

        goes_on(screen, exe, work, out, logs, said.minutes)
        shop_days(screen, exe, work / "bai-ba", out, logs, config)
        reviewed(screen, exe, work, out, logs, config, said.minutes)
        # The last of all: what opens the table may stand over the app.
        needed(screen, exe, work, out, logs)
    finally:
        for log in glob.glob(str(logs / "*.log")):
            shutil.copy(log, out)


def by_story(text, asked, data):
    """It was cut where what is to be seen changes, and judged by that."""
    blocks = len(re.findall(r"block \d+ \(", text))
    check(blocks >= 3, f"chia bài theo chuyện: {blocks} khối")
    check("it was cut wrong" in text and len(re.findall(r"\bCUT\b", asked)) >= 2, "AI chia thiếu đoạn cuối thì hỏi lại một lần")
    check("the whole looked over by" in text, "đã duyệt lại cả bài")
    check("cut at its sentences, as before" not in text, "không phải quay về cách chia cũ")
    check("chosen for by story" in text and re.search(r"step [AB]\b", text), "cảnh được soát theo mức hình")
    check(any(one["block"] for one in kept_looks(data)), "hình đã soát có ghi mức A/B/C để chấm lại")


def out_of_reach(logs):
    """The network goes for half a minute, once the next run has its plan."""
    sign = pathlib.Path(os.environ["CONCAT_NETWORK_TEST_FILE"])
    before = set(logs.glob("*.log"))

    def goes():
        fresh = lambda: "".join(read(one) for one in set(logs.glob("*.log")) - before)
        if until(lambda: "planned by" in fresh(), 300):
            sign.write_text("", encoding="utf-8")
            until(lambda: "it is waited for" in fresh(), 60)
            time.sleep(30)
            sign.unlink()

    threading.Thread(target=goes, daemon=True).start()


def kept_looks(data):
    """What was looked over last, with its pictures."""
    kept = sorted((data / "soat-hinh").glob("*/soat.jsonl"))
    lines = [json.loads(line) for line in read(kept[-1]).splitlines()] if kept else []
    check(lines and all((kept[-1].parent / one["picture"]).is_file() for one in lines), f"lưu {len(lines)} hình đã soát, kèm lời chấm")
    return lines


def hears(exe, work, out):
    """The Vietnamese recogniser listens where the app listens, in a process
    of its own, with its files in a folder whose name has marks on it. Both
    files are fetched from where the app fetches them, and must be the very
    ones it names."""
    say("nghe tiếng Việt bằng TinyASR, thư mục có dấu")
    crate = pathlib.Path(__file__).resolve().parents[3] / "src/crates/concat-speech"
    code = (crate / "src/tinyasr.rs").read_text(encoding="utf-8")
    known = re.findall(r'id: "([^"]+)",\s*upstream: "([^"]+)",\s*bytes: [\d_]+,\s*sha256: "(\w{64})"', code)
    data = work / "máy của tôi" / "dữ liệu"
    home = data / "whisper-models" / "tinyasr"
    pack = home / "tinyasr-vi"
    lengths = {}
    for name, url, digest in known:
        for again in range(4):
            try:
                packed = urllib.request.urlopen(url, timeout=60).read()
                break
            except OSError as error:
                say(f"    tải {name} lần {again + 1}: {error}")
                time.sleep(5)
        else:
            check(False, f"tải được {name}")
            return
        if not check(hashlib.sha256(packed).hexdigest() == digest, f"{name} đúng tệp app đã ghi"):
            return
        to = home / "silero_vad.onnx" if "silero" in name else pack / digest[:16] / "model.tzf"
        to.parent.mkdir(parents=True, exist_ok=True)
        plain = gzip.decompress(packed)
        to.write_bytes(plain)
        lengths[name] = (digest, len(plain))
    digest, length = lengths["tinyasr-vi.tzf.gz"]
    (pack / "state.json").write_text(
        json.dumps({"now": {"commit": "thu", "sha256": digest, "length": length, "day": 1}}), encoding="utf-8")
    sound = work / "máy của tôi" / "giọng đọc.mp3"
    shutil.copy(crate / "assets/tinyasr/vi.mp3", sound)
    order = {"config": str(data), "data": str(data), "request": {
        "path": str(sound), "audioStream": None, "sourceStart": 0.0, "window": 75.5,
        "modelId": "tinyasr-vi", "language": "vi"}}

    def words(text):
        return re.findall(r"\w+", text.lower())

    said = json.loads((crate / "assets/tinyasr/vi.json").read_text(encoding="utf-8"))
    right = {word for one in said for word in words(one[1])}
    # As the machine has it, and as an older one would: which kernels are
    # used is the library's to pick, and TINYASR_X86 picks for it.
    for kind in ("", "avx2"):
        begun = time.time()
        with (out / f"tinyasr{kind}.log").open("wb") as log:
            child = subprocess.Popen([str(exe), "--worker", "transcribe"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                     stderr=log, env={**os.environ, "TINYASR_X86": kind} if kind else None)
            child.stdin.write((json.dumps(order) + "\n").encode())
            child.stdin.flush()
            stop = threading.Timer(300, child.kill)
            stop.start()
            # Its standard input stays open: closed, it takes the app for gone.
            lines = [json.loads(line) for line in child.stdout if line.strip().startswith(b"{")]
            child.wait()
            stop.cancel()
        kind = kind or "như máy có"
        done = [line["done"] for line in lines if "done" in line]
        if not check(done, f"TinyASR nghe xong ({kind}), mã {child.returncode}{'' if done else f': {lines[-1:]}'}"):
            return
        heard = [word for line in done[0] for word in words(line["text"])]
        known_words = sum(word in right for word in heard)
        say(f"    {len(heard)} từ sau {time.time() - begun:.0f} giây: {' '.join(heard)[:120]}")
        check(len(heard) > 100 and known_words >= len(heard) * 0.8, f"{known_words}/{len(heard)} từ nghe ra có trong lời đọc")
        check(all(line["words"] for line in done[0]), "từng từ có giờ riêng")


def run(screen, exe, where, out, logs, minutes, name, script=SCRIPT, first="TOPICS"):
    """Opens the project at `where` and has the script shown in it."""
    env = {"CONCAT_GEMINI_TEST_SERVER": "http://127.0.0.1:8765", "CONCAT_PRESS_TEST_SERVER": "http://127.0.0.1:8770"}
    asked = len(read(out / "gemini-gia.log"))
    child, there = opened(screen, exe, ["--project", str(where)], env)
    if not there:
        child.poll() is None and child.kill()
        return False
    time.sleep(5)
    screen.click(119, 66)
    screen.click(60, 160)
    screen.click(60, 160)
    screen.click(230, 250)
    screen.paste(script, out)
    screen.picture(out / f"2-dan-kich-ban{name}.png")
    screen.click(230, 378)
    time.sleep(4)
    screen.picture(out / f"3-dang-tim{name}.png")
    begun = time.time()
    if not check(until(lambda: first in read(out / "gemini-gia.log")[asked:], 40), "bấm nút, app hỏi Gemini"):
        return False
    follow(screen, child, out, logs, begun, minutes)
    screen.save()
    time.sleep(3)
    seen = screen.picture(out / f"4-xong{name}.png")
    check(colours(seen, (400, 120, 1040, 470)) > 20, "khung xem trước có hình")
    check(child.poll() is None, "app còn chạy")
    return check(ended(screen, child), "đóng app được sau khi chạy xong")


SETTLED = r"passage (\d+): (?:\S+ at |a library's film|drawn here|shown by |a paper,)"


def goes_on(screen, exe, work, out, logs, minutes):
    """Stopped at one stage after another, the app killed each time, and gone
    on with: nothing found is lost, nothing is laid twice, and what the user
    changed by hand stays as they have it."""
    say("dừng ở từng chặng, tắt ngang app, mở lại rồi bấm Tiếp tục")
    env = {"CONCAT_GEMINI_TEST_SERVER": "http://127.0.0.1:8765", "CONCAT_PRESS_TEST_SERVER": "http://127.0.0.1:8770"}
    where = work / "bai-tiep"
    project(where)
    asked = lambda: read(out / "gemini-gia.log")
    script = lambda: json.loads(read(where / "footage" / "script.json") or "{}")
    timeline = lambda: json.loads(read(where / "project.concat")).get("items", {})
    begun = len(asked())
    pasted, held, theirs = False, {}, None
    # While it is planned, with one scene there, and with most of them.
    for nth, (stage, there_yet) in enumerate((
        ("đang lập kế hoạch", lambda text: "PLAN" in asked()[begun:]),
        ("mới có cảnh đầu", lambda text: len(set(re.findall(SETTLED, text))) >= 1 and "on the timeline" in text),
        ("đã có vài cảnh nữa", lambda text: len(set(re.findall(SETTLED, text))) >= 2),
        ("đến hết", None),
    )):
        child, there = opened(screen, exe, ["--project", str(where)], env)
        if not there:
            child.poll() is None and child.kill()
            return
        time.sleep(5)
        screen.click(119, 66)
        screen.click(60, 160)
        screen.click(60, 160)
        # Cut into passages it is above them, beside the one that mends the words.
        button = (273, 114)
        if not pasted:
            button = (230, 378)
            screen.click(230, 250)
            screen.paste(LONG, out)
            pasted = True
        screen.picture(out / f"7-tiep-{nth}-mo.png")
        since = len(asked())
        screen.click(*button)
        if not check(until(lambda: len(asked()) > since, 60), f"bấm nút thì làm ({stage})"):
            child.kill()
            return
        if there_yet is None:
            follow(screen, child, out, logs, time.time(), minutes)
        else:
            check(until(lambda: there_yet(read(newest(logs))), 240), f"tới chặng: {stage}")
            screen.click(273, 114)
            time.sleep(12)
        screen.picture(out / f"7-tiep-{nth}-dung.png")
        # As when the machine goes off: nothing is asked of the app.
        child.kill()
        child.wait()
        text, now = read(newest(logs)), timeline()
        journal(text, whole=False)
        if nth > 1:
            check(re.search(r"passages are taken up where they were left", text), "đoạn dang dở được làm tiếp, không làm lại từ đầu")
        check(all(one in now for one in held), f"cảnh đã xếp còn nguyên sau khi làm tiếp: {len(held)} trước, {len(now)} sau")
        spans = sorted((one["lane"], one["start"], one["start"] + one["len"]) for one in now.values())
        over = [(a, b) for a, b in zip(spans, spans[1:]) if a[0] == b[0] and b[1] < a[2] or a[1:] == b[1:]]
        check(not over, f"không cảnh nào xếp đôi {over[:2] if over else ''}")
        if theirs:
            check(now.get(theirs[0]) == theirs[1], "cảnh người dùng sửa tay còn đúng như họ sửa")
        marked = {one for passage in script().get("passages", []) for one, _ in passage.get("items", [])}
        check(marked | ({theirs[0]} if theirs else set()) >= set(now), "kịch bản nhớ đủ các cảnh trên dòng thời gian")
        if now and theirs is None and there_yet is not None:
            # Changed by the user: a second shorter.
            name = min(now, key=lambda one: now[one]["start"])
            made = json.loads(read(where / "project.concat"))
            made["items"][name]["len"] = int(made["items"][name]["len"] * 0.8)
            (where / "project.concat").write_text(json.dumps(made), encoding="utf-8")
            theirs = name, made["items"][name]
        held = {one for one in timeline()}
    done = [passage for passage in script()["passages"] if passage.get("scenes") or passage.get("item")]
    check(len(done) == len(script()["passages"]), f"{len(done)}/{len(script()['passages'])} đoạn có cảnh sau bốn lượt")
    say(f"    kế hoạch hỏi {asked()[begun:].count('PLAN')} lần, tách bài {asked()[begun:].count('SCENES')} lần")


# Where the button is once the page is at its end; a line of the words under it
# more or less on another system puts it a little higher or lower.
NEEDS_AT = (139, 156, 122, 173)


def needed(screen, exe, work, out, logs):
    """A table of what each sentence needs, and nothing looked for or cut."""
    say("bấm Xem bảng hình cần tìm: lập bảng, không tìm, không cắt")
    where = work / "Bài bảng"
    project(where)
    env = {"CONCAT_GEMINI_TEST_SERVER": "http://127.0.0.1:8765", "CONCAT_PRESS_TEST_SERVER": "http://127.0.0.1:8770"}
    child, there = opened(screen, exe, ["--project", str(where)], env)
    if not there:
        child.poll() is None and child.kill()
        return
    try:
        time.sleep(5)
        screen.click(119, 66)
        screen.click(60, 160)
        screen.click(60, 160)
        screen.click(230, 250)
        screen.paste(SEVEN, out)
        for _ in range(40):
            screen.wheel(230, 500)
        time.sleep(1)
        screen.picture(out / "10-truoc-bang.png")
        table = where / "bang-hinh-can-tim.html"
        questions = lambda: len(read(out / "gemini-gia.log").splitlines())
        before = questions()
        for y in NEEDS_AT:
            screen.click(230, y)
            # Once it is at it, another press would stop it.
            if until(lambda: table.is_file() or questions() > before, 10):
                break
        if not check(until(table.is_file, 60), "có tệp bảng cạnh dự án"):
            screen.picture(out / "10-khong-bang.png")
            return
        time.sleep(2)
        screen.picture(out / "10-co-bang.png")
        page, text = read(table), read(newest(logs))
        shutil.copy(table, out)
        plain = " ".join(re.sub(r"<[^>]+>", " ", page).split())
        lost = [line for line in SEVEN.splitlines() if line.strip() and " ".join(line.split("|")[0].split()[:6]) not in plain]
        check(not lost, f"bảng có đủ mọi câu, thiếu: {lost}")
        words = [cell.strip() for line in SEVEN.splitlines() for cell in line.split("|")[2:3] if cell.strip()]
        check(words and not any(word in plain for word in words), "từ khóa của bảng tách sẵn không lẫn vào lời đọc")
        check("Các bậc hình" in page and "Đúng sự kiện" in page, "mỗi câu có loại và các bậc")
        check("đổi từ Tự do" in page, "câu có con số mà AI xếp tự do thì máy đổi lại")
        check("needs Figures" in text or "needs Person" in text, "nhật ký ghi từng câu cần gì")
        check("shown by " not in text and not list((where / "footage").glob("*.mp4")), "chưa tìm, chưa cắt cảnh nào")
    finally:
        ended(screen, child)


def reviewed(screen, exe, work, out, logs, config, minutes):
    """Laid, looked over by itself, and what is condemned replaced in one step;
    then the plan is spent, and then it is stopped while it hangs."""
    say("Claude giả soát bài: chê hai đoạn, app tự tìm cảnh khác")
    where = work / "Bài soát"
    project(where)
    (config / "settings.json").write_text(json.dumps({**SETTINGS, "claudeJoined": True}), encoding="utf-8")
    env = {"CONCAT_GEMINI_TEST_SERVER": "http://127.0.0.1:8765", "CONCAT_PRESS_TEST_SERVER": "http://127.0.0.1:8770",
           "CONCAT_CLAUDE_TEST_PROGRAM": str(claude(work)), "CLAUDE_GIA": str(out)}
    does = lambda **what: (out / "claude-cham.json").write_text(json.dumps(what), encoding="utf-8")
    script = lambda: json.loads(read(where / "footage" / "script.json") or "{}")
    timeline = lambda: json.loads(read(where / "project.concat")).get("items", {})
    places = lambda: sorted((one["lane"], one["start"], one["len"], one["name"]) for one in timeline().values())
    # 4 of 7 are good: 57 %. The fifth is wrong too, but only the gravest are
    # done something about where it is not under the level.
    does(replace={"2": 3, "6": 1}, look={"5": 1})
    child, there = opened(screen, exe, ["--project", str(where)], env)
    if not there:
        child.poll() is None and child.kill()
        return
    try:
        time.sleep(5)
        screen.click(119, 66)
        screen.click(60, 160)
        screen.click(60, 160)
        screen.click(230, 250)
        screen.paste(SEVEN, out)
        screen.click(230, 378)
        log = lambda: read(newest(logs))
        if not check(until(lambda: "passages are looked over by sonnet" in log(), minutes * 60), "xếp xong thì tự gọi Claude soát"):
            return
        before, was = places(), script()
        screen.picture(out / "9-dang-soat.png")
        if not check(until(lambda: re.search(r"\d+ % right", log()), 90), "Claude giả soát xong"):
            return
        asked, seen = json.loads(read(out / "claude-hoi.json")), json.loads(read(out / "claude-thay.json"))
        told = asked["args"]
        check(told[told.index("--tools") + 1] == "" and "dontAsk" in told and "--strict-mcp-config" in told, "không cho công cụ sẵn có, việc lạ thì từ chối")
        check(asked["beside"] == [] and str(where) not in asked["cwd"], "chạy trong một thư mục trống của app")
        check([one["name"] for one in seen["tools"]] == ["review_read", "review_sheet", "review_write"], "Claude chỉ thấy đúng 3 lệnh")
        check(len(json.dumps(seen["tools"])) < 6000, f"danh sách lệnh {len(json.dumps(seen['tools']))} chữ")
        everything = json.dumps(seen, ensure_ascii=False)
        check(str(work) not in everything and "khoa-thu" not in everything, "không lộ đường dẫn hay khóa")
        check(len(seen["read"].splitlines()) == 8 and "No picture" not in seen["sheet1"], "đủ 7 đoạn, đoạn nào cũng có hình")
        check(seen["lacking"]["isError"] and "1" in seen["lacking"]["content"][0]["text"], "nhận xét thiếu một đoạn thì không nhận")
        check("57 % right" in log(), "app tự tính ra 57 %")
        if not check(until(lambda: re.search(r"\d+ of 2 have another scene", log()), minutes * 60), "tìm lại đúng 2 cảnh"):
            return
        until(lambda: script().get("review", {}).get("changes"), 90)
        time.sleep(4)
        screen.picture(out / "9-soat-xong.png")
        changed = {one["n"] for one in script()["review"]["changes"]}
        after, now = places(), script()
        say(f"    đã thay các đoạn {sorted(changed)}")
        check(changed and changed <= {2, 6}, "chỉ thay cảnh trong số bị chê")
        for nth, (old, new) in enumerate(zip(was["passages"], now["passages"]), 1):
            same = old["items"] == new["items"]
            if not check(same != (nth in changed), f"đoạn {nth}: {'giữ nguyên' if same else 'đã thay'}"):
                continue
            names = lambda one: {scene["video"]["id"] for scene in one["scenes"]}
            if not same and new["scenes"]:
                check(not names(old) & names(new), f"đoạn {nth}: không lấy lại video vừa bị chê")
        spans = lambda all_of: {one[1] for one in all_of}, max(one[1] + one[2] for one in after)
        check(spans[0](before) <= spans[0](after) and spans[1] == max(one[1] + one[2] for one in before), "không hở, không dài ra")
        check(any((where / "copies").rglob("project.concat")), "cất bản sao dự án trước khi thay")
        # The timeline has the keys: not whatever was typed in last.
        screen.click(900, 860)
        screen.undo()
        time.sleep(4)
        check(places() == before, "hoàn tác một lần là về đủ cảnh cũ")
        check([one["items"] for one in script()["passages"]] == [one["items"] for one in was["passages"]], "kịch bản cũng nhớ lại cảnh cũ")
        screen.picture(out / "9-hoan-tac.png")
        journal(log(), whole=False)
    finally:
        ended(screen, child)

    review_ends(screen, exe, where, out, logs, env)


def lives(pid):
    if WINDOWS:
        return str(pid) in subprocess.run(["tasklist", "/fi", f"pid eq {pid}"], capture_output=True, text=True, errors="replace").stdout
    return pathlib.Path(f"/proc/{pid}").exists() and ") Z " not in read(pathlib.Path(f"/proc/{pid}/stat"))


def review_ends(screen, exe, where, out, logs, env):
    """What else may come of it, with the project `reviewed` left: every scene
    is the one that was condemned, and the page has two lines above its buttons:
    when it was done and how long it took."""
    does = lambda **what: (out / "claude-cham.json").write_text(json.dumps(what), encoding="utf-8")
    script = lambda: json.loads(read(where / "footage" / "script.json") or "{}")
    timeline = lambda: json.loads(read(where / "project.concat")).get("items", {})
    places = lambda: sorted((one["lane"], one["start"], one["len"], one["name"]) for one in timeline().values())
    log = lambda: read(newest(logs))
    look, stop, mend = (231, 228), (290, 114), (231, 264)

    def page():
        child, there = opened(screen, exe, ["--project", str(where)], env)
        time.sleep(4)
        for at in ((119, 66), (60, 160), (60, 160)):
            screen.click(*at)
        return child, there

    say("hết hạn mức; treo rồi bấm Dừng; treo rồi tắt ngang app")
    marks, held = read(where / "footage" / "soat.json"), places()
    does(spent=True)
    child, there = page()
    if not there:
        return
    screen.click(*look)
    check(until(lambda: "did not look it over: Spent" in log(), 20), "hết hạn mức thì báo")
    screen.picture(out / "9-het-han-muc.png")
    ended(screen, child)
    pid = lambda: int(read(out / "claude-pid") or 0)
    for how in ("bấm Dừng", "tắt ngang app"):
        (out / "claude-pid").unlink(missing_ok=True)
        does(hangs=True)
        child, there = page()
        if not there:
            return
        screen.click(*look)
        if check(until(pid, 20) and lives(pid()), "Claude giả đang treo"):
            if how == "bấm Dừng":
                screen.click(*stop)
                check(until(lambda: "Claude is no longer waited for" in log(), 10), "bấm Dừng thì dừng")
            else:
                child.kill()
            check(until(lambda: not lives(pid()), 10), f"{how} thì Claude giả tắt theo")
        child.poll() is None and ended(screen, child)
    check(places() == held and read(where / "footage" / "soat.json") == marks, "bài và nhận xét cũ còn nguyên")

    say("sửa tay đoạn 2 rồi bấm Vẫn sửa; lấy lại cảnh cũ; lấy lại bản sao")
    (theirs, _), = script()["passages"][1]["items"]
    made = json.loads(read(where / "project.concat"))
    made["items"][theirs]["len"] = int(made["items"][theirs]["len"] * 0.8)
    (where / "project.concat").write_text(json.dumps(made), encoding="utf-8")
    old = places()
    child, there = page()
    if not there:
        return
    try:
        screen.click(*mend)
        check(until(lambda: re.search(r"\d+ of 1 have another scene", log()), 240), "chỉ tìm lại đoạn chưa ai sửa")
        check(until(lambda: "passage 6: another scene" in log(), 60), "đoạn 6 được thay")
        time.sleep(4)
        check(timeline().get(theirs) == made["items"][theirs], "cảnh người dùng sửa tay còn đúng như họ sửa")
        new = places()
        check(len(set(old) - set(new)) == 1, "chỉ một cảnh đổi")
        screen.picture(out / "9-thay-tay.png")
    finally:
        ended(screen, child)
    child, there = page()
    if not there:
        return
    try:
        screen.click(231, 264)
        screen.wheel(230, 400)
        screen.picture(out / "9-ket-qua.png")
        # A notch of the wheel goes less far on Windows.
        screen.click(290, 504 if WINDOWS else 447)
        time.sleep(4)
        check(places() == old, "bấm Lấy lại cảnh cũ thì đúng cảnh ấy về")
        kept = len(list((where / "copies").iterdir()))
        for _ in range(70):
            screen.wheel(230, 400)
        screen.click(231, 412)
        for _ in range(10):
            screen.wheel(230, 400)
        screen.click(231, 344)
        screen.picture(out / "9-ban-sao.png")
        screen.click(231, 344)
        check(until(lambda: "a copy of it was made" in log(), 20), "lấy lại bản sao thì cất bản hiện tại trước")
        time.sleep(4)
        check(places() == old and len(list((where / "copies").iterdir())) == kept + 1, "dự án về đúng như lúc cất")
        journal(log(), whole=False)
    finally:
        ended(screen, child)


def shop_days(screen, exe, where, out, logs, config):
    """The shop has a new model on one day, and on the next no longer has one
    that is in use."""
    env = {"CONCAT_GEMINI_TEST_SERVER": "http://127.0.0.1:8765", "CONCAT_PRESS_TEST_SERVER": "http://127.0.0.1:8770"}
    file = config / "shop.json"
    if not check(file.is_file(), "đã đọc danh sách model của shop"):
        return
    held = lambda path: json.loads(read(path) or "{}")
    check(any(one["name"] == "gpt-6-luna" and one["times"] == 0.3 for one in held(file)["sold"]), "đọc được hệ số từng model")
    check(not held(file)["marks"], "lần đầu không tự tốn token cho model nào làm đề")
    new = "gpt-7-mini"
    for day, true, words in (
        ("shop có model mới", lambda: (held(file).get("offer") or {}).get("ordinary") == new, "app tự cho model mới làm đề rồi gợi ý"),
        ("shop gỡ model việc khó đang dùng", lambda: held(config / "settings.json").get("geminiRelayHard") == new, "app tự chuyển sang model đã đạt đề"),
    ):
        say(day)
        if "gỡ" in day:
            may_chu_gia.SOLD.pop("model-viec-kho")
        else:
            may_chu_gia.SOLD[new] = 0.1
        file.write_text(json.dumps({**held(file), "read": 0}), encoding="utf-8")
        child, there = opened(screen, exe, ["--project", str(where)], env)
        if not there:
            child.poll() is None and child.kill()
            return
        time.sleep(5)
        screen.click(119, 66)
        check(until(true, 60), words)
        if "gỡ" not in day:
            # The one that answers here has all of it right, and says the same twice.
            marks = [(one["model"], one["right"], one["slips"], one["leapt"]) for one in held(file)["marks"]]
            check(marks and all(one[1:] == (37, [], 0) for one in marks), f"đề mới chấm đúng, ghi được lỗi từng loại: {marks}")
        same = held(config / "settings.json").get("geminiRelayModels", "") == ""
        check(same, "model việc thường không bị tự đổi")
        time.sleep(2)
        screen.click(38, 397)
        time.sleep(2)
        screen.picture(out / f"6-shop-{'go' if 'gỡ' in day else 'moi'}.png")
        if WINDOWS and "gỡ" in day:
            out_by_the_x(screen, child, out, logs)
        else:
            check(ended(screen, child), "đóng app được")
    journal(read(newest(logs)))


def shares(text, most, photographed=True):
    """How much is shown by what, as the app counts it; no words for long, and
    pages of papers few."""
    told = re.findall(r"shown by video ([\d.]+) %, photographs ([\d.]+) %, (\d+) pages ([\d.]+) %, words ([\d.]+) %, nothing ([\d.]+) %", text)
    if not check(told, "nhật ký ghi tỷ lệ video, ảnh, trang báo, tấm chữ"):
        return None
    video, photos, pages, _, words, _ = told[-1]
    say(f"    video {video} %, ảnh {photos} %, {pages} trang báo, tấm chữ {words} %")
    check(int(pages) <= most, f"{pages} trang báo, tối đa {most}")
    long = [float(one) for one in re.findall(r"drawn here, ([\d.]+) s of (?:Said|Figure|Lines|Dates)", text)]
    check(all(one <= 7.3 for one in long), f"tấm chữ không quá 7 giây: {sorted(long)[-3:]}")
    if photographed:
        # Fifteen in a hundred, or one card where the whole is so short that one is more.
        whole = re.findall(r"is left, of (\d+) s told", text)
        most_words = max(15.0, 7.3 / max(float(whole[-1]), 1) * 100 if whole else 0)
        check(float(words) <= most_words + 0.1, f"tấm chữ {words} %, tối đa {most_words:.1f} %")
    else:
        say(f"    KHÔNG ĐO tỷ lệ tấm chữ ({words} %): kho giả của bài này chỉ có chừng 25 hình")
    # That came after version 31, whose way this is: the other one has it.
    check("the whole looked over by" not in text, "cách bản 31 không có lượt duyệt cả bài")
    ahead = len(re.findall(r"on the timeline ahead", text))
    anew = len(re.findall(r"in place of [1-9]", text))
    check(ahead, f"{ahead} cảnh chắc chắn đã xuống dòng thời gian khi bài còn chạy, sau đó đổi {anew}")
    return float(video), float(photos), float(words)


def bad_day(screen, exe, work, out, logs, config, minutes):
    """More than thirty passages, a shop's key and no other, its first model
    mute for good and the second one now and then."""
    only = {key: value for key, value in SETTINGS.items() if key not in ("geminiKey", "geminiRelayHard")}
    (config / "settings.json").write_text(json.dumps(only), encoding="utf-8")
    places = ("Hà Nội", "Đà Nẵng", "Hải Phòng", "Cần Thơ", "Nha Trang")
    script = "\n".join(
        f"Ngày thứ {n}, đoàn Nhật Bản tới {places[n % 5]}, gặp gỡ lãnh đạo địa phương rồi thăm một nhà máy lớn của hai nước, "
        f"nơi {n * 100} công nhân đang làm việc mỗi ngày để giao hàng đúng hẹn cho các đối tác ở nước ngoài trong dịp cuối năm."
        for n in range(1, 41)
    )
    where = work / "bai-dai"
    project(where)
    may_chu_gia.MUTE.update({"gemini-3.8-flash": 999, "gpt-6-luna": 1})
    may_chu_gia.CUT["left"] = 1
    # Both photographs for the first page are of no use: it is given up, and
    # what was marked for it is to be there for the passage after.
    may_chu_gia.WORDED["left"] = 2
    os.environ["CONCAT_THU_ROBOT"] = str(work / "robot.txt")
    say("bài dài, shop chậm liên tục, YouTube chặn từ trang thứ 9")
    run(screen, exe, where, out, logs, minutes, "-bai-dai", script)
    text = read(newest(logs))
    count = len(set(re.findall(r"passage (\d+): [A-Z][a-z]+, ", text)))
    placed = len(set(re.findall(r"passage (\d+): (?:\S+ at |a library's film|drawn here|shown by |a paper,)", text)))
    mute = len(re.findall(r"gave nothing in \d{2,3} s", text))
    check(count > 30, f"bài có {count} đoạn")
    check("chosen for as version 31 did" in text, "bài dài đi theo cách bản 31")
    check(mute >= 3, f"shop im {mute} lần")
    refused = text.count("not a bot")
    # The trial's own: a day on which nobody is turned away proves nothing.
    robot = pathlib.Path(os.environ["CONCAT_THU_ROBOT"])
    opened = len(robot.read_text(encoding="utf-8").splitlines()) if robot.is_file() else 0
    check(opened > 8, f"bài thử có tới lúc bị chặn, đã mở {opened} trang video")
    check("takes this for a robot" in text, "nhận ra là YouTube đang chặn")
    check(4 <= refused <= 20, f"YouTube chặn thì nghỉ hỏi, chỉ bị từ chối {refused} lần")
    check(": Gone" not in text, "không lần nào coi model là đã mất")
    # What left version 29 without a paper: first that it did happen here.
    check(re.search(r"gave nothing in (?:4[6-9]|[5-9]\d) s, Heavy: Offline", text), "bài thử có đúng kiểu rớt dây giữa chừng ở câu lập kế hoạch")
    check("nothing is to be drawn" not in text, "rớt dây thì hỏi model sau, kế hoạch trang báo và thẻ chữ không mất")
    check(re.search(r"passage \d+: a paper, ", text), "bài dài vẫn có trang báo")
    shares(text, 3, photographed=False)
    check("nothing will do" not in text, "không đoạn nào bị bỏ trống")
    first_minute(text)
    check(placed >= count * 0.8, f"{placed}/{count} đoạn có cảnh, không dừng giữa chừng")
    for line in re.findall(r"^.*(?:gave nothing in|planned by|come first by|scenes at once were|shown by|words:).*$", text, re.M)[:40]:
        say("    " + line[:170])


def until(true, seconds):
    end = time.time() + seconds
    while time.time() < end:
        if true():
            return True
        time.sleep(1)
    return False


def follow(screen, child, out, logs, begun, minutes):
    """Until every passage is settled and the last scene is laid."""
    quiet, before, nth = time.time(), None, 0
    while time.time() - begun < minutes * 60:
        time.sleep(3)
        nth += 1
        if child.poll() is not None:
            check(False, f"app tắt giữa chừng, mã {child.returncode}")
            return
        text = read(newest(logs))
        now = (len(text), len(read(out / "gemini-gia.log")))
        # Whoever is asked is slow on purpose: the app is waiting, not done.
        if now != before or may_chu_gia.SLOW["now"] or may_chu_gia.MUTE["now"]:
            quiet, before = time.time(), now
        settled = len(set(re.findall(r"passage (\d+): (?:\S+ at |a library's film|drawn here|shown by |a paper,)", text)))
        if nth == 12:
            screen.picture(out / "3-dang-tim.png")
        if settled and time.time() - quiet > 35:
            say(f"xong sau {time.time() - begun:.0f} giây, {settled} đoạn có cảnh")
            return
        if time.time() - quiet > 150:
            break
    check(False, f"chưa xong sau {time.time() - begun:.0f} giây")


def results(where, cutter):
    made = json.loads(read(where / "project.concat"))
    clips, media_of = made.get("items", {}), made.get("media", {})
    check(len(clips) >= 3, f"{len(clips)} cảnh trên dòng thời gian")
    files = sorted((where / "footage").glob("*.mp4")) if (where / "footage").is_dir() else []
    check(len(files) >= 3 and len(media_of) >= 3, f"{len(files)} tệp cảnh đã cắt trong dự án")
    sizes = set()
    for file in files:
        done = subprocess.run([cutter, "-hide_banner", "-i", file, "-f", "null", "-"], capture_output=True, text=True,
                              errors="replace")
        size = re.search(r"Video: .*?(\d{3,4}x\d{3,4})", done.stderr)
        sizes.add(size[1] if size else "?")
        if done.returncode or not size or "Audio:" in done.stderr and "Pixabay" not in file.name:
            check(False, f"tệp cảnh hỏng hoặc còn tiếng: {file.name}: {done.stderr[-300:]}")
    check(sizes == {"1920x1080"}, f"cảnh cắt ra cỡ {', '.join(sorted(sizes))}")
    names = [re.search(r"\[(\w{11}) ", file.name) for file in files]
    counts = [name[1] for name in names if name]
    check(all(counts.count(one) <= 6 for one in counts), "không video nào dùng quá 6 lần")
    free = [clip for clip in clips.values() if "Pixabay" in clip.get("name", "")]
    check(free, f"{len(free)} cảnh lấy từ Pixabay theo từ khóa chính")
    slowed = [clip for clip in free if "speed" in json.dumps(clip["content"])]
    check(slowed, f"{len(slowed)} cảnh Pixabay ngắn được kéo chậm cho đủ câu")


def first_minute(text):
    """Films and pages of papers, and nothing that stands still otherwise."""
    told = re.findall(r"by films and pages alone: \[([\d, ]*)\]", text)
    check(told or "planned by" not in text, "nhật ký ghi đoạn nào nằm trong phút đầu")
    for opens in told[-1:]:
        opens = {one.strip() for one in opens.split(",")}
        shown = re.findall(r"passage (\d+): shown by (\S+(?: page| photograph)?)", text)
        still = [one for one in shown if one[0] in opens and one[1] in ("a photograph", "words")]
        check(not still, f"phút đầu ({len(opens)} đoạn) không có ảnh, không có tấm chữ {still}")
        empty = opens & set(re.findall(r"passage (\d+): nothing will do", text))
        say(f"    phút đầu để trống {len(empty)} đoạn {sorted(empty)}")
        # Whoever chose it took the turn of a film: the passage is lost.
        lost = set(re.findall(r"passage (\d+): in the first minute: what was chosen does not move", text))
        check(not lost, f"phút đầu không đoạn nào mất lượt vì chọn nhầm ảnh {sorted(lost)}")


def journal(text, whole=True):
    first_minute(text)
    check("panicked" not in text, "nhật ký không có sập")
    bad = re.findall(r"^.* ERROR .*$", text, re.M)
    check(not bad, f"nhật ký không có lỗi nặng {bad[:3] if bad else ''}")
    turned = re.findall(r"^.*(?:would not be fetched as it is|would not be cut|no picture of the page).*$", text, re.M)
    # The free libraries are the real ones, and a photograph of theirs that they
    # are too busy to give is theirs to refuse: another is taken. Not many, or
    # the app does not leave them alone when told to.
    busy = [line for line in turned if line.split("  [")[0].endswith("HTTP 429")]
    if busy:
        say(f"{len(busy)} ảnh bị kho ngoài từ chối vì bận (HTTP 429), app lấy hình khác")
    turned = [line for line in turned if line not in busy] + busy[3:]
    check(not turned, f"cảnh nào cũng cắt được {turned[:2] if turned else ''}")
    for line in re.findall(r"^.*(?:cut with|renderer|adapter|window did not answer).*$", text, re.M)[:12]:
        say("   " + line[:200])
    # Of a photograph nothing is said when it is drawn, only of a film.
    if whole and "its words are out of focus" in text:
        check("words or a mark out of focus" in text, "dải chữ không cắt được thì làm mờ")
    kinds = sorted(set(re.findall(r"(\d+ lines[^,]*), framed", text)))
    say(f"   nguồn hình đã dùng: {kinds}")


if __name__ == "__main__":
    if WINDOWS:
        sys.stdout.reconfigure(encoding="utf-8")
    try:
        main()
    except Exception as error:  # noqa: BLE001 - said, and the pictures kept
        import traceback

        traceback.print_exc()
        check(False, f"bài thử tự vấp: {error}")
    say("ĐẠT HẾT" if not wrong else f"HỎNG {len(wrong)} mục:\n - " + "\n - ".join(wrong))
    sys.exit(bool(wrong))
