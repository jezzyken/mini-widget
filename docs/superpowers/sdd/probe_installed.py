import ctypes, ctypes.wintypes as w, json, urllib.request, os, time

u = ctypes.windll.user32
try:
    ctypes.windll.shcore.SetProcessDpiAwareness(2)
except Exception:
    try:
        u.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
    except Exception:
        pass

hwnd = None
def cb(h, _):
    global hwnd
    if u.IsWindowVisible(h) and u.GetWindowTextLengthW(h):
        buf = ctypes.create_unicode_buffer(256)
        u.GetWindowTextW(h, buf, 256)
        if buf.value == "MiniMax Usage":
            hwnd = h
            return False
    return True
u.EnumWindows(ctypes.WINFUNCTYPE(ctypes.c_bool, w.HWND, w.LPARAM)(cb), 0)

print("hwnd:", hwnd)
if hwnd:
    r = w.RECT(); u.GetWindowRect(hwnd, ctypes.byref(r))
    print("outer rect (physical):", r.left, r.top, r.right, r.bottom,
          "=", r.right - r.left, "x", r.bottom - r.top)
    ex = u.GetWindowLongW(hwnd, -20)
    flags = []
    for bit, name in ((0x8, "WS_EX_TOPMOST"), (0x80, "WS_EX_TOOLWINDOW"),
                      (0x40000, "WS_EX_APPWINDOW"), (0x80000, "WS_EX_LAYERED")):
        if ex & bit:
            flags.append(name)
    print("exstyle: 0x%08X ->" % ex, ", ".join(flags) or "(none)")
    print("title:", ctypes.create_unicode_buffer(256).value or "?")

# the live API, straight from the user's key
tok = json.load(open(os.path.join(os.environ["USERPROFILE"], ".claude", "settings.json")))["env"]["ANTHROPIC_AUTH_TOKEN"]
req = urllib.request.Request("https://api.minimax.io/v1/token_plan/remains",
                             headers={"Authorization": "Bearer " + tok})
body = json.load(urllib.request.urlopen(req, timeout=20))
m = body["model_remains"][0]
now = int(time.time() * 1000)
print("API interval remaining%%: %d  resets in: %s" % (
    m["current_interval_remaining_percent"],
    time.strftime("%H:%M:%S", time.gmtime((m["end_time"] - now) / 1000))))
print("API weekly   remaining%%: %d  resets in: %s" % (
    m["current_weekly_remaining_percent"],
    "%dd %dh" % ((m["weekly_end_time"] - now) // 86400000,
                 ((m["weekly_end_time"] - now) % 86400000) // 3600000)))
