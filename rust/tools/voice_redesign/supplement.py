"""Preserve a source index for authored-only readings; catalogue the untouched language bank."""
import json,re,runpy,hashlib
from generate import HERE,OUT
from inventory import R,dump,ogg_meta

def main():
    rows=json.loads((OUT/'cues.json').read_text('utf-8'));d=json.loads((OUT/'story-export.json').read_text('utf-8'));defs=runpy.run_path(str(R/'tools/gen_voices.py'),run_name='text_tables_only');other=[];spoken_docs=[]
    for f in d['roster']:
        a=f['id'];folder=R/'assets/voice/ja'/a;manifest=json.loads((folder/'voice.json').read_text()); script=defs['lines_for'](a,'ja',f)
        for group,num in manifest.items():
            words=[s for s in script[group] if s.strip('. …')];assert len(words)==num
            for i,t in enumerate(words):
                p=folder/f'{group}_{i}.ogg';other.append(dict(asset_id=p.relative_to(R).as_posix(),fighter=a,group=group,take=i,text=t,status='JA original retained; English recast only',**ogg_meta(p)))
    for row in rows:
        if row['kind']=='combat':assert hashlib.sha256((R/row['asset_id']).read_bytes()).hexdigest()==row['original_sha256']
    def norm(s):return re.sub('[^a-z0-9]','',s.lower())
    for p in sorted((R/'rust/docs/story-mode').rglob('*.md')):
        for n,line in enumerate(p.read_text('utf-8').splitlines(),1):
            # Preserve line in full, not a generated transcript. Includes embedded dialogue and production notes.
            if not line.strip():continue
            ids=[r['cue'] for r in rows if len(norm(r['text']))>4 and norm(r['text']) in norm(line)]
            spoken_docs.append(dict(path=p.relative_to(R).as_posix(),line=n,source=line,runtime_text_matches=ids))
    dump('authored-source-index.json',spoken_docs);dump('ja-retained.json',other); print(len(other),'JA slots;',len(spoken_docs),'authored source lines; EN originals match pinned hashes')
if __name__=='__main__':main()
