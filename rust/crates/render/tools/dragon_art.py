"""Original vector animation for two dragon techniques. No source art, RNG or dependencies.

Bake from any directory with `py -B dragon_art.py`; --check compares without writing.
Geometry is in metres from the mouth, forward positive. Only X is normalized to range
on export. Width is a full brush diameter in 4 mm units. Keys are fixed combat ticks.
"""
from math import sin, cos, pi, tau
from pathlib import Path
import struct, sys

# Palette indices in fx/dragon.rs: coal / vermilion / flame / gold / ink / jade / ice / ivory.
BASE = Path(__file__).resolve().parents[1] / 'src' / 'fx'
TAKES = {'cinder': (12, 30, 20, 2.45), 'ink': (20, 50, 26, 6.15)}
MARK = struct.Struct('<hhhhBBB')

def clamp(t): return max(0., min(1., t))
def ease(t):
    t = clamp(t)
    return t*t*(3-2*t)

def frame(name, f):
    startup, active, recovery, reach = TAKES[name]
    ink = name == 'ink'
    age = f - startup
    decay = clamp((age-active)/(recovery-1))
    fade = 1-ease(decay)
    marks = bytearray()
    def line(a,b,w,col,alpha):
        x,y = a; u,v = b
        coords = tuple(round(t*4096) for t in (x/reach,y,u/reach,v))
        op = round(clamp(alpha*fade)*235)
        if op and coords[:2]!=coords[2:]:
            marks.extend(MARK.pack(*coords,max(1,round(w/.004)),col,op))
    def path(points,w,col,alpha):
        for a,b in zip(points,points[1:]): line(a,b,w,col,alpha)
    def arc(x,y,rx,ry,start,sweep,n,w,col,alpha):
        path([(x+rx*cos(start+sweep*i/n), y+ry*sin(start+sweep*i/n)) for i in range(n+1)],w,col,alpha)

    # Charge. Opposed tattoo crescents spiral around an empty centre; ordinary breath
    # draws loose coal sparks into a pinched nozzle instead of lighting the whole face.
    if age <= 3:
        t=clamp(f/startup); linger=1-ease(max(age,0)/4)
        if ink:
            for j in range(2):
                theta=pi*j+2.8*t
                arc(.25,.01,.16+.13*t,.24+.08*t,theta,1.8+.56*t,9,.035,5,.78*linger)
                arc(.25,.01,.13,.18,theta-.4,-1.2,6,.017,6,.8*linger)
        else:
            for i in range(7):
                t1=(i/7+f*.045)%1; theta=tau*i/7+.8*t1
                r=.32*(1-t1)+.045; x=.14+r*cos(theta); y=r*sin(theta)
                line((x,y),(x-.068*cos(theta),y-.068*sin(theta)),.024,2+(i%2),(.24+.65*t)*linger)
        line((.02,0),(.09+.14*t,.015),.04+.06*t,7,(.14+.7*t)*linger)
    if age<=0 or fade<=0: return marks

    # A short needle of fire on the release tick. It spans the real reach while the
    # plume or summoned head unfurls; it never masquerades as a confirmed hit.
    if age<=5:
        t=(age-1)/5
        path([(.08,0),(.36*reach,.03*sin(age)),(.78*reach,-.018),(.985*reach,.012)],.038,6 if ink else 3,.85*(1-t))
    t=age*.22; lift=.18*decay; trim=ease(decay)*.57
    if not ink:
        # Three sheets, with unpainted lanes between them. Short side tongues roll
        # over and separate into orange flakes as the fuel shuts off in recovery.
        length=reach*(.58+.42*ease(age/5))
        for j in range(3):
            side=j-1; trail=[]
            for i in range(16):
                u=trim+(1-trim)*i/15
                x=.03+u*(length-.03)*((.954 if not side else .77)+.16*cos(t*.48+j*.86)**2*(1 if side else .22))
                y=lift+side*.205*u+(.04+.105*u)*sin(u*(10+j*1.2)-t*(1.65+j*.09)+j*1.55)*u+.075*u*u
                # Flame tips hook upward with unequal lengths, not three parallel bands.
                y+=(.08+side*.035)*ease((u-.76)/.24)
                trail.append((x,y))
            for i,(a,b) in enumerate(zip(trail,trail[1:])):
                u=(i+.5)/15; w=(.011+.158*sin(pi*u)**.83)*(1-.30*decay)
                line(a,b,w,1 if side else 2,.88 if side else .96)
                if i<10 and side==0: line(a,b,w*.39,7,.9)
        for j in range(7):
            # Rip the margin into unequal, recurved tongues. Each curls open and
            # pinches to a fine point while its birth travels along the hot stream.
            u=(age*.032+j/7)%1; side=-1 if j%2 else 1
            x=(.15+.60*u)*length; y=lift+side*(.055+.13*u)+.08*u*sin(10*u-t*1.65)
            size=(.15+.23*u)*sin(pi*u)**.65
            tip=[(x,y),(x+.42*size,y+side*.31*size),(x+.84*size,y+side*.49*size),
                 (x+1.12*size,y+side*.45*size),(x+1.34*size,y+side*.61*size)]
            for k,(a,b) in enumerate(zip(tip,tip[1:])):
                line(a,b,[.11,.078,.049,.018][k],1+(j%2),.92*sin(pi*u))
        for i in range(11):
            u=(i/11+age*.028)%1; side=1 if i%2 else -1
            x=length*(.28+.68*u); y=lift+side*(.09+.26*u)+.08*sin(i+2*t)
            line((x-.105,y-.045*side),(x,y),.045*(1-.65*u),3 if i%3 else 1,.76*sin(pi*u))
    else:
        # An ink-and-jade eastern dragon: travelling ribbon spine, gold ventral scales,
        # swept antlers, hinged jaws, fangs and two fine whiskers. Open silhouette.
        head_x=(reach-.55)*(.18+.82*ease(age/12)); wave=t*.70
        def centre(u): return .225*sin(2.9*pi*u-wave)*min(1.,u*5)+lift
        def radius(u): return (.038+.112*u)*(1-.25*decay)
        for i in range(28):
            u=trim+(1-trim)*i/28; v=trim+(1-trim)*(i+1)/28
            x0=u*head_x; x1=v*head_x; y0=centre(u); y1=centre(v); w=radius(u); w1=radius(v)
            line((x0,y0),(x1,y1),w*1.8,4,.89)
            line((x0,y0+w),(x1,y1+w1),.035,5,.96)
            line((x0,y0-w),(x1,y1-w1),.025,3,.72)
            if i%3==1:
                path([(x0,y0+w),(x0-.073*u,y0+w+.09*u),(x1,y1+w1)],.027,6,.88)
                line((x0,y0-.6*w),(x1,y1-.15*w1),.018,5,.9)
        # Head is local to the leading neck, not a separately drifting sprite.
        h=centre(1); gape=.035*(1+sin(t*1.15))
        def head(points,w,col,alpha=1.): path([(head_x+x,h+y) for x,y in points],w,col,alpha)
        head([(-.09,.12),(.02,.21),(.17,.20),(.26,.12),(.43,.12),(.50,.055),(.45,.01),(.21,.045)],.066,5)
        head([(-.04,-.10),(.15,-.17-gape),(.39,-.12-gape),(.45,-.04-gape)],.061,5)
        head([(.23,.05),(.27,-.045),(.29,.05)],.029,7)
        head([(.36,-.095-gape),(.38,-.035-gape)],.022,7)
        head([(.09,.12),(.165,.095)],.058,3)
        for j in range(2):
            dx=-j*.13; dy=-j*.06
            head([(dx+.05,.17+dy),(dx-.08,.32+dy),(dx-.20,.40+dy),(dx-.26,.51+dy)],.040,3)
            head([(dx-.08,.32+dy),(dx-.065,.42+dy)],.029,3)
            sign=1 if j==0 else -1
            head([(.39,.065),(.48,.10+.07*sign),(.52,.18*sign),(.42,.23*sign+.055*sin(t+j)),(.31,.25*sign+.05*cos(t+j))],.020,6)
    # Each recorded breath hook emits one small moving highlight. New packets stop
    # on the last active tick; existing ones coast through early recovery. Whiff-safe.
    for born in range(max(startup+1,f-8),min(f,startup+active)+1):
        if born%3: continue
        flight=(f-born)/9; x=(.04+.90*flight)*reach
        y=(.07 if ink else .045)*sin(t+flight*6)
        line((x,y),(x+.085,y+.024),.035 if ink else .043,6 if ink else 7,.68*(1-flight))
    return marks

def bake(name):
    s,a,r,_=TAKES[name]; keys=[frame(name,f) for f in range(s+a+r)]
    offsets=[4*(len(keys)+1)]
    for k in keys: offsets.append(offsets[-1]+len(k))
    return struct.pack(f'<{len(offsets)}I',*offsets)+b''.join(keys)

if __name__=='__main__':
    for name in TAKES:
        file=BASE/f'dragon_{name}.bin'; data=bake(name)
        if '--check' in sys.argv:
            if file.read_bytes()!=data: raise SystemExit(f'stale art: {file}')
        else: file.write_bytes(data)
        print(f'{name}: {len(data)} bytes')
