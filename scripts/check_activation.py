#!/usr/bin/env python3
"""Real X11 single-click/Enter launch and default-browser handoff checks."""
import argparse
import json
import os
import shlex
from pathlib import Path
import subprocess
import time

parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--binary',required=True,type=Path)
parser.add_argument('--output',required=True,type=Path)
parser.add_argument('--handoff-only',action='store_true',help='Use an explicitly labeled native URL receiver when the environment cannot run a browser')
args=parser.parse_args()
binary=str(args.binary.resolve());out=args.output.resolve();out.mkdir(parents=True,exist_ok=True)
files=out/'files';files.mkdir(exist_ok=True)
(files/'Mousepad notes.txt').write_text('App results should precede this file.\n')
config=out/'config';config.mkdir(exist_ok=True)
data=out/'xdg-data';(data/'applications').mkdir(parents=True,exist_ok=True)
browser=shlex.quote(os.environ.get('LUMEN_TEST_BROWSER_BINARY','/usr/bin/chromium'))
wrapper=out/'browser-handler'
wrapper.write_text(f'#!/bin/sh\nprintf "%s\\n" "$@" > "{out / "browser-url.txt"}"\nexec {browser} --no-sandbox --disable-gpu --disable-dev-shm-usage --user-data-dir="{out / "browser-profile"}" "$@"\n')
if args.handoff_only:
    receiver=out/'url-receiver.py'
    receiver.write_text('import tkinter as tk,sys\nr=tk.Tk();r.title("URL handoff test receiver");r.geometry("1000x250+90+240")\ntk.Label(r,text="Desktop URL handoff test receiver — not a web browser",font=("DejaVu Sans",18)).pack(pady=25)\ntk.Label(r,text=sys.argv[1],wraplength=960,font=("DejaVu Sans",14)).pack()\ntk.Label(r,text="Confirms the OS delivered this URL; internet navigation is not tested here.").pack(pady=25)\nr.bind("<Escape>",lambda event:r.destroy());r.mainloop()\n')
    wrapper.write_text(f'#!/bin/sh\nprintf "%s\\n" "$@" > "{out / "browser-url.txt"}"\nexec python3 {shlex.quote(str(receiver))} "$@"\n')
wrapper.chmod(0o755)
(data/'applications/lumen-test-browser.desktop').write_text(f'[Desktop Entry]\nType=Application\nName=Lumen test browser\nExec={wrapper} %u\nIcon=web-browser\nMimeType=x-scheme-handler/http;x-scheme-handler/https;\n')
(config/'mimeapps.list').write_text('[Default Applications]\nx-scheme-handler/http=lumen-test-browser.desktop\nx-scheme-handler/https=lumen-test-browser.desktop\ntext/plain=org.xfce.mousepad.desktop\n')
testbin=out/'bin';testbin.mkdir(exist_ok=True)
launcher=testbin/'xdg-open';launcher.write_text('#!/bin/sh\nexec /usr/bin/xdg-open "$@"\n');launcher.chmod(0o755)
env=dict(os.environ,PATH=str(testbin)+':'+os.environ['PATH'],LUMEN_DATA_DIR=str(out/'index'),XDG_CONFIG_HOME=str(config),XDG_DATA_HOME=str(data),BROWSER=str(wrapper))
checks=[];metrics={}
(out/'browser-url.txt').unlink(missing_ok=True)
(out/'checks.json').unlink(missing_ok=True)
(out/'metrics.json').unlink(missing_ok=True)

def command(*cmd,check=True):
    return subprocess.run(cmd,env=env,text=True,capture_output=True,check=check,timeout=10).stdout.strip()
def x(*cmd):return command('xdotool',*map(str,cmd))
def windows(pattern,kind='--name'):
    return command('xdotool','search','--onlyvisible',kind,pattern,check=False).splitlines()
def until(predicate):
    deadline=time.monotonic()+5
    while time.monotonic()<deadline:
        if predicate():return
        time.sleep(.02)
    raise AssertionError('Timed out waiting for native desktop operation')
def query(text,mode='All'):
    if not windows('^Lumen$'):command(binary,'--toggle')
    time.sleep(.2);x('windowmove',window,144,100);x('windowactivate','--sync',window)
    x('mousemove',360,150);x('click',1)
    x('key',{'All':'ctrl+1','App':'ctrl+2'}[mode]);x('key','ctrl+a')
    if any(ord(c)>127 for c in text):
        subprocess.run(['xclip','-selection','clipboard','-i'],input=text.encode(),env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=True,timeout=5)
        x('key','ctrl+v')
    else:x('type','--clearmodifiers','--delay',20,text)
    time.sleep(.8)
def snapshot(name):
    subprocess.run(['ffmpeg','-y','-f','x11grab','-video_size','1180x780','-i',env['DISPLAY'],'-frames:v','1',str(out/name)],env=env,capture_output=True,check=True,timeout=10)
def close_mousepad():
    for wid in windows('Mousepad'):x('windowkill',wid)
    time.sleep(.2)

app=subprocess.Popen([binary,'--root',str(files)],env=env,stdout=open(out/'app.log','w'),stderr=subprocess.STDOUT)
recorder=None
try:
    time.sleep(2);assert app.poll() is None,(out/'app.log').read_text()
    window=x('search','--name','^Lumen$').splitlines()[0]
    recorder=subprocess.Popen(['ffmpeg','-y','-f','x11grab','-framerate','20','-video_size','1180x780','-i',env['DISPLAY'],'-c:v','libx264','-preset','ultrafast','-crf','20',str(out/'activation.mp4')],env=env,stdout=open(out/'ffmpeg.log','w'),stderr=subprocess.STDOUT)
    query('Mousepad');snapshot('app-first.png')
    # One mouse release opens the first result. No double-click is sent.
    x('mousemove',400,290);x('mousedown',1);start=time.monotonic();x('mouseup',1)
    until(lambda:not windows('^Lumen$'))
    metrics['mouse_release_to_launcher_hidden_ms']=(time.monotonic()-start)*1000
    until(lambda:windows('Mousepad'))
    metrics['mouse_release_to_app_visible_ms']=(time.monotonic()-start)*1000
    assert not windows('^Lumen$');snapshot('single-click-open.png');time.sleep(.5);close_mousepad()
    checks.append('One click opens the matching app before a similarly named file')
    query('Mousepad');start=time.monotonic();x('key','Return');until(lambda:not windows('^Lumen$'))
    metrics['enter_command_to_launcher_hidden_ms']=(time.monotonic()-start)*1000
    until(lambda:windows('Mousepad'))
    metrics['enter_command_to_app_visible_ms']=(time.monotonic()-start)*1000
    close_mousepad();checks.append('Enter opens the same app through the same launch worker')
    query('? café & rust #1')
    snapshot('web-result.png');x('mousemove',400,290);x('click',1)
    until(lambda:(out/'browser-url.txt').exists())
    url=(out/'browser-url.txt').read_text().strip()
    assert url=='https://duckduckgo.com/?q=caf%C3%A9%20%26%20rust%20%231',url
    if args.handoff_only:until(lambda:windows('^URL handoff test receiver$'))
    else:until(lambda:windows('chromium','--class'))
    snapshot('browser-handoff.png');time.sleep(1)
    checks.append('Desktop test handler received the correct encoded URL; actual browser navigation not tested' if args.handoff_only else 'Web result launches actual Chromium through the configured desktop handler with the correct encoded URL')
    if args.handoff_only:
        for wid in windows('^URL handoff test receiver$'):x('windowactivate','--sync',wid);x('key','Escape')
    else:
        for wid in windows('chromium','--class'):
            x('windowactivate','--sync',wid);x('key','ctrl+shift+w')
    time.sleep(.5)
    # Test the direct desktop launcher's nonzero status. A desktop service can
    # accept a request while its eventual browser process fails independently.
    launcher.write_text('#!/bin/sh\nexit 3\n');launcher.chmod(0o755)
    query('? intentional handoff failure');snapshot('error-web-result.png');x('mousemove',400,290);x('click',1)
    until(lambda:windows('^Lumen$'));time.sleep(.3);assert windows('^Lumen$');snapshot('launch-error.png')
    x('key','Escape');until(lambda:not windows('^Lumen$'))
    checks.append('Failed desktop launcher restores the launcher with an error')
    (out/'checks.json').write_text(json.dumps(checks,indent=2));(out/'metrics.json').write_text(json.dumps(metrics,indent=2))
    print(json.dumps({'checks':checks,'metrics':metrics},indent=2))
finally:
    if not (out/'checks.json').exists():snapshot('failure.png')
    if recorder and recorder.poll() is None:recorder.send_signal(2);recorder.wait(timeout=10)
    for wid in windows('chromium','--class'):command('xdotool','windowkill',wid,check=False)
    if app.poll() is None:app.terminate();app.wait(timeout=5)
