"""Capture a deterministic test window; no physical keyboard output."""
import argparse,ctypes as c,json,os,subprocess,sys,time
from ctypes import wintypes as w
from pathlib import Path
root=Path(__file__).resolve().parents[1];sys.path.insert(0,str(root/'examples'))
from k500_api import request,layer,profile
out=root/'test-output/capture-1.1.0';out.mkdir(parents=True,exist_ok=True)
pipe='K500-capture-test-'+str(os.getpid());parser=argparse.ArgumentParser();parser.add_argument('--host',default='dist/KBestboard-1.2.0/kbestboard-host.exe');args=parser.parse_args();exe=(root/args.host).resolve();fixture=out/'CaptureFixture.exe'
u=c.WinDLL('user32');u.FindWindowW.argtypes=[w.LPCWSTR,w.LPCWSTR];u.FindWindowW.restype=w.HWND;u.ShowWindow.argtypes=[w.HWND,c.c_int]
log=(out/'host.log').open('w',encoding='utf8')
host=subprocess.Popen([str(exe),'--headless','--no-lighting','--test-signals','--pipe',pipe,'--data',str(out/('data-'+str(os.getpid())))],stdout=log,stderr=log,creationflags=subprocess.CREATE_NO_WINDOW)
window=None
def call(op,**kw):return request(pipe,dict(op=op,**kw))
def frame(scene,settings):
    for _ in range(40):
        s=call('status',preview_scene=scene,preview_settings=settings);time.sleep(.08)
        if s['frame']['colors'][0][0]>180 and s['frame']['colors'][0][2]<30:return s
    raise AssertionError('No captured colors: '+str(s))
try:
    for _ in range(40):
        try:h=call('hello');break
        except OSError:time.sleep(.1)
    else:raise RuntimeError('host did not start')
    window=subprocess.Popen([str(fixture)],creationflags=subprocess.CREATE_NO_WINDOW)
    for _ in range(40):
        hwnd=u.FindWindowW(None,'K500 capture fixture')
        if hwnd:break
        time.sleep(.1)
    assert hwnd,'Fixture window missing'
    cap=h['config']['settings']['capture'];cap.update(application=str(fixture),application_foreground_only=False,video_fps=15,fallback=[0,1,0],region=[.05,.2,.3,.5])
    settings=dict(enabled=True,capture=cap)
    scene=dict(name='test',layers=[layer('screen_dominant')],blackout=[])
    s=frame(scene,settings);rgb=s['frame']['colors'][0];assert rgb[0]>180 and rgb[2]<30,(rgb,s['video'])
    cap['region']=[.65,.2,.3,.5];time.sleep(.2)
    for _ in range(40):
        s=call('status',preview_scene=scene,preview_settings=settings);time.sleep(.08);rgb=s['frame']['colors'][0]
        if rgb[2]>180 and rgb[0]<30:break
    else:raise AssertionError('Right crop not blue: '+str(rgb)+' '+s['video'])
    h=call('hello');cfg=h['config'];cfg['profiles'][0]['scene']['layers']=[layer('solid',(1,0,0))];cfg['profiles'][0]['plugins']['mode']='all';call('save',config=cfg,revision=h['revision'])
    pending=call('api.authorize',id='capture.plugin',name='Capture plugin',kind='plugin',keys=[1]);call('api.decide',request_id=pending['request_id'],decision='session')
    token=call('api.authorize',id='capture.plugin',name='Capture plugin',kind='plugin',keys=[1])['session']
    group=call('api.get',session=token)['group'];p=profile('capture.plugin.blue','Window overlay',[layer('screen_dominant')]);p['settings']=settings
    r=call('api.put',session=token,profile=p,revision=group['revision']);call('api.activate',session=token,profile_id=p['id'],revision=r['revision'])
    for _ in range(40):
        s=call('status');time.sleep(.08);rgb=s['frame']['colors'][0]
        if rgb[2]>180 and rgb[0]<30 and s['frame']['colors'][1]==[255,0,0]:break
    else:raise AssertionError('Plugin own window source not isolated: '+str(s['frame']['colors'][:2]))
    call('api.close',session=token)
    u.ShowWindow(hwnd,6)
    for _ in range(40):
        s=call('status',preview_scene=scene,preview_settings=settings);time.sleep(.08);rgb=s['frame']['colors'][0]
        if rgb[1]>180 and rgb[0]<30 and rgb[2]<30:break
    else:raise AssertionError('Minimized window did not fall back: '+str(rgb)+' '+s['video'])
    result=dict(ok=True,checks=['WGC application capture','left normalized crop red','right normalized crop blue','minimized source falls back','plugin profile captures its own application source'],physical_writes=0)
    (out/'results.json').write_text(json.dumps(result,indent=2),encoding='utf8');print(json.dumps(result,indent=2))
finally:
    if window:window.terminate();window.wait(timeout=10)
    host.terminate();host.wait(timeout=10);log.close()
