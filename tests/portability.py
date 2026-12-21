"""Custom geometry and locale fixtures. Never opens HID or injects input."""
import argparse, json, os, subprocess, sys, time
from pathlib import Path

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root / 'examples'))
from k500_api import request

parser = argparse.ArgumentParser()
parser.add_argument('--host', required=True)
args = parser.parse_args()
exe = (root / args.host).resolve()
out = root / 'test-output' / ('portability-' + str(os.getpid()))
data = out / 'data'
(data / 'layouts').mkdir(parents=True)
layout = dict(id='fixture-104', verified=True, width=20, height=6, keys=[
    dict(id=i+1, label=str(i+1), x=i%20, y=i//20, w=1, h=1,
         vk=0, led_reference=i, row=i//20) for i in range(104)])
(data / 'layouts' / 'fixture.json').write_text(json.dumps(layout), encoding='utf8')
# A malformed file must not affect the valid catalog.
(data / 'layouts' / 'bad.json').write_text('{', encoding='utf8')
pipe = 'KBestboard-portability-' + str(os.getpid())
log = (out / 'host.log').open('w', encoding='utf8')
host = subprocess.Popen([str(exe), '--headless', '--no-lighting', '--test-signals',
                         '--pipe', pipe, '--data', str(data)], stdout=log, stderr=log,
                        creationflags=subprocess.CREATE_NO_WINDOW)

def call(op, **fields):
    return request(pipe, dict(op=op, **fields))

try:
    for _ in range(100):
        try:
            hello = call('hello')
            break
        except OSError:
            time.sleep(.1)
    else:
        raise RuntimeError('Fixture host failed to start')
    assert len(hello['layouts']) == 8
    custom = next(l for l in hello['layouts'] if l['id'] == layout['id'])
    assert custom['verified'] is False
    config = hello['config']
    assert config['settings']['onboarding_completed'] is False
    assert config['settings']['start_with_windows'] is False
    assert config['settings']['auto_connect_lighting'] is False
    assert config['settings']['paused'] is False
    config['settings']['keyboard_layout'] = layout['id']
    revision = call('save', config=config, revision=hello['revision'])['revision']
    time.sleep(.3)
    assert len(call('status')['frame']['colors']) == 104
    assert call('hello')['layout']['id'] == layout['id']
    assert not call('status')['lighting']['connected']
    host.terminate()
    host.wait(timeout=10)
    host = subprocess.Popen([str(exe), '--headless', '--no-lighting', '--test-signals',
                             '--pipe', pipe, '--data', str(data)], stdout=log, stderr=log,
                            creationflags=subprocess.CREATE_NO_WINDOW)
    for _ in range(100):
        try:
            hello = call('hello')
            break
        except OSError:
            time.sleep(.1)
    else:
        raise RuntimeError('Custom-layout restart failed')
    assert len(call('status')['frame']['colors']) == 104
    config = hello['config']
    revision = hello['revision']
    config['settings']['keyboard_layout'] = 'k500-b94-en'
    for language in ('en', 'es', 'ko', 'zh-CN', 'ru'):
        config['settings']['language'] = language
        revision = call('save', config=config, revision=revision)['revision']
        shot = out / (language + '.png')
        process = subprocess.run([str(exe.parent/'KBestboard.exe'), '--pipe', pipe,
                                  '--smoke-test', '--screenshot', str(shot)],
                                 timeout=55, creationflags=subprocess.CREATE_NO_WINDOW)
        report = Path(str(shot)+'.json')
        assert process.returncode == 0 and report.exists(), language
        result = json.loads(report.read_text(encoding='utf-8-sig'))
        assert result['ok'] and result['tabs'] == 4 and result['physical_writes'] == 0
    print('Custom 104-key layout, USB isolation, startup defaults and five editor locales passed.')
finally:
    host.terminate()
    host.wait(timeout=10)
    log.close()
