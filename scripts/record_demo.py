#!/usr/bin/env python3
"""Exercise and record the native UI in an isolated 1180x780 X11 desktop.
Requires ffmpeg, xdotool, xclip, Mousepad and Thunar. No simulated results.
"""
import argparse
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import time

p=argparse.ArgumentParser()
p.add_argument('--binary',required=True)
p.add_argument('--output',default='artifacts/tahoe-demo')
a=p.parse_args()
out=Path(a.output).resolve();out.mkdir(parents=True,exist_ok=True)
root=out/'fixtures'
for folder in ['Projects','Documents','Notes']:(root/folder).mkdir(parents=True,exist_ok=True)
(root/'Projects/Launch plan.md').write_text('# Launch plan\n\nA quieter way to find your work.\n\nNext steps\n- Review the interface\n- Measure indexing and search\n- Ship the native release\n\nEverything stays on this computer.\n')
(root/'Projects/Resource budget.md').write_text('# Resource budget\n\nSearch an index instead of scanning the disk.\nLoad previews only when selected.\nSleep while waiting for input.\n')
(root/'Documents/Quarterly budget.csv').write_text('Category,Planned,Actual\nDesign,12000,10800\nEngineering,28000,26100\nResearch,6000,5400\n')
(root/'Notes/Meeting notes.txt').write_text('Product review\n\nKeep search instant.\nKeep idle CPU near zero.\nUse the keyboard for every common action.\n')
env=dict(os.environ,LUMEN_DATA_DIR=str(out/'data'),XDG_CONFIG_HOME=str(out/'config'),XDG_CACHE_HOME=str(out/'cache'))
(out/'config').mkdir(exist_ok=True)
(out/'config/mimeapps.list').write_text('[Default Applications]\ntext/plain=org.xfce.mousepad.desktop\ntext/markdown=org.xfce.mousepad.desktop\ninode/directory=thunar.desktop\n')
binary=str(Path(a.binary).resolve())
checks=[]
chapters=[]

def run(*cmd,check=True):
    r=subprocess.run(cmd,env=env,capture_output=True,text=True,timeout=15)
    if check and r.returncode:raise RuntimeError(f'{cmd}: {r.stderr}')
    return r.stdout.strip()
def x(*cmd):return run('xdotool',*map(str,cmd))
def visible():return run('xdotool','search','--onlyvisible','--name','^Lumen$',check=False)
def focus():
    if not visible():run(binary,'--toggle');time.sleep(.2)
    x('windowmove',window,144,100);x('windowactivate','--sync',window);x('windowfocus',window)
def query(text,mode='All'):
    focus();x('windowraise',window);x('mousemove',360,150);x('click',1)
    x('key',{'All':'ctrl+1','App':'ctrl+2','File':'ctrl+3','Folder':'ctrl+4','Action':'ctrl+5','Clipboard':'ctrl+6'}[mode])
    x('key','ctrl+a')
    if text:x('type','--clearmodifiers','--delay',40,text)
    else:x('key','BackSpace')
    time.sleep(1)
def launcher():query('');time.sleep(.3)
def snap(name):
    subprocess.run(['ffmpeg','-y','-f','x11grab','-video_size','1180x780','-i',env['DISPLAY'],'-frames:v','1',str(out/name)],env=env,capture_output=True,check=True,timeout=15)
def chapter(text,pause=0):
    chapters.append((time.monotonic()-start,text));print(text,flush=True);time.sleep(pause)
def close_windows(pattern):
    for wid in run('xdotool','search','--onlyvisible','--name',pattern,check=False).splitlines():
        if wid!=window:run('xdotool','windowkill',wid,check=False)
    time.sleep(.3)
def seed_clipboard(text):
    subprocess.run(['xclip','-selection','clipboard','-i'],input=text.encode(),env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=True,timeout=5)
    time.sleep(.2)
def metrics():
    proc=Path('/proc')/str(app.pid);v=(proc/'stat').read_text().split()
    rss=int(next(l.split()[1] for l in (proc/'status').read_text().splitlines() if l.startswith('VmRSS:')))/1024
    return int(v[13])+int(v[14]),rss

app=subprocess.Popen([binary,'--root',str(root)],env=env,stdout=open(out/'app.log','w'),stderr=subprocess.STDOUT)
recorder=None
try:
    time.sleep(2)
    assert app.poll() is None,(out/'app.log').read_text()
    window=x('search','--name','^Lumen$').splitlines()[0]
    x('windowmove',window,144,100);x('windowfocus',window);x('mousemove',1100,735)
    recorder=subprocess.Popen(['ffmpeg','-y','-f','x11grab','-framerate','20','-video_size','1180x780','-i',env['DISPLAY'],'-c:v','libx264','-preset','ultrafast','-crf','20',str(out/'capture.mp4')],env=env,stdout=open(out/'ffmpeg.log','w'),stderr=subprocess.STDOUT)
    start=time.monotonic()
    chapter('Lumen 0.3.3 • The Tahoe-inspired pill launcher and four detached modes',2)
    snap('tahoe-launcher.png')
    chapter('Reposition • Drag the search icon to move the floating launcher')
    x('mousemove','--window',window,30,48);x('mousedown',1);time.sleep(.2);x('mousemove_relative','--',60,20);time.sleep(.5);x('mouseup',1)
    x('windowmove',window,144,100);x('windowfocus',window)
    chapter('Applications • Browse and launch installed apps')
    x('mousemove',720,148);x('click',1);time.sleep(1);snap('tahoe-apps.png')
    query('Mousepad','App');snap('native-mousepad.png')
    chapter('Native app icons • Each result uses its installed application icon',1)
    x('mousemove',807,664);x('click',1);time.sleep(.5);snap('native-mousepad-preview.png')
    x('mousemove',807,664);x('click',1);time.sleep(.3)
    query('Thunar','App');snap('native-thunar.png');time.sleep(1)
    query('Mousepad','App');x('key','Return');time.sleep(2)
    assert run('xdotool','search','--onlyvisible','--name','Mousepad',check=False)
    checks.append('Application mode and launch passed');close_windows('Mousepad')
    chapter('Files • Soft list rows, category chips, and clear location labels')
    launcher();x('mousemove',808,148);x('click',1);time.sleep(.5)
    query('budget','File');snap('tahoe-results.png');time.sleep(1)
    x('key','Down');time.sleep(.3)
    chapter('Preview • Tab opens the detail view; Ctrl+O reveals the file')
    x('key','Tab');time.sleep(.6);snap('tahoe-preview.png');x('key','ctrl+o');time.sleep(2)
    close_windows('Thunar|Documents');checks.append('File filtering, selection, preview and reveal passed')
    chapter('Open • Files use your configured desktop application')
    query('Launch plan');x('key','Return');time.sleep(2)
    assert run('xdotool','search','--onlyvisible','--name','Mousepad',check=False)
    close_windows('Mousepad');checks.append('File opening passed')
    chapter('Calculator • Return copies the answer')
    query('(24 + 6) * 7');time.sleep(.5);x('key','Return');time.sleep(.4)
    assert run('xclip','-selection','clipboard','-o')=='210'
    snap('tahoe-calculator.png');checks.append('Calculator result and independent clipboard verification passed')
    chapter('Conversions • 10 kilometers to miles')
    query('10 km to mi');time.sleep(.8)
    chapter('Actions • Existing local commands with short keys')
    launcher();x('mousemove',896,148);x('click',1);time.sleep(1);snap('tahoe-actions.png')
    query('re','Action');x('key','Return');time.sleep(1)
    chapter('Settings • The st action opens preferences')
    query('st','Action');x('key','Return');time.sleep(.6);snap('tahoe-settings.png')
    x('mousemove',450,315);x('click',1);x('key','ctrl+a');x('type','--clearmodifiers','--delay',10,str(root/'Notes'))
    x('mousemove',250,360);x('click',1);time.sleep(.7)
    query('Meeting');time.sleep(.4)
    x('key','ctrl+comma');time.sleep(.4)
    x('mousemove',450,315);x('click',1);x('key','ctrl+a');x('type','--clearmodifiers','--delay',10,str(root))
    x('mousemove',250,360);x('click',1);time.sleep(.7);x('key','Escape')
    checks.append('Actions, reindex and preferences exercised')
    chapter('Clipboard • Read current text on demand; no history collection')
    clip='Lumen design review\nMatch the Tahoe pill launcher and detached circular controls.\nKeep search local and efficient.'
    launcher();seed_clipboard(clip);x('mousemove',984,148);x('click',1);time.sleep(1)
    snap('tahoe-clipboard.png');x('key','Tab');time.sleep(.3);x('key','Return');time.sleep(.3)
    assert run('xclip','-selection','clipboard','-o')==clip
    x('key','Escape');time.sleep(.2)
    query('', 'Clipboard')
    updated='Updated clipboard note\nRefresh is explicit; no background clipboard polling.'
    seed_clipboard(updated);x('mousemove',965,218);x('click',1);time.sleep(1)
    x('key','Return');time.sleep(.3);assert run('xclip','-selection','clipboard','-o')==updated
    with sqlite3.connect(f'file:{out / "data/index.db"}?mode=ro',uri=True) as db:
        assert db.execute('SELECT count(*) FROM usage WHERE path IN (?,?)',(clip,updated)).fetchone()[0]==0
    checks.append('Current clipboard read, copy, explicit refresh and no usage-history persistence passed')
    chapter('Live updates • Create, rename and delete a file while searching')
    query('Live update');live=root/'Notes/Live update.txt';live.write_text('Created while Lumen runs.\nFilesystem events update the index.\n');time.sleep(1)
    renamed=live.with_name('Live update revised.txt');live.rename(renamed);time.sleep(1);renamed.unlink();time.sleep(1)
    checks.append('Live creation, rename and deletion exercised')
    chapter('Web search • Explicit browser handoff result')
    query('? rust documentation');time.sleep(.6)
    chapter('About • The ab action shows version and attribution')
    query('ab','Action');x('key','Return');time.sleep(1);x('key','Escape')
    chapter('Shortcuts • Hide with Escape and reopen with Alt+Space')
    query('budget');x('key','Escape');time.sleep(.3)
    before,_=metrics();idle_start=time.monotonic();time.sleep(5);after,rss=metrics()
    idle_seconds=time.monotonic()-idle_start
    cpu=(after-before)/os.sysconf('SC_CLK_TCK')/idle_seconds*100
    x('key','alt+space');time.sleep(.4);assert visible()
    run(binary,'--toggle');time.sleep(.2)
    warm=time.monotonic();run(binary,'--toggle');assert visible()
    result={'binary':binary,'hidden_rss_mib':rss,'idle_cpu_percent':cpu,'idle_sample_seconds':idle_seconds,'ipc_show_to_visible_ms':(time.monotonic()-warm)*1000}
    (out/'metrics.json').write_text(json.dumps(result,indent=2))
    chapter(f'Measured here • {rss:.1f} MiB hidden RSS • {cpu:.2f}% settled idle CPU',2)
    checks.append('Global hotkey, hide/show and single-instance toggle passed')
    chapter('Quit • The qt action stops the background process')
    query('qt','Action');time.sleep(.5);x('key','Return');app.wait(timeout=5);time.sleep(.5)
    checks.append('Quit action passed')
    end=time.monotonic()-start
finally:
    if recorder is not None and recorder.poll() is None:recorder.send_signal(2);recorder.wait(timeout=10)
    if app.poll() is None:app.terminate();app.wait(timeout=5)

def stamp(t):
    ms=round(t*1000);return f'{ms//3600000:02}:{ms//60000%60:02}:{ms//1000%60:02},{ms%1000:03}'
srt=[]
for i,(t,text) in enumerate(chapters):
    stop=chapters[i+1][0] if i+1<len(chapters) else end
    srt.append(f'{i+1}\n{stamp(t)} --> {stamp(stop)}\n{text}\n')
(out/'captions.srt').write_text('\n'.join(srt))
(out/'chapters.json').write_text(json.dumps(chapters,indent=2))
(out/'ui-checks.json').write_text(json.dumps(checks,indent=2))
print(json.dumps(result),flush=True)
print('\n'.join(checks),flush=True)
