import ctypes, ctypes.wintypes as w, time
from PIL import Image

u = ctypes.windll.user32
g = ctypes.windll.gdi32
try:
    ctypes.windll.shcore.SetProcessDpiAwareness(2)
except Exception:
    u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))

hwnd = None
def cb(h, _):
    global hwnd
    if u.IsWindowVisible(h):
        b = ctypes.create_unicode_buffer(256); u.GetWindowTextW(h, b, 256)
        if b.value == "MiniMax Usage":
            hwnd = h; return False
    return True
u.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool, w.HWND, w.LPARAM)(cb), 0)

r = w.RECT(); u.GetWindowRect(hwnd, ctypes.byref(r))
width, height = r.right - r.left, r.bottom - r.top
hdc = u.GetDC(0)
memdc = g.CreateCompatibleDC(hdc)
bmp = g.CreateCompatibleBitmap(hdc, width, height)
g.SelectObject(memdc, bmp)
g.BitBlt(memdc, 0, 0, width, height, hdc, r.left, r.top, 0x00CC0020)

class BITMAPINFOHEADER(ctypes.Structure):
    _fields_ = [("biSize", w.DWORD), ("biWidth", w.LONG), ("biHeight", w.LONG),
                ("biPlanes", w.WORD), ("biBitCount", w.WORD), ("biCompression", w.DWORD),
                ("biSizeImage", w.DWORD), ("biXPelsPerMeter", w.LONG),
                ("biYPelsPerMeter", w.LONG), ("biClrUsed", w.DWORD), ("biClrImportant", w.DWORD)]
bi = BITMAPINFOHEADER()
bi.biSize = ctypes.sizeof(BITMAPINFOHEADER); bi.biWidth = width
bi.biHeight = -height; bi.biPlanes = 1; bi.biBitCount = 32; bi.biCompression = 0
buf = ctypes.create_string_buffer(width * height * 4)
g.GetDIBits(memdc, bmp, 0, height, buf, ctypes.byref(bi), 0)
img = Image.frombuffer("RGB", (width, height), buf, "raw", "BGRX", 0, 1)
out = r"C:\Users\jezre\Documents\proj\mini-widget\docs\superpowers\sdd\installed-card.png"
img.save(out)
print("saved", out, img.size)
g.DeleteObject(bmp); g.DeleteDC(memdc); u.ReleaseDC(0, hdc)
