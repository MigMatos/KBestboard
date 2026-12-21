"""Check archive integrity, safe defaults and compiler path privacy."""
import argparse, hashlib, json, os, zipfile
from pathlib import Path

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument('--portable', required=True)
args = parser.parse_args()
archive = (root / args.portable).resolve()
assert archive.parent == root / 'dist'
with zipfile.ZipFile(archive) as z:
    assert z.testzip() is None
    prefix = z.namelist()[0].split('/')[0] + '/'
    manifest = json.loads(z.read(prefix + 'SHA256.json'))
    assert set(z.namelist()) == {prefix + n for n in manifest} | {prefix + 'SHA256.json'}
    for name, digest in manifest.items():
        payload = z.read(prefix + name)
        assert hashlib.sha256(payload).hexdigest() == digest, name
        if name.endswith('.exe'):
            for path in [str(root), os.environ.get('USERPROFILE', '')]:
                if not path:
                    continue
                for value in [path, path.replace('\\', '/')]:
                    for encoding in ['utf8', 'utf-16le']:
                        assert value.lower().encode(encoding) not in payload.lower(), 'Compiler path in ' + name
    config = json.loads(z.read(prefix + 'data/config.json'))
    assert not config['external_groups']
    assert all(not config['settings'][k] for k in ['onboarding_completed', 'start_with_windows', 'auto_connect_lighting', 'paused'])
print('Archive integrity, first-run defaults and compiler path privacy passed.')
