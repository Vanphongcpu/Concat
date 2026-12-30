"""Ve thu mot tam chu DUNG CACH APP SE VE: Edge chup --screenshot, ffmpeg tach khung.
   python thu.py du-lieu.json thu-muc-anh thu-muc-chu ra.mp4"""
import json, math, os, shutil, subprocess, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
NHIP, MOI_TO, TAY = 30, 8, 4
DAY = os.path.dirname(os.path.abspath(__file__))
EDGE = next(p for p in (os.path.join(os.environ.get(r, ""), "Microsoft/Edge/Application/msedge.exe")
            for r in ("ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA")) if os.path.isfile(p))

def ve(du_lieu, anh, chu, ra):
    d = json.load(open(du_lieu, encoding="utf-8"))
    cho = tempfile.mkdtemp(prefix="tam-chu-")
    try:
        for t in ("Anton-Regular.ttf", "BeVietnamPro-ExtraBold.ttf", "BeVietnamPro-Medium.ttf"):
            shutil.copy(os.path.join(chu, t), cho)
        for n, a in enumerate(d["anh"]):
            shutil.copy(os.path.join(anh, a), os.path.join(cho, f"a{n}.jpg")); d["anh"][n] = f"a{n}.jpg"
        mau = open(os.path.join(DAY, "tam-chu.html"), encoding="utf-8").read()
        js = json.dumps(d, ensure_ascii=False).replace("<", "\\u003c")
        open(os.path.join(cho, "tam-chu-ve.html"), "w", encoding="utf-8").write(mau.replace("__DU_LIEU__", js, 1))
        shutil.copy(os.path.join(DAY, "to-khung.html"), cho)
        khung = round(d["dai"] * NHIP); to = math.ceil(khung / MOI_TO); goc = "file:///" + cho.replace("\\", "/")
        def chup(n):
            tep = os.path.join(cho, f"to{n:03}.jpg")
            subprocess.run([EDGE, "--headless", "--disable-gpu", "--hide-scrollbars", "--no-first-run",
                "--no-default-browser-check", "--disable-extensions", "--disable-sync", "--mute-audio",
                "--virtual-time-budget=3000", "--force-device-scale-factor=1", f"--window-size=1920,{1080 * MOI_TO}",
                f"--user-data-dir={os.path.join(cho, f'may{n}')}", f"--screenshot={tep}",
                f"{goc}/to-khung.html#tu={n * MOI_TO}&so={MOI_TO}&nhip={NHIP}"],
                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=60, check=True)
            if not os.path.isfile(tep): raise RuntimeError(f"khong ra to {n}")
        bat = time.time()
        with ThreadPoolExecutor(TAY) as tay: list(tay.map(chup, range(to)))
        giua = time.time()
        subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", "-framerate", f"{NHIP}/{MOI_TO}", "-i", os.path.join(cho, "to%03d.jpg"),
            "-vf", f"untile=1x{MOI_TO},scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-frames:v", str(khung),
            "-r", str(NHIP), "-c:v", "libx264", "-crf", "17", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709",
            "-movflags", "+faststart", ra], check=True)
        print(f"{os.path.basename(ra)}: {khung} khung, {to} to, chup {giua - bat:.1f} s, ghep {time.time() - giua:.1f} s")
    finally:
        shutil.rmtree(cho, ignore_errors=True)
if __name__ == "__main__": ve(*sys.argv[1:5])
