"""Build a portable and tracked-source ZIP; never recursively publish a workspace."""
import argparse,hashlib,json,subprocess,sys,zipfile
from pathlib import Path
from check_publication import inspect
root=Path(__file__).resolve().parents[1]
p=argparse.ArgumentParser();p.add_argument('--portable',required=True);args=p.parse_args();portable=(root/args.portable).resolve()
assert portable.parent==root/'dist' and (portable/'kbestboard-host.exe').is_file()
tracked=subprocess.run(['git','ls-files','-z'],cwd=root,capture_output=True,check=True).stdout
files=[Path(p.decode('utf8')) for p in tracked.split(b'\0') if p];assert files,'Stage the reviewed public source before packaging'
errors=inspect(files)
if errors:raise SystemExit('\n'.join(errors))
manifest={}
allowed_top={'KBestboard.exe','kbestboard-host.exe','kbestboard-claude.exe','KBestboard.ico','assets/keycap.svg','README.md','LICENSE','CREDITS.md','AGENTS.md'}
for file in sorted(portable.rglob('*')):
 relative=file.relative_to(portable)
 if not file.is_file() or file.is_symlink():continue
 if relative.parts[0] in {'docs','examples'} and '__pycache__' not in relative.parts and file.suffix not in {'.log','.pyc'}:pass
 elif relative.as_posix() not in allowed_top:continue
 manifest[relative.as_posix()]=hashlib.sha256(file.read_bytes()).hexdigest()
starter=(root/'examples/starter-config.json').read_bytes()
manifest['data/config.json']=hashlib.sha256(starter).hexdigest()
(portable/'SHA256.json').write_text(json.dumps(manifest,indent=2),encoding='utf8')
archive=portable.parent/(portable.name+'-portable.zip')
with zipfile.ZipFile(archive,'w',zipfile.ZIP_DEFLATED,compresslevel=9) as z:
 for name in [*manifest,'SHA256.json']:
  if name!='data/config.json':z.write(portable/name,portable.name+'/'+name)
 z.writestr(portable.name+'/data/config.json',starter)
source=portable.parent/(portable.name+'-source.zip')
with zipfile.ZipFile(source,'w',zipfile.ZIP_DEFLATED,compresslevel=9) as z:
 for relative in files:z.write(root/relative,'KBestboard-source/'+relative.as_posix())
for file in [archive,source]:
 with zipfile.ZipFile(file) as z:assert z.testzip() is None
 digest=hashlib.sha256(file.read_bytes()).hexdigest();file.with_suffix(file.suffix+'.sha256').write_text(digest+'  '+file.name+'\n',encoding='ascii');print(file.name,file.stat().st_size,digest)
