"""Capture the widget's card with PrintWindow, so it works even when covered.

Usage: python capture_pw.py <output.png>
"""
import ctypes
import ctypes.wintypes as w
import sys

from PIL import Image

u = ctypes.windll.user32
g = ctypes.windll.gdi32

try:
    ctypes.windll.shcore.SetProcessDpiAwareness(2)
except Exception:
    u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))

TITLE = "MiniMax Usage"


def find_window():
    found = []

    def cb(h, _):
        if u.IsWindowVisible(h):
            b = ctypes.create_unicode_buffer(256)
            u.GetWindowTextW(h, b, 256)
            if b.value == TITLE:
                found.append(h)
                return False
        return True

    u.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool, w.HWND, w.LPARAM)(cb), 0)
    return found[0] if found else None


class BITMAPINFOHEADER(ctypes.Structure):
    _fields_ = [
        ("biSize", w.DWORD), ("biWidth", w.LONG), ("biHeight", w.LONG),
        ("biPlanes", w.WORD), ("biBitCount", w.WORD), ("biCompression", w.DWORD),
        ("biSizeImage", w.DWORD), ("biXPelsPerMeter", w.LONG),
        ("biYPelsPerMeter", w.LONG), ("biClrUsed", w.DWORD), ("biClrImportant", w.DWORD),
    ]


def capture(out_path):
    hwnd = find_window()
    if hwnd is None:
        print("ERROR: no visible window titled", TITLE)
        return 1

    r = w.RECT()
    u.GetWindowRect(hwnd, ctypes.byref(r))
    width, height = r.right - r.left, r.bottom - r.top

    hdc = u.GetDC(0)
    memdc = g.CreateCompatibleDC(hdc)
    bmp = g.CreateCompatibleBitmap(hdc, width, height)
    old = g.SelectObject(memdc, bmp)
    # 2 = PW_RENDERFULLCONTENT: renders the window even when it is covered.
    ok = u.PrintWindow(hwnd, memdc, 2)

    bi = BITMAPINFOHEADER()
    bi.biSize = ctypes.sizeof(BITMAPINFOHEADER)
    bi.biWidth = width
    bi.biHeight = -height
    bi.biPlanes = 1
    bi.biBitCount = 32
    bi.biCompression = 0
    buf = ctypes.create_string_buffer(width * height * 4)
    g.GetDIBits(memdc, bmp, 0, height, buf, ctypes.byref(bi), 0)

    img = Image.frombuffer("RGB", (width, height), buf, "raw", "BGRX", 0, 1)
    img.save(out_path)

    g.SelectObject(memdc, old)
    g.DeleteObject(bmp)
    g.DeleteDC(memdc)
    u.ReleaseDC(0, hdc)

    print("saved", out_path, img.size, "printwindow_ok=", ok)
    return 0


if __name__ == "__main__":
    sys.exit(capture(sys.argv[1] if len(sys.argv) > 1 else "card.png"))
