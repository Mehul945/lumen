#!/usr/bin/env python3
"""Exercise the real UI on an isolated X11 display (xdotool, Tk, ffmpeg)."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--binary', required=True, type=Path)
parser.add_argument('--output', required=True, type=Path)
args = parser.parse_args()
binary = str(args.binary.resolve())
out = args.output.resolve()
out.mkdir(parents=True, exist_ok=True)
fixture = out / 'files'
fixture.mkdir(exist_ok=True)
(fixture / 'Budget.txt').write_text('A real preview fixture.\n')
env = dict(os.environ, LUMEN_DATA_DIR=str(out / 'data'))


def run(*command):
    return subprocess.run(command, env=env, text=True, capture_output=True, check=True, timeout=10).stdout.strip()


def x(*command):
    return run('xdotool', *map(str, command))


def visible():
    result = subprocess.run(['xdotool', 'search', '--onlyvisible', '--name', '^Lumen$'], env=env, capture_output=True, text=True, timeout=5)
    return bool(result.stdout.strip())


def height():
    return int(dict(line.split('=', 1) for line in x('getwindowgeometry', '--shell', window).splitlines())['HEIGHT'])


def wait_height(expected):
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
        if height() == expected:
            return
        time.sleep(.05)
    snapshot('failure.png')
    raise AssertionError(f'Expected height {expected}; got {height()}; visible={visible()}; focus={x("getwindowfocus")}')


def snapshot(name):
    subprocess.run(['ffmpeg', '-y', '-f', 'x11grab', '-video_size', '1180x780', '-i', env['DISPLAY'], '-frames:v', '1', str(out / name)], env=env, capture_output=True, check=True, timeout=10)


def reopen():
    assert not visible()
    run(binary, '--toggle')
    time.sleep(.25)
    assert visible()
    x('windowmove', window, 144, 100)
    x('windowactivate', '--sync', window)
    x('windowfocus', window)
    time.sleep(.15)
    assert height() == 114, 'Reopen must restore the compact launcher'


def escape():
    x('key', 'Escape')
    deadline = time.monotonic() + 3
    while visible() and time.monotonic() < deadline: time.sleep(.05)
    assert not visible(), 'One Escape must hide the entire launcher'


target = subprocess.Popen([sys.executable, '-c', '''import tkinter as tk
root=tk.Tk();root.title("Outside click target");root.geometry("130x70+5+695")
tk.Button(root,text="Other app",command=root.focus_force).pack(fill="both",expand=True)
root.mainloop()
'''], env=env, stdout=open(out / 'target.log', 'w'), stderr=subprocess.STDOUT)
app = None
video = None
checks = []
try:
    time.sleep(.5)
    app = subprocess.Popen([binary, '--root', str(fixture)], env=env, stdout=open(out / 'app.log', 'w'), stderr=subprocess.STDOUT)
    time.sleep(2)
    assert app.poll() is None, (out / 'app.log').read_text()
    window = x('search', '--name', '^Lumen$').splitlines()[0]
    geometry = dict(line.split('=', 1) for line in x('getwindowgeometry', '--shell', window).splitlines())
    assert abs(int(geometry['X']) - 144) <= 2, geometry
    assert height() == 114
    x('windowmove', window, 144, 100)
    x('windowfocus', window)
    video = subprocess.Popen(['ffmpeg', '-y', '-f', 'x11grab', '-framerate', '20', '-video_size', '1180x780', '-i', env['DISPLAY'], '-c:v', 'libx264', '-preset', 'ultrafast', '-crf', '20', str(out / 'dismissal.mp4')], env=env, stdout=open(out / 'ffmpeg.log', 'w'), stderr=subprocess.STDOUT)
    snapshot('initial.png')
    time.sleep(.6)
    escape()
    checks.append('Initial centered compact launcher; Escape dismisses it')
    reopen()
    for i in range(8):
        x('type', '--delay', 5, 'Budget')
        time.sleep(.1)
        wait_height(598)
        x('key', 'ctrl+a'); x('key', 'BackSpace')
        time.sleep(.1)
        wait_height(114)
    checks.append('Eight expand/collapse cycles preserve native geometry')
    x('type', 'Budget'); time.sleep(.5)
    snapshot('results.png')
    # Clicking within the launcher must keep it open.
    x('mousemove', 420, 291); x('click', 1); time.sleep(.1)
    assert visible()
    x('mousemove', 807, 664); x('click', 1); time.sleep(.3)
    snapshot('preview.png')
    escape()
    checks.append('Internal clicks keep it open; Escape from preview dismisses it')
    reopen(); x('key', 'ctrl+comma'); time.sleep(.3)
    x('mousemove', 420, 315); x('click', 1)
    escape()
    checks.append('Escape dismisses settings while its folder input owns focus')
    reopen(); x('key', 'ctrl+5'); x('type', 'ab'); time.sleep(.5); x('key', 'Return'); time.sleep(.3)
    escape()
    checks.append('Escape dismisses About')
    for label, query in [('compact', ''), ('expanded', 'Budget')]:
        reopen()
        if query: x('type', query); time.sleep(.3)
        x('mousemove', 65, 730); x('click', 1); time.sleep(.3)
        assert not visible(), 'Clicking another app must dismiss Lumen'
        checks.append(f'Actual outside click dismisses the {label} launcher')
    snapshot('outside-dismissed.png')
    reopen(); x('type', 'Mousepad'); time.sleep(.7)
    snapshot('icons.png')
    escape()
    checks.append('Reopen after dismissal retains working search and app icons')
    (out / 'checks.json').write_text(json.dumps(checks, indent=2))
    print('\n'.join(checks))
finally:
    if video and video.poll() is None:
        video.send_signal(2); video.wait(timeout=10)
    for process in [app, target]:
        if process and process.poll() is None:
            process.terminate(); process.wait(timeout=5)
