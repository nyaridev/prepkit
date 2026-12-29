"""Hidden: runs the app on a Windows desktop of its own, so nothing shows on the screen or takes the focus. Used by
smoke.py; every process started here is ended here, and no other one.
"""

import ctypes
import os
import subprocess
import time
from ctypes import wintypes

USER32 = ctypes.WinDLL("user32", use_last_error=True)
KERNEL32 = ctypes.WinDLL("kernel32", use_last_error=True)
DESKTOP = f"prepkit-smoke-{os.getpid()}"
GENERIC_ALL = 0x10000000
WM_CLOSE = 0x0010
WM_SETFOCUS, WM_KILLFOCUS, WM_NCACTIVATE = 0x0007, 0x0008, 0x0086
WM_KEYDOWN = 0x0100
WM_SYSCOMMAND, SC_MINIMIZE = 0x0112, 0xF020
WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_RBUTTONUP = 0x0200, 0x0201, 0x0202, 0x0205
VK_ESCAPE = 0x1B
# How Windows tells Rune's tray icon about a click: its message, its icon's number and its window's class.
TRAY_CLICK, TRAY_ICON, TRAY_CLASS = 0x8001, 1, "RuneTray"

USER32.CreateDesktopW.restype = wintypes.HANDLE
USER32.CreateDesktopW.argtypes = [wintypes.LPCWSTR, wintypes.LPVOID, wintypes.LPVOID, wintypes.DWORD, wintypes.DWORD,
                                  wintypes.LPVOID]
EACH_WINDOW = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
USER32.EnumDesktopWindows.argtypes = [wintypes.HANDLE, EACH_WINDOW, wintypes.LPARAM]
USER32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
KERNEL32.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
KERNEL32.TerminateProcess.argtypes = [wintypes.HANDLE, wintypes.UINT]

HIDDEN = USER32.CreateDesktopW(DESKTOP, None, None, 0, GENERIC_ALL, None)
if not HIDDEN:
    raise ctypes.WinError(ctypes.get_last_error())


class StartupInfo(ctypes.Structure):
    _fields_ = [("cb", wintypes.DWORD), ("lpReserved", wintypes.LPWSTR), ("lpDesktop", wintypes.LPWSTR),
                ("lpTitle", wintypes.LPWSTR), ("dwX", wintypes.DWORD), ("dwY", wintypes.DWORD),
                ("dwXSize", wintypes.DWORD), ("dwYSize", wintypes.DWORD), ("dwXCountChars", wintypes.DWORD),
                ("dwYCountChars", wintypes.DWORD), ("dwFillAttribute", wintypes.DWORD), ("dwFlags", wintypes.DWORD),
                ("wShowWindow", wintypes.WORD), ("cbReserved2", wintypes.WORD), ("lpReserved2", wintypes.LPVOID),
                ("hStdInput", wintypes.HANDLE), ("hStdOutput", wintypes.HANDLE), ("hStdError", wintypes.HANDLE)]


class ProcessInfo(ctypes.Structure):
    _fields_ = [("hProcess", wintypes.HANDLE), ("hThread", wintypes.HANDLE), ("pid", wintypes.DWORD),
                ("tid", wintypes.DWORD)]


def text(read, window):
    value = ctypes.create_unicode_buffer(64)
    read(window, value, 64)
    return value.value


class Run:
    """One start of the app, on the hidden desktop."""

    def __init__(self, exe, *args):
        info, self.process = StartupInfo(), ProcessInfo()
        info.cb, info.lpDesktop = ctypes.sizeof(info), DESKTOP
        line = ctypes.create_unicode_buffer(subprocess.list2cmdline([str(exe), *map(str, args)]))
        if not KERNEL32.CreateProcessW(None, line, None, None, False, 0, None, None, ctypes.byref(info),
                                       ctypes.byref(self.process)):
            raise ctypes.WinError(ctypes.get_last_error())

    def exited(self, seconds=0.0):
        return KERNEL32.WaitForSingleObject(self.process.hProcess, int(seconds * 1000)) == 0

    def end(self):
        """Ends this run, and only this one."""
        if not self.exited():
            KERNEL32.TerminateProcess(self.process.hProcess, 1)
            self.exited(5)

    def window(self, title="PrepKit"):
        """Its main window, or the one with this title, while it's shown."""
        return self.find(lambda window: text(USER32.GetWindowTextW, window) == title and USER32.IsWindowVisible(window))

    def right_click_tray(self):
        tray = self.find(lambda window: text(USER32.GetClassNameW, window) == TRAY_CLASS)
        assert tray, "no tray icon"
        USER32.PostMessageW(tray, TRAY_CLICK, TRAY_ICON, WM_RBUTTONUP)

    def find(self, wanted):
        found = []

        def each(window, _):
            pid = wintypes.DWORD()
            USER32.GetWindowThreadProcessId(window, ctypes.byref(pid))
            if pid.value == self.process.pid and wanted(window):
                found.append(window)
            return True

        USER32.EnumDesktopWindows(HIDDEN, EACH_WINDOW(each), 0)
        return found[0] if found else None


def client(window):
    """A window's inside, in points."""
    box, scale = wintypes.RECT(), USER32.GetDpiForWindow(window) / 96
    USER32.GetClientRect(window, ctypes.byref(box))
    return box.right / scale, box.bottom / scale


def press(window, x, y):
    """A click `x` points in from the window's left edge (from its right for a negative one) and `y` down from its top
    (up from its bottom)."""
    (width, height), scale = client(window), USER32.GetDpiForWindow(window) / 96
    x, y = x if x >= 0 else width + x, y if y >= 0 else height + y
    at = int(x * scale) | int(y * scale) << 16
    for message in (WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP):
        USER32.PostMessageW(window, message, 0, at)


def until(what, job, seconds=60.0):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        found = job()
        if found:
            return found
        time.sleep(0.05)
    raise AssertionError(f"no {what} within {seconds:.0f} s")
