import json,re,sys
from pathlib import Path
root=Path(__file__).resolve().parents[1];codes=['en','es','ko','zh-CN','ru'];catalogs={code:json.loads((root/'locales'/f'{code}.json').read_text(encoding='utf8')) for code in codes}
base=set(catalogs['en']);errors=[]
for code,data in catalogs.items():
    if set(data)!=base:errors.append(f'{code}: key mismatch')
    if any(not isinstance(k,str) or not isinstance(v,str) or not v.strip() for k,v in data.items()):errors.append(f'{code}: empty or invalid text')
    if any('\ufffd' in text for text in data.values()):errors.append(f'{code}: replacement characters')
    for key,value in data.items():
        if sorted(re.findall(r'\{[^{}]*\}',key))!=sorted(re.findall(r'\{[^{}]*\}',value)):errors.append(f'{code}: changed format placeholders')
    if any(key not in data for key in ['Deshacer','Rehacer','Todas','Ninguna','Brillo','PREVISUALIZAR']):errors.append(f'{code}: missing basic controls')
    for key in ['KBestboard','KBestboard.exe','KBestboard 1.2']:
        if data.get(key)!=key:errors.append(f'{code}: translated project name or executable')
if len(base)<500:errors.append('Incomplete catalog import')
if errors:print('\n'.join(errors));sys.exit(1)
print(f'Five offline catalogs validated: {len(base)} aligned keys.')
