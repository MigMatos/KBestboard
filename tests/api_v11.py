"""Isolated software fixtures: no USB, no synthetic keyboard input, dummy grants."""
import argparse,copy,json,os,subprocess,sys,time
from pathlib import Path
root=Path(__file__).resolve().parents[1];sys.path.insert(0,str(root/'examples'))
from k500_api import request,profile,layer
parser=argparse.ArgumentParser();parser.add_argument('--host',default='dist/KBestboard-1.2.1/kbestboard-host.exe');args=parser.parse_args();exe=(root/args.host).resolve()
out=root/'test-output/api-1.1.0';out.mkdir(parents=True,exist_ok=True)
pipe='K500-api-fixture-'+str(os.getpid());checks=[]
def call(op,**kw):return request(pipe,dict(op=op,**kw))
def check(name,value):assert value,name;checks.append(name)
def rejected(op,**kw):
    try:call(op,**kw);return False
    except RuntimeError:return True
log=(out/'host.log').open('w',encoding='utf8')
host=subprocess.Popen([str(exe),'--headless','--no-lighting','--test-signals','--pipe',pipe,'--data',str(out/('data-'+str(os.getpid())))],stdout=log,stderr=log,creationflags=subprocess.CREATE_NO_WINDOW)
def auth(app,kind='application',keys=None,decision='session'):
    fields=dict(id=app,name=app,kind=kind,keys=keys or [])
    pending=call('api.authorize',**fields);check(app+' requires consent',pending['status']=='pending')
    call('api.decide',request_id=pending['request_id'],decision=decision,hours=1)
    approved=call('api.authorize',**fields);return approved.get('session')
def wait_status(**kw):
    for _ in range(6):call('status',**kw);time.sleep(.07)
    return call('status',**kw)
try:
    for _ in range(60):
        try:h=call('hello');break
        except OSError:time.sleep(.1)
    else:raise RuntimeError('host startup failed')
    pending=call('api.authorize',id='fixture.popup',name='Ejemplo de solicitud',kind='plugin',keys=[1,2,3])
    popup=subprocess.run([str(exe.parent/'KBestboard.exe'),'--permission',pending['request_id'],'--pipe',pipe,'--permission-screenshot',str(out/'permission.png')],timeout=15,creationflags=subprocess.CREATE_NO_WINDOW)
    check('permission popup renders and rejects without authorization',popup.returncode==0 and (out/'permission.png').exists() and call('api.authorize',id='fixture.popup',name='Ejemplo de solicitud',kind='plugin',keys=[1,2,3])['status']=='denied')
    app=auth('fixture.app');g=call('api.get',session=app)['group']
    p=profile('fixture.app.main','Main',[layer('solid',(1,0,0))])
    r=call('api.put',session=app,profile=p,revision=g['revision'])
    check('stale external revision rejected',rejected('api.patch',session=app,profile_id=p['id'],patch={'name':'bad'},revision=g['revision']))
    r=call('api.activate',session=app,profile_id=p['id'],revision=r['revision'])
    status=wait_status();check('application subprofile active',status['active_profile']==p['id'])
    check('app renders full brightness',status['frame']['colors'][0]==[255,0,0])
    bad=copy.deepcopy(p);bad['id']='fixture.app.bad';bad['scene']['layers'][0]['engine']='missing'
    r=call('api.put',session=app,profile=bad,revision=r['revision']);check('unknown engine skipped with explicit warning',bool(r['warnings']) and not call('api.get',session=app)['group']['profiles'][1]['scene']['layers'])
    plugin=auth('fixture.plugin','plugin',[1]);pg=call('api.get',session=plugin)['group']
    pp=profile('fixture.plugin.main','Overlay',[layer('solid',(0,1,0))]);pr=call('api.put',session=plugin,profile=pp,revision=pg['revision']);call('api.activate',session=plugin,profile_id=pp['id'],revision=pr['revision'])
    status=wait_status();check('plugins blocked by default',status['frame']['colors'][0]==[255,0,0])
    r=call('api.patch',session=app,profile_id=p['id'],patch={'plugins':{'mode':'all'}},revision=r['revision'])
    status=wait_status();check('plugin draws only authorized key',status['frame']['colors'][0]==[0,255,0] and status['frame']['colors'][1]==[255,0,0])
    check('malformed streaming frame rejected',rejected('api.frame',session=plugin,colors=[[255,255,255]]))
    current=call('api.get',session=plugin)['group'];inv=layer('solid',(1,1,1));inv['blend']='invert'
    call('api.patch',session=plugin,profile_id=pp['id'],patch={'scene':{'layers':[inv]}},revision=current['revision'])
    call('api.heartbeat',session=app)
    status=wait_status();check('plugin inversion reads the lower profile',status['frame']['colors'][0]==[0,255,255] and status['frame']['colors'][1]==[255,0,0])
    call('api.frame',session=plugin,colors=[[0,0,255]]*95)
    status=wait_status();check('streaming cannot escape plugin reservation',status['frame']['colors'][0]==[0,0,255] and status['frame']['colors'][1]==[255,0,0])
    # A second client process cannot borrow a valid token, even under the same executable.
    code='import sys;sys.path.insert(0,sys.argv[1]);from k500_api import request;print(request(sys.argv[2],{"op":"api.get","session":sys.argv[3]}))'
    child=subprocess.run([sys.executable,'-c',code,str(root/'examples'),pipe,app],capture_output=True,text=True,creationflags=subprocess.CREATE_NO_WINDOW)
    check('session tied to actual client PID and process creation',child.returncode!=0 and 'otro proceso' in child.stderr)
    check('global configuration write unavailable through external API',rejected('api.save',session=app,revision=r['revision']))
    call('api.revoke',id='fixture.plugin');check('revocation immediate',rejected('api.heartbeat',session=plugin))
    partial=[None]*95;partial[5]=[0,0,255]
    call('api.frame',session=app,colors=partial)
    status=wait_status();check('partial application frame keeps subprofile under null keys',status['frame']['colors'][5]==[0,0,255] and status['frame']['colors'][0]==[255,0,0])
    blends=[None]*95;blends[5]='multiply';partial[5]=[128,128,128]
    call('api.frame',session=app,colors=partial,blends=blends)
    status=wait_status();check('per-key blend multiplies only its key',status['frame']['colors'][5]==[128,0,0] and status['frame']['colors'][0]==[255,0,0])
    call('api.frame',session=app,colors=None)
    dev=call('dev.status');check('dev status lists sessions and api log',any(s['id']=='fixture.app' for s in dev['sessions']) and any(e['op']=='api.revoke' for e in dev['log']) and dev['layout'] is None)
    # Repeated profile updates and transitions exercise the previous crash path.
    for i in range(45):
        call('api.heartbeat',session=app)
        r=call('api.patch',session=app,profile_id=p['id'],patch={'scene':{'layers':[layer('breathe' if i%2 else 'wave')]},'entry':dict(h['config']['profiles'][0]['entry'],effect='radial',duration_ms=100)},revision=r['revision'])
        call('status')
    check('rapid scene and transition updates keep engine alive',len(wait_status()['frame']['colors'])==95 and host.poll() is None)
    call('api.close',session=app);check('closing application restores user profile',wait_status()['active_profile']=='general')
    temporary=auth('fixture.expire');time.sleep(5.3);check('missing heartbeat expires session',rejected('api.heartbeat',session=temporary))
    denied=auth('fixture.denied',decision='deny');check('denial never issues session',denied is None)
    temporary_hours=auth('fixture.hours',decision='hours');call('api.close',session=temporary_hours)
    permissions=call('api.permissions')['grants'];check('timed grant has absolute expiry',next(g for g in permissions if g['id']=='fixture.hours')['expires']>time.time())
    permission_files=list((out/('data-'+str(os.getpid()))).glob('permissions.json'));stored=json.loads(permission_files[0].read_text())
    check('session grants are not written to disk',not any(g['id']=='fixture.expire' for g in stored))
    # Profile settings and action simulation use only a fixture event queue.
    hello=call('hello');config=hello['config'];config['external_groups']=[]
    action=dict(id='test',name='Test',enabled=True,keys=[],event='press',shape='all',origin='center',duration_ms=2000,delay_ms=100,cooldown_ms=0,radius=1,blend='normal',opacity=1,idle='overlay',transitions='ignore',layers=[layer('solid',(0,1,0))])
    check('read-only Windows key observer registered',call('status')['input_observer'])
    config['profiles'][0]['actions']=[action];config['profiles'][0]['scene']['layers']=[layer('solid',(1,0,0))]
    call('save',config=config,revision=hello['revision']);wait_status();call('test_key_event',vk=65,down=True)
    status=wait_status();check('key event activates reactive lighting',status['frame']['colors'][0][1]>0)
    call('test_key_event',vk=65,down=False)
    normalpipe=pipe+'-normal'
    normal=subprocess.Popen([str(exe),'--headless','--no-lighting','--pipe',normalpipe,'--data',str(out/('normal-'+str(os.getpid())))],stdout=log,stderr=log,creationflags=subprocess.CREATE_NO_WINDOW)
    try:
        for _ in range(40):
            try:
                request(normalpipe,dict(op='hello'))
            except OSError:time.sleep(.1);continue
            except RuntimeError as error:
                check('normal ingress requires application authorization','api.authorize' in str(error));break
            else:raise AssertionError('Unauthorized hello accepted')
        else:raise AssertionError('Normal fixture did not start')
        try:request(normalpipe,dict(op='api.permissions'))
        except RuntimeError as error:check('third party cannot decide or enumerate permissions','editor' in str(error))
        else:raise AssertionError('Unauthorized permission administration accepted')
    finally:normal.terminate();normal.wait(timeout=10)
    (out/'results.json').write_text(json.dumps(dict(ok=True,checks=checks,physical_writes=0,input_injections=0),indent=2),encoding='utf8')
    print(json.dumps(dict(ok=True,checks=checks),indent=2))
finally:
    host.terminate();host.wait(timeout=10);log.close()
