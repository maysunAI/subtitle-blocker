# Subtitle Blocker

**Listen first, read later.** A small black bar that stays on top of your video and covers the subtitles in your own language, so your ears have to do the work. Works with any player, streaming site or TV capture on Windows.

![How it covers the subtitles](docs/demo.gif)

## Download

From the [latest release](https://github.com/maysunAI/subtitle-blocker/releases/latest):

| Edition | Built with | Zip size |
|---|---|---|
| `subtitle-blocker-rust.zip` | Rust, plain Win32 API | about 170 KB |
| `subtitle-blocker-python.zip` | Python 3 + tkinter, packaged with PyInstaller | about 11 MB |

Unzip and double-click `SubtitleBlocker.exe`. No installer, no account, no network access.
The files are not code-signed, so Windows may say "Windows protected your PC": click *More info* → *Run anyway*.

## Use

- Drag the bar over the subtitle line
- Drag the lower right corner to resize
- Double-click to peek, double-click again to cover
- Right-click for colour, transparency and the developer guide
- `Esc` or ✕ to close

The interface follows the Windows display language: English, Japanese or Chinese (anything else falls back to English).

## Learn how it is built

Two beginner guides, one per language, each switchable between English, 日本語 and 中文:

- [Python guide](https://maysuns.uk/downloads/guide-python.html) · source in [`python/`](python)
- [Rust guide](https://maysuns.uk/downloads/guide-rust.html) · source in [`rust/`](rust)

## Build

```
# Python
cd python
py -m PyInstaller --onefile --windowed --name SubtitleBlocker --icon subtitle.ico --add-data "guide.html;." blocker.py

# Rust
cd rust
cargo build --release
```

MIT License.
