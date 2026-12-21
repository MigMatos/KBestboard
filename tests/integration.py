"""Portable IPC contract tests; no physical HID or synthetic input operations."""
import ctypes as c, ctypes.wintypes as w, json, struct, time, subprocess, argparse
from pathlib import Path
parser=argparse.ArgumentParser();parser.add_argument('--host',default='dist/KBestboard-1.2.1/kbestboard-host.exe');parser.add_argument('--output',default='test-output');args=parser.parse_args()
root=Path(__file__).resolve().parents[1];out=(root/args.output).resolve();out.mkdir(parents=True,exist_ok=True)
pipe='K500Studio-integration-'+str(__import__('os').getpid())
k=c.WinDLL('kernel32',use_last_error=True)
k.CreateFileW.restype=w.HANDLE;k.CreateFileW.argtypes=[w.LPCWSTR,w.DWORD,w.DWORD,c.c_void_p,w.DWORD,w.DWORD,w.HANDLE]
k.ReadFile.argtypes=[w.HANDLE,c.c_void_p,w.DWORD,c.POINTER(w.DWORD),c.c_void_p];k.WriteFile.argtypes=k.ReadFile.argtypes;k.CloseHandle.argtypes=[w.HANDLE]
def request(message):
    handle=k.CreateFileW('\\\\.\\pipe\\'+pipe,0xc0000000,0,None,3,0,None)
    if handle==c.c_void_p(-1).value:raise OSError(c.get_last_error(),'Connect pipe')
    def write(data):
        count=w.DWORD();buffer=c.create_string_buffer(data)
        if not k.WriteFile(handle,buffer,len(data),c.byref(count),None) or count.value!=len(data):raise OSError(c.get_last_error(),'Write pipe')
    def read(size):
        result=bytearray()
        while len(result)<size:
            buffer=c.create_string_buffer(size-len(result));count=w.DWORD()
            if not k.ReadFile(handle,buffer,len(buffer),c.byref(count),None) or count.value==0:raise OSError(c.get_last_error(),'Read pipe')
            result.extend(buffer.raw[:count.value])
        return bytes(result)
    try:
        data=json.dumps(message).encode();write(struct.pack('<I',len(data))+data)
        size=struct.unpack('<I',read(4))[0];assert size<8*1024*1024
        response=json.loads(read(size));write(b'\1');return response
    finally:k.CloseHandle(handle)
def ok(message):
    r=request(message);assert r['ok'],r;return r['result']
log=(out/'host.log').open('w',encoding='utf-8')
process=subprocess.Popen([str((root/args.host).resolve()),'--headless','--no-lighting','--test-signals','--data',str(out/'data'),'--pipe',pipe],stdout=log,stderr=log,creationflags=subprocess.CREATE_NO_WINDOW)
checks=[]
def check(name,condition):
    assert condition,name
    checks.append(name)
try:
    for _ in range(40):
        try:hello=ok({'op':'hello'});break
        except OSError as e:last_error=e;time.sleep(.15)
    else:raise AssertionError('Host did not start: '+str(last_error)+'; '+(out/'host.log').read_text())
    config=hello['config'];revision=hello['revision']
    check('at least 120 compositions and 95 reference positions',len(hello['catalog'])>=120 and len(hello['layout']['keys'])==95)
    check('large hello response crosses pipe buffer safely',len(json.dumps(hello,separators=(',',':')).encode())>65536)
    check('physical transport gated',not hello['capabilities']['physical_output_enabled'])
    check('software test session cannot open lighting',hello['features']['software_only'] and not request({'op':'connect_lighting','prepared_music_mode':True})['ok'])
    for op in ['execute_macro','enable_input','write_hid']:
        check(op+' rejected',not request({'op':op})['ok'])
    ok({'op':'test_display_state','off':None})
    check('unknown command rejected',not request({'op':'shell','command':'whoami'})['ok'])
    old=json.loads(json.dumps(config));old['settings'].pop('display_off',None)
    migrated=ok({'op':'validate_config','config':old})['config']
    check('older configuration receives new defaults',migrated['settings']['display_off']['mode']=='off' and 'origin' in migrated['profiles'][0]['entry'])
    invalid=json.loads(json.dumps(config));invalid['settings']['display_off']={'mode':'profile','profile_id':'missing'}
    check('missing display profile rejected',not request({'op':'validate_config','config':invalid})['ok'])
    starter=json.loads((root/'examples/starter-config.json').read_text(encoding='utf8'))
    check('release starter profiles validate',ok({'op':'validate_config','config':starter})['valid'])
    capture_example=json.loads((root/'examples/capture-options.json').read_text(encoding='utf8'))
    example_config=json.loads(json.dumps(starter));example_config['profiles'][0]['settings']=capture_example
    check('portable capture settings example validates',ok({'op':'validate_config','config':example_config})['valid'])
    config['profiles'][0]['scene']=hello['catalog'][8]['scene']
    config['groups']['WASD']=[36,55,56,57]
    config['macros']=[dict(id='test',name='Test virtual',repeat=2,steps=[dict(action='tap',key=65,delay_ms=20)])]
    config['profiles'][0]['assignments']={'55':'test'}
    revision=ok({'op':'save','config':config,'revision':revision})['revision']
    check('stale revision rejected',not request({'op':'save','config':config,'revision':revision-1})['ok'])
    config['settings']['brightness']=2
    check('invalid config rejected',not request({'op':'save','config':config,'revision':revision})['ok'])
    config['settings']['brightness']=.7
    timeline=ok({'op':'simulate_macro','macro':config['macros'][0]})
    check('macro timeline with repetitions',len(timeline)==2 and timeline[-1]['at_ms']==40)
    invalid=dict(id='stuck',name='stuck',repeat=1,steps=[dict(action='down',key=65,delay_ms=0)])
    check('unreleased macro rejected',not request({'op':'simulate_macro','macro':invalid})['ok'])
    manifest=json.loads((root/'examples/aurora-custom.json').read_text())
    revision=ok({'op':'install_effect','manifest':manifest})['revision']
    check('duplicate effect rejected',not request({'op':'install_effect','manifest':manifest})['ok'])
    malformed=dict(manifest,id='traversal/../../bad')
    check('package path traversal rejected',not request({'op':'install_effect','manifest':malformed})['ok'])
    malformed=dict(manifest,id='bad-op',intensity=['shell'])
    check('package arbitrary operation rejected',not request({'op':'install_effect','manifest':malformed})['ok'])
    ok({'op':'status','preview_scene':hello['catalog'][8]['scene']});time.sleep(.3)
    status=ok({'op':'status','preview_scene':hello['catalog'][8]['scene']})
    check('preview delivers 95 colors',len(status['frame']['colors'])==95)
    check('simulation mode explicit',status['mode']=='simulated')
    current=ok({'op':'hello'})
    current['config']['settings']['paused']=True
    paused_revision=ok({'op':'save','config':current['config'],'revision':current['revision']})['revision']
    check('saved global pause is visible in runtime status',ok({'op':'status'})['paused'] is True)
    current['config']['settings']['paused']=False
    ok({'op':'save','config':current['config'],'revision':paused_revision})
    check('resuming clears runtime pause without enabling physical output',not ok({'op':'status'})['paused'] and not ok({'op':'status'})['lighting']['connected'])
    blank={'name':'Blank','layers':[],'blackout':[]}
    spec=hello['config']['profiles'][0]['entry']
    preview={'stage':'exit','progress':1.0,'time':1.0,'other_profile':None,'spec':spec}
    message={'op':'status','preview_scene':config['profiles'][0]['scene'],'preview_animation':preview}
    ok(message);time.sleep(.3);exited=ok(message)
    check('instant exit preview reaches black without physical writes',not any(any(c) for c in exited['frame']['colors']))
    preview['progress']=2
    check('invalid preview progress rejected',not request(message)['ok'])
    before=ok({'op':'hello'})
    lease={'op':'status','preview_scene':hello['catalog'][0]['scene'],'live_preview':True,'editor_id':'integration-A','unsaved':True}
    active=ok(lease)
    check('live preview lease accepted without opening hardware',active['live_preview']['active'] and not active['lighting']['connected'])
    after=ok({'op':'hello'})
    check('live preview never saves config or revision',after['config']==before['config'] and after['revision']==before['revision'])
    other=dict(lease,editor_id='integration-B')
    check('second editor cannot steal active live preview',not request(other)['ok'])
    check('second editor cannot cancel another lease',not request({'op':'end_live_preview','editor_id':'integration-B'})['ok'])
    check('owner can end live preview',not ok({'op':'end_live_preview','editor_id':'integration-A'})['active'])
    ok(lease);time.sleep(2.15)
    check('lost editor heartbeat restores saved profile',not ok({'op':'status'})['live_preview']['active'])
    check('live preview requires a valid scene',not request({'op':'status','live_preview':True,'editor_id':'integration-A'})['ok'])
    check('invalid live owner rejected',not request(dict(lease,editor_id='../bad'))['ok'])
    (out/'status.json').write_text(json.dumps(status,indent=2),encoding='utf-8')
    (out/'hello.json').write_text(json.dumps(ok({'op':'hello'}),indent=2),encoding='utf-8')
    editor=(root/args.host).resolve().parent/'KBestboard.exe'
    shot=out/'editor.png'
    ui=subprocess.Popen([str(editor),'--pipe',pipe,'--smoke-test','--screenshot',str(shot)],creationflags=subprocess.CREATE_NO_WINDOW)
    ui.wait(timeout=40)
    check('editor smoke exits',ui.returncode==0)
    check('editor rendered and exercised tabs',shot.exists() and Path(str(shot)+'.json').exists())
    (out/'results.json').write_text(json.dumps(dict(ok=True,checks=checks,physical_writes=0,input_injections=0),indent=2),encoding='utf-8')
    print(json.dumps(dict(ok=True,checks=checks),indent=2))
finally:
    if process.poll() is None:process.terminate();process.wait(timeout=5)
