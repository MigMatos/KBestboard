"""Fail closed before publishing tracked source or a source archive."""
import re,subprocess,sys
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
ROOT_FILES={'Cargo.toml','Cargo.lock','README.md','LICENSE','CREDITS.md','AGENTS.md','.gitignore','.gitattributes','.editorconfig','SECURITY.md','CONTRIBUTING.md'}
FOLDERS={'crates','editor','assets','locales','docs','examples','scripts','tests','.github'}
FORBIDDEN={'data','dist','target','.build','local-backup','test-output','references','.codex','.claude','.agents','__pycache__','oem'}
BINARY={'.exe','.dll','.pdb','.cso','.ico','.png','.jpg','.zip','.7z','.rar','.mp4','.pcap','.dmp','.pem','.pfx','.key'}
SECRETS=[re.compile(r'gh[pousr]_[A-Za-z0-9]{20,}'),re.compile(r'\bAKIA[A-Z0-9]{16}\b'),re.compile(r'\bsk-[A-Za-z0-9_-]{25,}'),re.compile(r'-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----')]
PRIVATE_PATH=re.compile(r'(?i)[A-Z]:[\\/](?:Users[\\/](?!<|Public|Default)[^\s"\n]+|Coding[\\/]|Proyectos[\\/])')
def paths():
    result=subprocess.run(['git','ls-files','-z'],cwd=ROOT,capture_output=True)
    if result.returncode==0 and result.stdout:return [Path(p.decode('utf8')) for p in result.stdout.split(b'\0') if p]
    return [p.relative_to(ROOT) for top in FOLDERS if (ROOT/top).exists() for p in (ROOT/top).rglob('*') if p.is_file() and not (set(p.relative_to(ROOT).parts)&FORBIDDEN)] + [Path(p) for p in ROOT_FILES if (ROOT/p).is_file()]
def inspect(files):
    errors=[]
    for path in files:
        relative=Path(path);parts=set(relative.parts)
        if relative.is_absolute() or '..' in relative.parts or not relative.parts or (relative.parts[0] not in FOLDERS and relative.as_posix() not in ROOT_FILES):errors.append(f'Unapproved source path: {relative}');continue
        if parts&FORBIDDEN or relative.suffix.lower() in BINARY or relative.name.startswith('.env'):errors.append(f'Private/generated file: {relative}');continue
        file=ROOT/relative
        if file.is_symlink():errors.append(f'Symlink is not public source: {relative}');continue
        if not file.is_file():errors.append(f'Missing source file: {relative}');continue
        if file.stat().st_size>2*1024*1024:errors.append(f'Unexpected source size: {relative}');continue
        try:text=file.read_text(encoding='utf-8-sig')
        except UnicodeError:errors.append(f'Unexpected binary source: {relative}');continue
        if any(pattern.search(text) for pattern in SECRETS):errors.append(f'Credential-shaped content: {relative}')
        if PRIVATE_PATH.search(text):errors.append(f'Personal machine path: {relative}')
    en={p.name for p in (ROOT/'docs/en').glob('*.md')};es={p.name for p in (ROOT/'docs/es').glob('*.md')}
    if en!=es:errors.append('English/Spanish manual filenames differ: '+str(en^es))
    if not en:errors.append('No paired manuals')
    return errors
if __name__=='__main__':
    files=paths();errors=inspect(files)
    if errors:print('\n'.join(errors));sys.exit(1)
    print(f'Public source checks passed: {len(files)} files; paired manuals, no generated/private files or credential patterns.')
