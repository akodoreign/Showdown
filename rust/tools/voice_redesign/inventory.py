"""Read-only native export + EN take-slot map. Never use old audio as performance material."""
import collections,hashlib,json,re,sys,runpy,struct
from pathlib import Path
from generate import OUT,HERE
R=HERE.parents[2]
def dump(name,x): (OUT/name).write_text(json.dumps(x,indent=2,ensure_ascii=False),encoding='utf-8')
def ogg_meta(p):
    a=p.read_bytes();i=a.index(b'\x01vorbis');sr=struct.unpack_from('<I',a,i+12)[0];last=a.rindex(b'OggS');n=struct.unpack_from('<Q',a,last+6)[0];return dict(original_sha256=hashlib.sha256(a).hexdigest(),original_samples=n,original_hz=sr,original_seconds=n/sr)
def main():
    d=json.loads((OUT/'story-export.json').read_text('utf-8'));cast=json.loads((HERE/'cast.json').read_text('utf-8'));rows={};notes=[]
    def add(k,a,text,kind,**extra):
        assert k not in rows and a in cast,(k,a);rows[k]=dict(cue=k,speaker=a,text=text,kind=kind,**extra);return rows[k]
    def spk(l):return next(iter(l['speaker'].values())) if isinstance(l['speaker'],dict) else l['speaker']
    def ln(k,l,kind,**extra):return add(k,spk(l),l['text'],kind,line=l,uses=[],**extra)
    def scene(s,shared=False):
        for n,b in enumerate(s['beats']):
            k=f"{s['id']}.beat.{n}"
            if 'Line' in b:
                if shared:k='boss.shared.line.boon' if n==4 else k
                ln(k,b['Line'],'shared-reveal' if shared else 'chapter',scene_id=s['id'],beat_ordinal=n)
            else:notes.append(dict(scene=s['id'],beat=n,content=b,policy='visual or SFX, do not narrate; quoted dialogue embedded in a direction needs editorial decision'))
    for c in d['chapters']:
        for s in c['scenes']:scene(s)
        a=c['fighter'];add('fallback.'+a,a,c['fallback'],'cutaway-fallback',uses=[])
    scene(dict(id='boss.shared',beats=d['shared']),True)
    for t in d['talks']:
        k=t['id'];
        for n,l in enumerate(t['lines']):ln(f'{k}.line.{n}',l,'talk',talk_id=k,line_ordinal=n)
        for a,text in t['win_lines']:add(k+'.win.'+a,a,text,'talk-win',talk_id=k,uses=[])
        if t['variant'] and 'RunExtraLine' in t['variant']:
            v=t['variant']['RunExtraLine'];ln(k+'.extra.'+v['run'],v['line'],'talk-variant',talk_id=k,after_line=v['after_line'])
    def matchpages(run,pages):
        for p in pages:
            if not (l:=p['beat'].get('Line')):continue
            found=[r for r in rows.values() if r['text']==l['text'] and r['speaker']==spk(l)]
            if len(found)>1:
                if p['id']:found=[r for r in found if (r.get('scene_id')==p['id'] or r.get('talk_id')==p['id'])]
                elif run=='showcase-steppe':found=[r for r in found if r.get('scene_id')=='tamotsu.prologue']
                else:
                    found=[r for r in found if r['kind'] in ('talk','talk-win','cutaway-fallback')]
                    if len(found)>1 and p['title']=='Meanwhile':
                        context={r.get('talk_id') for r in rows.values() if any(u['run']==run and u.get('group')==p['group'] for u in r.get('uses',[]))}
                        found=[r for r in found if (r.get('talk_id') in context if context else r['kind']=='cutaway-fallback')]
                    elif len(found)>1:found=[r for r in found if r['kind']=='talk-win']
            if len(found)!=1:raise AssertionError((p,found))
            found[0]['uses'].append(dict(run=run,**{k:p[k] for k in ('title','id','group','ordinal','start_tick','ticks')}))
    for c in d['chapters']:matchpages(c['fighter'],c['pages'])
    matchpages('showcase-steppe',d['showcase'])
    for c in d['chapters']:
        for n,l in enumerate(c['mirror']):
            a=c['fighter'];k=f'boss.mirror.{a if a in ("mitsue","yosai") else "default"}.{n}'
            if k not in rows:ln(k,l,'boss-mirror')
            rows[k]['uses'].append(dict(run=a,start_tick=n*150,ticks=150))
    defs=runpy.run_path(str(R/'tools/gen_voices.py'),run_name='read_text_tables_only'); aliases=[]
    for f in d['roster']:
        a=f['id'];folder=R/'assets/voice/en'/a;bank=json.loads((folder/'voice.json').read_text()); expected={p.stem for p in folder.glob('*.ogg')}; found=set(); script=defs['lines_for'](a,'en',f)
        for family,total in bank.items():
            out=[v for v in script[family] if v.strip('. …')];assert len(out)==total,(a,family,out,total)
            for n,text in enumerate(out):
                slot=f'{family}_{n}';found.add(slot);p=folder/(slot+'.ogg');add(f'en.{a}.{slot}',a,text,'combat',family=family,take_index=n,asset_id=p.relative_to(R).as_posix(),**ogg_meta(p))
        assert found==expected,(a,expected-found,found-expected)
        for n,text in enumerate(f['quotes']):
            key=f'en.{a}.win_{n}'
            if key not in rows:add(key,a,text,'silent' if not text.strip('. …') or text.startswith('(') else 'quote-unrecorded',family='win',take_index=n)
            else:assert rows[key]['text']==text
            aliases.append(dict(cue=key,contexts=['round-win quote','Road ending']+(['Road final opponent intro'] if n==0 else [])))
    for k,text,display in [('Fight','Fight!','参る！ Fight!'),('Ko.Ippon','Ippon!','一本！ Ippon!'),('Ko.Issen','ISSEN','一閃 ISSEN'),('TimeUp','Time!','Time!'),('Clash','Clash!','鍔迫り合い Clash!'),('RoundStart.final','Final Round','Final Round')]+[(f'RoundStart.{n}',f'Round {n}',f'Round {n}') for n in range(1,8)]:
        add('announcer.'+k,'announcer',text,'announcer-proposal',runtime_display=display,policy='new spoken layer; keep existing percussion/stinger. Numeric round >7 uses dynamic HUD text.')
    for k in ('Victory','Perfect'):add('announcer.'+k,'announcer',k,'announcer-proposal',policy='stinger/clappers currently, proposed reading of event name; no canonical spoken recording')
    dump('cues.json',list(rows.values()));dump('nonspoken-beats.json',notes);dump('road-quote-aliases.json',aliases)
    audition=json.loads((HERE/'audition.json').read_text('utf-8'));priority=[]
    for r in audition:
        s=rows[r['cue']];assert (s['speaker'],s['text'])==(r['speaker'],r['text'])
    auditions={r['cue'] for r in audition};directions={'attack':'One short, physical exhale on contact, not a word read from paper.','heavy':'Sudden effort on the downbeat, end cleanly.','hurt':'Involuntary intake. Do not sing the vowel.','ko':'Breath breaks after impact. Lose strength, not intelligibility.','intro':'Address one opponent, not an audience. Show what this contest means to you.','rage':'Composure breaks; send the words out on one breath.','win':'Recover your breath. Let the meaning land on the opponent.','super':'One gathering breath and a decisive call at release.'}
    for r in rows.values():
        if r['kind']=='silent':continue
        typ=r['kind'];a=r['speaker'];k=r['cue'];stage=(r.get('line') or {}).get('staging');delivery=(directions.get(r.get('family'),'Aim the move call at your opponent. Sharp release.') if typ in ('combat','quote-unrecorded') else 'Project to the competitors, no studio-announcer affectation.' if typ=='announcer-proposal' else 'Speak to the other person; listen between thoughts. Do not announce the dialogue.')
        if stage:delivery+=' Acting note: '+stage.replace('_',' ')+'.'
        if r.get('line',{}).get('pace')=='Slow':delivery+=' Deliberately slower, the crowd has fallen quiet.'
        if 'mitsue.ending' in k and a=='mitsue':delivery+=' No teasing mask here. The truth costs you something.'
        voiced=r['text'].replace('Hiruma','Huh-room-ah');rq=dict(cue=k,speaker=a,text=r['text'],spoken=voiced,direction=delivery,take='R1');priority.append(rq)
    dump('full-queue.json',priority)
    # One lead scene per chapter, each named supporting voice, and all announcer intents first.
    sample=[];seen=set()
    for c in d['chapters']:
        a=c['fighter']; candidates=[x for x in priority if x['speaker']==a and x['cue'].startswith(a+'.beat2.')];sample.append(candidates[-1]);seen.add(candidates[-1]['cue'])
    for r in priority:
        a=r['speaker'];s=rows[r['cue']];
        if (a not in {c['id'] for c in d['roster']}|{'iuchiban','announcer'} and a not in seen) or (s['kind']=='announcer-proposal' and r['cue'] not in auditions):sample.append(r);seen.update([a,r['cue']])
    dump('ensemble-queue.json',sample);print('cue rows',len(rows),'queue',len(priority),'ensemble',len(sample),'types',dict(collections.Counter(r['kind'] for r in rows.values())))
if __name__=='__main__':main()
