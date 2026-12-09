#!/usr/bin/env python3
"""Record the real Linux UI. Requires X11, ffmpeg, xdotool, xclip and Mousepad/Thunar.

Run in an isolated demo desktop: this script opens/closes its own demo app windows.
No simulated UI or fabricated search results are used.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import time

parser = argparse.ArgumentParser()
parser.add_argument('--binary', required=True)
parser.add_argument('--output', default='artifacts/demo')
args = parser.parse_args()
out = Path(args.output).resolve()
out.mkdir(parents=True, exist_ok=True)
root = out / 'fixtures'
for folder in ['Projects', 'Documents', 'Notes']:
    (root / folder).mkdir(parents=True, exist_ok=True)
(root/'Projects/Launch plan.md').write_text('# Launch plan\n\nA quieter way to find your work.\n\nNext steps\n- Review the interface\n- Measure indexing and search\n- Ship the first native release\n\nEverything stays on this computer.\n')
(root/'Projects/Resource budget.md').write_text('# Resource budget\n\nSearch an index instead of scanning the disk.\nLoad previews only when selected.\nSleep while waiting for input.\n')
(root/'Documents/Quarterly budget.csv').write_text('Category,Planned,Actual\nDesign,12000,10800\nEngineering,28000,26100\nResearch,6000,5400\n')
(root/'Notes/Meeting notes.txt').write_text('Product review\n\nKeep search instant.\nKeep idle CPU near zero.\nUse the keyboard for every common action.\n')
env = dict(os.environ, LUMEN_DATA_DIR=str(out/'data'), XDG_CONFIG_HOME=str(out/'config'), XDG_CACHE_HOME=str(out/'cache'))
(out/'config').mkdir(exist_ok=True)
(out/'config/mimeapps.list').write_text('[Default Applications]\ntext/plain=org.xfce.mousepad.desktop\ntext/markdown=org.xfce.mousepad.desktop\ninode/directory=thunar.desktop\n')

def run(*cmd, check=True):
    r = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=15)
    if check and r.returncode:
        raise RuntimeError(f'{cmd}: {r.stderr}')
    return r.stdout.strip()

def x(*cmd):
    return run('xdotool', *map(str, cmd))

def ensure_visible():
    if not run('xdotool','search','--onlyvisible','--name','^Lumen$',check=False):
        run(str(Path(args.binary).resolve()),'--toggle')
        time.sleep(.2)
    x('windowfocus',window)

def snapshot(name):
    subprocess.run(['ffmpeg','-y','-f','x11grab','-video_size','1180x780','-i',env['DISPLAY'],'-frames:v','1',str(out/name)],env=env,capture_output=True,check=True)

def query(text):
    ensure_visible()
    x('windowraise', window)
    x('windowfocus', window)
    x('mousemove', 400, 198)
    x('click', 1)
    x('key', 'ctrl+a')
    x('type', '--clearmodifiers', '--delay', '45', text)
    time.sleep(.6)

def kill_demo_windows(pattern):
    for wid in run('xdotool', 'search', '--onlyvisible', '--name', pattern, check=False).splitlines():
        if wid != window:
            run('xdotool', 'windowkill', wid, check=False)
    time.sleep(.3)

def metrics():
    p = Path('/proc')/str(app.pid)
    fields = (p/'stat').read_text().split()
    rss = int(next(l.split()[1] for l in (p/'status').read_text().splitlines() if l.startswith('VmRSS:')))
    return int(fields[13])+int(fields[14]), rss/1024

chapters = []
def chapter(text, wait=1):
    chapters.append((time.monotonic()-start, text))
    print(text, flush=True)
    time.sleep(wait)

app = subprocess.Popen([str(Path(args.binary).resolve()), '--root', str(root)], env=env, stdout=open(out/'app.log', 'w'), stderr=subprocess.STDOUT)
recorder = None
try:
    time.sleep(2)
    if app.poll() is not None:
        raise RuntimeError((out/'app.log').read_text())
    window = x('search', '--name', '^Lumen$').splitlines()[0]
    x('windowmove', window, 236, 150)
    x('windowfocus', window)
    run('xsetroot', '-solid', '#28394e', check=False)
    x('mousemove', 1100, 735)
    width, height = map(int, x('getdisplaygeometry').split())
    recorder = subprocess.Popen(['ffmpeg', '-y', '-f', 'x11grab', '-framerate', '20', '-video_size', f'{width}x{height}', '-i', env['DISPLAY'], '-c:v', 'libx264', '-preset', 'ultrafast', '-crf', '20', str(out/'capture.mp4')], env=env, stdout=open(out/'ffmpeg.log','w'), stderr=subprocess.STDOUT)
    start = time.monotonic()
    chapter('Lumen 0.2 • A Spotlight-style search bar, built in native Rust', 2)
    snapshot('spotlight-collapsed.png')
    chapter('Reposition • Drag the search icon to move the floating bar',0)
    x('mousemove','--window',window,30,48)
    x('mousedown',1)
    time.sleep(.2)
    x('mousemove_relative','--',60,20)
    time.sleep(.6)
    x('mouseup',1)
    time.sleep(.5)
    x('windowmove',window,236,150)
    x('windowfocus',window)
    x('key','Return')
    time.sleep(.2)
    assert run('xdotool','search','--onlyvisible','--name','^Lumen$',check=False)
    chapter('File search • Ranked results and on-demand text previews', 0)
    query('budget')
    snapshot('spotlight-results.png')
    time.sleep(2)
    x('key', 'Down')
    time.sleep(2)
    chapter('Fuzzy matching • Type a subsequence, then narrow to files', 0)
    query('rsrcbdgt')
    x('key', 'ctrl+3')
    time.sleep(2)
    x('key', 'ctrl+1')
    chapter('Calculator • Evaluate arithmetic and press Enter to copy', 0)
    query('(24 + 6) * 7')
    snapshot('spotlight-calculator.png')
    time.sleep(1)
    x('key', 'Return')
    time.sleep(.4)
    assert run('xclip', '-selection', 'clipboard', '-o') == '210'
    time.sleep(1)
    chapter('Unit conversion • 10 kilometers to miles', 0)
    query('10 km to mi')
    time.sleep(2)
    chapter('Apps • Find and launch the installed Mousepad editor', 0)
    query('Mousepad')
    x('key', 'ctrl+2')
    time.sleep(1)
    x('key', 'Return')
    time.sleep(2)
    assert run('xdotool','search','--onlyvisible','--name','Mousepad',check=False)
    time.sleep(1)
    kill_demo_windows('Mousepad')
    ensure_visible()
    x('key', 'ctrl+1')
    chapter('Open files • Hand off to the configured desktop application', 0)
    query('Launch plan')
    time.sleep(1)
    x('key', 'Return')
    time.sleep(3)
    kill_demo_windows('Mousepad')
    chapter('Reveal • Ctrl+O opens the containing folder', 0)
    query('Launch plan')
    x('key', 'ctrl+o')
    time.sleep(3)
    kill_demo_windows('Thunar|Projects')
    chapter('Folders • Filter results and preview folder contents', 0)
    query('Projects')
    x('key', 'ctrl+4')
    time.sleep(2)
    x('key', 'ctrl+1')
    chapter('Copy path • Ctrl+Shift+C copies the selected file location', 0)
    query('Meeting')
    x('key', 'ctrl+shift+c')
    time.sleep(.4)
    assert run('xclip', '-selection', 'clipboard', '-o').endswith('Meeting notes.txt')
    time.sleep(1)
    chapter('Live indexing • A file created now appears without a rescan', 0)
    query('Live update')
    live = root/'Notes/Live update.txt'
    live.write_text('Created while Lumen is running.\nFilesystem events update the index automatically.\n')
    time.sleep(2)
    chapter('Live indexing • Rename the file, then delete it', 0)
    renamed = live.with_name('Live update revised.txt')
    live.rename(renamed)
    time.sleep(2)
    renamed.unlink()
    time.sleep(2)
    chapter('Web search • Explicit browser handoff; search result shown here', 0)
    query('? rust documentation')
    time.sleep(2)
    chapter('Settings • Ctrl+, opens the compact preferences view', 0)
    x('key','ctrl+comma')
    time.sleep(.6)
    snapshot('spotlight-settings.png')
    x('mousemove',424,389)
    x('click',1)
    time.sleep(.7)
    chapter('Settings • Change the indexed folder, then restore it', 0)
    x('mousemove',450,343)
    x('click',1)
    x('key','ctrl+a')
    x('type','--clearmodifiers','--delay','10',str(root/'Notes'))
    x('mousemove',328,389)
    x('click',1)
    time.sleep(1)
    query('Meeting')
    time.sleep(.7)
    x('key','ctrl+comma')
    time.sleep(.3)
    x('mousemove',450,343)
    x('click',1)
    x('key','ctrl+a')
    x('type','--clearmodifiers','--delay','10',str(root))
    x('mousemove',328,389)
    x('click',1)
    time.sleep(.8)
    x('key','Escape')
    query('budget')
    chapter('Global shortcut • Escape hides; Alt+Space brings the palette back', 0)
    x('key', 'Escape')
    time.sleep(1)
    before, _ = metrics()
    idle_start = time.monotonic()
    time.sleep(5)
    after, rss = metrics()
    idle_seconds = time.monotonic()-idle_start
    cpu = (after-before)/os.sysconf('SC_CLK_TCK')/idle_seconds*100
    result = {'binary':str(Path(args.binary).resolve()),'hidden_rss_mib':rss,'idle_cpu_percent':cpu,'idle_sample_seconds':idle_seconds}
    (out/'metrics.json').write_text(json.dumps(result,indent=2))
    x('key', 'alt+space')
    time.sleep(.6)
    assert run('xdotool','search','--onlyvisible','--name','^Lumen$',check=False)
    # Exercise the desktop/compositor shortcut fallback using real IPC.
    run(str(Path(args.binary).resolve()), '--toggle')
    time.sleep(.3)
    warm_start=time.monotonic()
    run(str(Path(args.binary).resolve()), '--toggle')
    assert run('xdotool','search','--onlyvisible','--name','^Lumen$',check=False)
    result['ipc_show_to_visible_ms']=(time.monotonic()-warm_start)*1000
    (out/'metrics.json').write_text(json.dumps(result,indent=2))
    chapter(f'Measured here • {rss:.1f} MiB hidden RSS • {cpu:.2f}% settled idle CPU',2)
    chapter('About • Version, original source license and toolkit attribution',0)
    x('windowfocus',window)
    x('key','ctrl+comma')
    time.sleep(.3)
    x('mousemove',315,576)
    x('click',1)
    time.sleep(1.5)
    chapter('Cross-platform • Windows build supplied; Windows runtime checks remain',1)
    x('key','Escape')
    chapter('Quit • Settings → Quit stops the background process',0)
    x('key','ctrl+comma')
    time.sleep(.3)
    x('mousemove',876,576)
    x('click',1)
    app.wait(timeout=4)
    time.sleep(1)
    end=time.monotonic()-start
    recorder.communicate(input=None, timeout=.01) if recorder.poll() is not None else None
finally:
    if recorder is not None and recorder.poll() is None:
        recorder.send_signal(2)
        recorder.wait(timeout=10)
    if app.poll() is None:
        app.terminate()
        app.wait(timeout=5)

def stamp(t):
    ms=round(t*1000)
    return f'{ms//3600000:02}:{ms//60000%60:02}:{ms//1000%60:02},{ms%1000:03}'

srt=[]
for i,(t,text) in enumerate(chapters):
    stop=chapters[i+1][0] if i+1<len(chapters) else end
    srt.append(f'{i+1}\n{stamp(t)} --> {stamp(stop)}\n{text}\n')
(out/'captions.srt').write_text('\n'.join(srt))
(out/'chapters.json').write_text(json.dumps(chapters,indent=2))
print(json.dumps(result),flush=True)
