"""Resume the non-live replacement queue; verify each batch before progressing. No frozen/pilot/live audio inputs."""
from pathlib import Path
import argparse,subprocess,sys,json
from generate import OUT,HERE
from review import load,save

def call(script,*args):subprocess.run([sys.executable,'-B','-u',str(HERE/script),*map(str,args)],cwd=HERE,check=True)
def main():
    ap=argparse.ArgumentParser();ap.add_argument('--limit',type=int);args=ap.parse_args();plan=load(OUT/'full-queue.json');allrows={r['cue']:r for r in load(OUT/'cues.json')};covered=set()
    for r in load(OUT/'take-QA.json'):
        if r['asr'].get('exact') and r['metrics'].get('fits_all_windows',True) and r['metrics']['true_peak_dbtp']<=-1 and r['metrics']['clipped_samples']==0:covered.add(r['cue'])
    capsule=OUT/'continuation-queue.json'
    if capsule.exists(): plan=load(capsule)
    else:
        plan=[r for r in plan if r['cue'] not in covered]; cards={c['fighter']:c['voice'] for c in load(OUT/'story-export.json')['chapters']};st=load(OUT/'cues.json')
        for r in plan:
            c=allrows[r['cue']]; windows=[u['ticks']/60 for u in c.get('uses',[])];limit=min(windows) if windows else c.get('original_seconds');stage=r['cue'].split('.')
            if r['speaker'] in cards and c['kind'] not in ('combat','quote-unrecorded'):r['direction']+=' Character: '+cards[r['speaker']]
            if limit:r['direction']+=f' Timing budget {limit:.2f} seconds. Do not rush through or omit words.'
            if r['cue']=='en.mitsue.special0_0':r['spoken']='Shuriken fan!';r['direction']+=' Three short syllables, shoo-ree-ken, not sure-I-can.'
            if r['cue']=='announcer.Ko.Ippon':r['spoken']='Ip-pon!';r['direction']+=' Short first vowel, clear doubled consonant.'
            if r['cue']=='announcer.Ko.Issen':r['spoken']='Is-sen!';r['direction']+=' Two clear short syllables, one ringing call.'
        # Cover the full cast in each pass rather than finishing one actor before another starts.
        groups={};[groups.setdefault(r['speaker'],[]).append(r) for r in plan];plan=[ls[i] for i in range(max(map(len,groups.values()))) for ls in groups.values() if i<len(ls)];save(capsule,plan)
    if args.limit is not None:plan=plan[:args.limit]
    for i in range(0,len(plan),32):
        chunk=OUT/f'continuation-batch-{i//32:02}.json';save(chunk,plan[i:i+32]);call('generate.py','--run','replacement-01','--queue',chunk)
        call('asr.py','replacement-01');call('review.py');call('fit.py')
    print('Requested batch finished. Take-QA and timing-fits are technical evidence only; no release approval.')
if __name__=='__main__':main()
