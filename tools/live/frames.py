"""When each picture of a game came, for tests that look for stutters: builds the plugin that writes it down (`frame_times.rs`) and
sums up what it wrote for a stretch of time."""
import array
import shutil
import subprocess
import tempfile
from itertools import pairwise
from pathlib import Path

from live import DATA

WRITTEN = Path(tempfile.gettempdir()) / 'stroma-frames.bin'
SOURCE, PLUGIN = Path(__file__).with_name('frame_times.rs'), DATA / 'frames/StromaFrames.dll'


def plugin() -> Path:
    """The plugin, built when its source is newer."""
    if not PLUGIN.exists() or PLUGIN.stat().st_mtime < SOURCE.stat().st_mtime:
        PLUGIN.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory() as made:
            out = Path(made) / PLUGIN.name
            subprocess.run(['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-O', SOURCE, '-o', out], check=True)
            shutil.copyfile(out, PLUGIN)
    return PLUGIN


def written() -> list[float]:
    """The time of each picture of the last game that had the plugin."""
    times = array.array('d')
    if WRITTEN.is_file():
        data = WRITTEN.read_bytes()
        times.frombytes(data[:len(data) // 8 * 8])
    return times.tolist()


def between(times: list[float], start: float, end: float) -> dict:
    """The pictures of a stretch: how many a second, how long the slowest hundredth took, and every pause somebody would see."""
    took = sorted((b - a) * 1000 for a, b in pairwise(times) if start <= a and b <= end)
    if not took:
        return {'pictures': 0}
    slow = took[-max(1, len(took) // 100):]
    return {'pictures': len(took), 'a second': round(len(took) / (end - start), 1), 'middle ms': round(took[len(took) // 2], 1),
            'slowest 1% ms': round(sum(slow) / len(slow), 1), 'worst ms': round(took[-1]),
            'over 50 ms': sum(one > 50 for one in took), 'over 100 ms': sum(one > 100 for one in took), 'over 500 ms': sum(one > 500 for one in took),
            's lost': round(sum(one - 50 for one in took if one > 50) / 1000, 2)}


def streamed(when: list[tuple[float, str]]) -> dict:
    """The pictures of each way of a flight there and back, from when the helper said that it began and ended."""
    pictures, marks = written(), {line.lower(): at for at, line in when if line.lower().startswith('stream ')}
    return {way: between(pictures, marks[f'stream {way} begins'], marks[f'stream {way} ends'])
            for way in ('there', 'back') if f'stream {way} begins' in marks and f'stream {way} ends' in marks}
