"""Measure actual WPF paints in a visible isolated editor; no HID or input injection."""
import argparse,json,subprocess,time
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--host',required=True);args=p.parse_args()
root=Path(__file__).resolve().parents[1];exe=(root/args.host).resolve();out=root/'test-output/visual-1.1.0';out.mkdir(parents=True,exist_ok=True)
log=(out/'host.log').open('w',encoding='utf-8');pipe='K500-visual-preview-test'
host=subprocess.Popen([str(exe),'--headless','--no-lighting','--data',str(out/'data'),'--pipe',pipe],stdout=log,stderr=log,creationflags=subprocess.CREATE_NO_WINDOW)
try:
    time.sleep(.7)
    editor=subprocess.Popen([str(exe.parent/'KBestboard.exe'),'--pipe',pipe,'--visual-test','--screenshot',str(out/'editor.png')])
    editor.wait(timeout=45);assert editor.returncode==0
    result=json.loads((out/'editor.png.json').read_text(encoding='utf8'));print(json.dumps(result,indent=2))
    assert result['preview_fps_measured']>=45,'Preview paints fell below 45 fps'
finally:
    if host.poll() is None:host.terminate();host.wait(timeout=5)
    log.close()
