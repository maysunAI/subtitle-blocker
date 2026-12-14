# 字幕遮挡条（极简版）：一条黑条，拖到字幕上。只用 Python 标准库；打包成单个 exe 后对方什么都不用装。
# 打包: py -m PyInstaller --onefile --windowed --name SubtitleBlocker --icon subtitle.ico blocker.py
import ctypes
import json
import locale
import os
import sys
import webbrowser
import tkinter as tk

try:
    ctypes.windll.shcore.SetProcessDpiAwareness(1)
except Exception:
    pass


def ui_lang():
    """Windows 界面语言：中文→zh，日语→ja，其它→en。"""
    try:
        primary = ctypes.windll.kernel32.GetUserDefaultUILanguage() & 0x3FF   # 0x04=中文 0x11=日语
    except Exception:
        primary = {"zh": 0x04, "ja": 0x11}.get((locale.getdefaultlocale()[0] or "")[:2], 0)
    return {0x04: "zh", 0x11: "ja"}.get(primary, "en")


LANG = ui_lang()
T = {
    "zh": dict(hint="拖到字幕上　右下角拉大小　右键=设置　双击=暂时看一下", peek="字幕显示中，双击这里盖回去", see="暂时看一下字幕（双击）", solid="不透明", half="半透明（看得见一点）", black="黑色", gray="灰色", white="白色", reset="回到屏幕下方", quit="关闭（Esc）"),
    "ja": dict(hint="字幕の上へドラッグ　右下で大きさ　右クリック=設定　ダブルクリック=少し見る", peek="字幕を表示中。ここをダブルクリックで戻る", see="字幕を少し見る（ダブルクリック）", solid="不透明", half="半透明", black="黒", gray="グレー", white="白", reset="画面の下へ戻す", quit="閉じる（Esc）"),
    "en": dict(hint="Drag over subtitles · resize at corner · right-click = menu · double-click = peek", peek="Subtitles visible. Double-click here to cover again", see="Peek at subtitles (double-click)", solid="Solid", half="Half transparent", black="Black", gray="Gray", white="White", reset="Back to bottom", quit="Close (Esc)"),
}
L = T[LANG]
GUIDE = dict(zh="开发指南（这个软件怎么做的）", ja="開発ガイド（このソフトの作り方）", en="Developer guide (how it was made)")[LANG]

CFG = os.path.join(os.environ.get("APPDATA") or os.path.expanduser("~"), "SubtitleBlocker.json")
MIN_W, MIN_H = 160, 24


def load():
    try:
        with open(CFG, encoding="utf-8") as f:
            return json.load(f)
    except Exception:
        return {}


class Bar:
    def __init__(self):
        self.r = tk.Tk()
        self.r.title("Subtitle Blocker")
        self.r.overrideredirect(True)
        self.r.attributes("-topmost", True)
        c = load()
        self.color = c.get("color", "#000000")
        self.alpha = c.get("alpha", 1.0)
        self.peeking = False
        self.first = not c
        self.geo = c.get("geo") if self.visible(c.get("geo")) else self.default_geo()
        self.cv = tk.Canvas(self.r, bg=self.color, highlightthickness=0, cursor="fleur")
        self.cv.pack(fill="both", expand=True)
        self.apply()
        self.cv.bind("<Button-1>", self.press)
        self.cv.bind("<B1-Motion>", self.motion)
        self.cv.bind("<ButtonRelease-1>", lambda e: self.save())
        self.cv.bind("<Double-Button-1>", lambda e: self.peek())
        self.cv.bind("<Button-3>", self.menu)
        self.cv.bind("<Motion>", self.hover)
        self.cv.bind("<Enter>", lambda e: self.draw(True))
        self.cv.bind("<Leave>", lambda e: self.draw(False))
        self.cv.bind("<Configure>", lambda e: self.draw(self.first))
        self.r.bind("<Escape>", lambda e: self.quit())
        self.r.after(100, self.r.focus_force)
        if self.first:
            self.r.after(9000, self.end_first)
        self.keep_top()
        self.r.mainloop()

    def end_first(self):
        self.first = False
        self.draw(False)

    def default_geo(self):
        sw, sh = self.r.winfo_screenwidth(), self.r.winfo_screenheight()
        w, h = int(sw * 0.62), max(70, int(sh * 0.085))
        return [(sw - w) // 2, int(sh * 0.80), w, h]

    def visible(self, g):
        if not g or len(g) != 4:
            return False
        vw, vh = self.r.winfo_vrootwidth(), self.r.winfo_vrootheight()
        return -g[2] < g[0] < max(vw, self.r.winfo_screenwidth()) * 3 and -10 < g[1] < max(vh, self.r.winfo_screenheight()) * 3

    def apply(self):
        x, y, w, h = self.geo
        self.r.geometry(f"{w}x{h}+{x}+{y}")
        self.r.attributes("-alpha", self.alpha)
        self.cv.configure(bg=self.color)

    def fg(self):
        return "#222222" if self.color == "#ffffff" else "#dddddd"

    def draw(self, hover):
        self.cv.delete("all")
        w, h = self.cv.winfo_width(), self.cv.winfo_height()
        if self.peeking:
            self.cv.create_text(w / 2, h / 2, text=L["peek"], fill="#dddddd", font=("Segoe UI", 10), width=w - 20)
            return
        if not (hover or self.first):
            return  # 平时是一条干净的黑条
        self.cv.create_text(w / 2, h / 2, text=L["hint"], fill=self.fg(), font=("Segoe UI", 10), width=max(100, w - 90))
        self.cv.create_text(w - 16, 14, text="✕", fill=self.fg(), font=("Segoe UI", 13, "bold"), tags="x")
        for k in (6, 11, 16):
            self.cv.create_line(w - k, h - 2, w - 2, h - k, fill=self.fg())

    def zone(self, e):
        w, h = self.cv.winfo_width(), self.cv.winfo_height()
        if e.x > w - 32 and e.y < 28:
            return "close"
        if e.x > w - 26 and e.y > h - 26:
            return "size"
        return "move"

    def hover(self, e):
        self.cv.configure(cursor={"close": "hand2", "size": "bottom_right_corner", "move": "fleur"}[self.zone(e)])

    def press(self, e):
        z = self.zone(e)
        if z == "close" and not self.peeking:
            return self.quit()
        self.drag = (z, e.x_root, e.y_root, self.r.winfo_x(), self.r.winfo_y(), self.r.winfo_width(), self.r.winfo_height())

    def motion(self, e):
        z, mx, my, x, y, w, h = self.drag
        dx, dy = e.x_root - mx, e.y_root - my
        if z == "size":
            w, h = max(MIN_W, w + dx), max(MIN_H, h + dy)
        else:
            x, y = x + dx, y + dy
        self.r.geometry(f"{w}x{h}+{x}+{y}")
        if not self.peeking:
            self.geo = [x, y, w, h]

    def peek(self):
        """双击：缩成一小条让字幕露出来；再双击回到原来的大小和位置。"""
        self.peeking = not self.peeking
        x, y, w, h = self.geo
        if self.peeking:
            small = 30
            self.r.geometry(f"{min(w, 420)}x{small}+{x + (w - min(w, 420)) // 2}+{max(0, y - small - 6)}")
            self.r.attributes("-alpha", 0.75)
            self.cv.configure(bg="#222222")
        else:
            self.apply()
        self.r.after(50, lambda: self.draw(False))

    def set(self, **kw):
        self.peeking = False
        for k, v in kw.items():
            setattr(self, k, v)
        self.apply()
        self.save()
        self.draw(False)

    def menu(self, e):
        m = tk.Menu(self.r, tearoff=0)
        m.add_command(label=L["see"], command=self.peek)
        m.add_separator()
        m.add_command(label=L["solid"], command=lambda: self.set(alpha=1.0))
        m.add_command(label=L["half"], command=lambda: self.set(alpha=0.82))
        m.add_separator()
        for name, col in (("black", "#000000"), ("gray", "#555555"), ("white", "#ffffff")):
            m.add_command(label=L[name], command=lambda c=col: self.set(color=c))
        m.add_separator()
        m.add_command(label=L["reset"], command=lambda: self.set(geo=self.default_geo()))
        m.add_command(label=GUIDE, command=self.guide)
        m.add_command(label=L["quit"], command=self.quit)
        m.tk_popup(e.x_root, e.y_root)

    def guide(self):
        """打开随软件带着的开发指南(打包后在临时解压目录里)。"""
        base = getattr(sys, "_MEIPASS", os.path.dirname(os.path.abspath(__file__)))
        page = os.path.join(base, "guide.html")
        if os.path.exists(page):
            self.peek() if not self.peeking else None
            webbrowser.open("file:///" + page.replace("\\", "/"))

    def keep_top(self):
        # 有些播放器全屏后会跑到前面，定时再置顶一次
        self.r.attributes("-topmost", True)
        self.r.after(1500, self.keep_top)

    def save(self):
        try:
            with open(CFG, "w", encoding="utf-8") as f:
                json.dump({"geo": self.geo, "color": self.color, "alpha": self.alpha}, f)
        except Exception:
            pass

    def quit(self):
        self.save()
        self.r.destroy()


if __name__ == "__main__":
    Bar()
