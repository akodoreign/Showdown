"""Read-back acceptance check; does not accept artistic merit or publish assets."""
from pathlib import Path
from collections import Counter
import json,wave,hashlib,subprocess
from generate import OUT,HERE
from inventory import R,ogg_meta

def load(p):return json.loads(p.read_text('utf-8'))
def main():
    d=load(OUT/'story-export.json');c=load(OUT/'coverage.json');ids={r['cue'] for r in c};assert len(ids)==len(c);roster={x['id'] for x in d['roster']};assert len(d['chapters'])==10 and len(d['talks'])==20 and len(roster)==15
    assert {x['asset_id'] for x in c if x['kind']=='combat'}=={p.relative_to(R).as_posix() for p in (R/'assets/voice/en').glob('*/*.ogg')}
    for r in c:
        if 'original_sha256' in r:assert hashlib.sha256((R/r['asset_id']).read_bytes()).hexdigest()==r['original_sha256']
        if r['kind']=='silent':assert not r['takes']
    page_count=sum('Line' in p['beat'] for ch in d['chapters'] for p in ch['pages'])+sum('Line' in p['beat'] for p in d['showcase']);assert page_count==sum(len(r.get('uses',[])) for r in c if r['kind']!='boss-mirror')
    files=load(OUT/'take-QA.json');only=[r for r in files if r['file'].split('/')[0] in ('casting-01','scene-01','ensemble-01','pickup-01')];assert len(only)==64 and {r['speaker'] for r in only}==set(load(HERE/'cast.json'))
    for r in files:
        p=OUT/r['file'];t=load(p.with_suffix('.json'));assert hashlib.sha256(p.read_bytes()).hexdigest()==t['sha256'] and r['metrics']['clipped_samples']==0 and t['request']['cue'] in ids
    for name in ['AUDITION','CAST-CALLBACKS','ENSEMBLE']:
        edl=load(OUT/(name+'-edl.json'))
        with wave.open(str(OUT/(name+'.wav'))) as w:
            assert w.getframerate()==24000 and w.getnframes()==edl[-1]['out_sample'];end=0
            for item in edl:
                beg=item['in_sample'];assert beg>=end;w.setpos(beg)
                with wave.open(str(OUT/item['file'])) as v: size=v.getnframes();assert w.readframes(size)==v.readframes(size) and size==item['out_sample']-beg
                end=item['out_sample']
    with wave.open(str(OUT/'MITSUE-ROOFTOP.wav')) as w:
        assert w.getnframes()==sum(p['ticks']*400 for ch in d['chapters'] if ch['fighter']=='mitsue' for p in ch['pages'] if p['id']=='mitsue.beat2')
        for e in load(OUT/'MITSUE-ROOFTOP-edl.json'):
            if e['kind']=='line':
                w.setpos(e['start']);
                with wave.open(str(OUT/e['file'])) as v: assert w.readframes(v.getnframes())==v.readframes(v.getnframes())
    fits=load(OUT/'timing-fits.json');
    for f in fits:
        p=OUT/f['file']
        if p.suffix=='.ogg':assert ogg_meta(p)['original_samples']==f['samples']
        else:
            with wave.open(str(p)) as w:assert w.getnframes()==f['samples']
    # Fixed pilot-only figures remain interpretable even as the background pass grows.
    x={'pilot_takes':len(only),'pilot_cue_ids':len({r['cue'] for r in only}),'pilot_voices':len({r['speaker'] for r in only}),'pilot_exact_asr':sum(bool(r['asr'].get('exact')) for r in only),'pilot_asr_checked':sum(bool(r['asr']) for r in only),'pilot_min_lufs':min(float(r['metrics']['lufs']) for r in only),'pilot_max_lufs':max(float(r['metrics']['lufs']) for r in only),'pilot_max_true_peak':max(r['metrics']['true_peak_dbtp'] for r in only),'pilot_clipped_samples':sum(r['metrics']['clipped_samples'] for r in only),'native_page_line_uses':page_count,'english_rows':len(c),'counts_by_kind':dict(Counter(r['kind'] for r in c)),'timing_fit_receipts_at_check':len(fits)};print(json.dumps(x,indent=2));(OUT/'baseline-verification.json').write_text(json.dumps(x,indent=2),'utf-8')
if __name__=='__main__':main()
