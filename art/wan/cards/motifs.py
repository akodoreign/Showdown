"""Original small-scale ink silhouettes. Coordinates are in a 640x352 design space.
No borrowed characters: marks are keyed to each stage palette and cue."""
from math import cos,sin,radians

def path(d,fill,stroke='none',width=1):
    return f'<path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{width}" stroke-linejoin="round" stroke-linecap="round"/>'
def oval(x,y,a,b,c):return f'<ellipse cx="{x}" cy="{y}" rx="{a}" ry="{b}" fill="{c}"/>'
def line(d,c,w):return path(d,'none',c,w)
def at(items,x,y,s=1,flip=1,opacity=1):return f'<g opacity="{opacity}" transform="translate({x} {y}) scale({s*flip} {s})">{items}</g>'
def fan():
    a=path('M0 0 Q-17 -6 -26 -22 Q-20 -39 -1 -39 Q15 -38 23 -27 Z','#d9bd89','#75615c',1.5)
    for deg in range(217,319,14):
        x,y=cos(radians(deg))*33,sin(radians(deg))*33
        a+=line(f'M0 0 L{x:.1f} {y:.1f}','#88716c',1)
    return a+path('M-20 -24 Q-9 -32 -5 -26 Q3 -34 12 -28 Q5 -29 0 -23 Q-7 -27 -20 -24','#986354')

# Figures are drawn from a planted foot origin; each ensemble has a different pose and prop.
def figure(role,pose=0):
    palettes={'court':('#55768a','#809aa3','#d4c3aa'),'monk':('#59483e','#a48050','#bea78a'),'priest':('#612b20','#b3532c','#d49b5a'),'washer':('#445b53','#879780','#c4aa84'),'guard':('#2e3a43','#53616a','#9a8566'),'lion':('#553522','#9c7133','#cca362'),'pirate':('#364448','#738183','#b69574'),'dead':('#363140','#514759','#82708b'),'troop':('#614329','#96753d','#c9a677'),'ghost':('#4c615f','#6b817d','#9baba2')}
    dark,mid,light=palettes[role]; skin=light;hair='#352f30'; a=''
    # Sandals, split trousers, outer lapels, long and short kimono, seams.
    if role in ('monk','dead','ghost','lion','pirate'):
        a+=path('M-14 -52 Q-21 -41 -23 -28 L-43 -9 L-38 -5 L-14 -20 L1 -36 L12 -20 L22 -4 L30 -6 L23 -30 L13 -52Z',dark)+path('M-13 -47 L-20 -28 L-38 -10 L-27 -15 L-6 -34 L0 -47 M6 -45 L17 -24 L24 -8 L20 -31Z',mid)
        a+=path('M-44 -9 L-37 -7 L-38 -2 L-52 -1 L-53 -4Z M22 -7 L29 -9 L30 -4 L39 -3 L39 0 L23 0Z',hair)
    else:
        a+=path('M-14 -54 Q-16 -37 -25 -6 Q-13 0 20 -4 L14 -31 L13 -51Z',dark)+path('M-7 -51 Q-10 -28 -17 -6 L-5 -5 L4 -46 L0 -7 L12 -6 L8 -50Z',mid)+path('M-20 -6 L-11 -4 L-13 -1 L-25 -1 Z M9 -6 L19 -6 L26 -1 L9 -1 Z',hair)
    a+=path('M-5 -97 Q-17 -93 -17 -81 L-14 -53 L-19 -42 Q-6 -37 15 -44 L11 -57 L15 -85 Q13 -95 5 -96Z',mid)+path('M-13 -92 L2 -74 L11 -93 L6 -95 L1 -84 L-7 -95Z',light)+path('M-14 -61 L11 -63 L12 -55 L-15 -52Z',dark)+path('M2 -53 L9 -48 L14 -34 L9 -37Z',light)
    # Ear, jaw, nose and hairline remain distinct at atlas size.
    a+=path('M-7 -98 L-7 -103 Q-13 -107 -11 -116 Q-9 -125 0 -125 Q8 -125 10 -117 L10 -113 L14 -109 L10 -108 L9 -102 L4 -101 L4 -95Z',skin)+path('M-7 -104 Q-13 -106 -13 -115 Q-12 -126 -2 -128 Q6 -129 10 -120 Q4 -123 -4 -119 L-6 -112Z',dark if role=='monk' else hair)
    if role in ('court','priest'):a+=oval(-9,-128,6,6,hair)+line('M-16 -128 L-1 -123',light,1.5)
    if role in ('guard','lion','troop'):
        a+=path('M-14 -110 L-11 -121 Q-5 -132 4 -126 L14 -117 L18 -113 L7 -114 L-7 -113 L-13 -102 L-17 -102Z',dark)+path('M-8 -124 Q-1 -130 6 -124 L0 -122Z',light)
        for y in (-85,-79,-73):a+=path(f'M-14 {y} L-6 {y+1} L-6 {y+5} L-18 {y+4}Z',dark)
    if role=='pirate':a+=path('M-13 -120 Q0 -125 10 -119 L11 -115 Q0 -120 -13 -115 L-22 -107 L-18 -117Z','#97594c')
    if role=='washer':a+=path('M-25 -112 Q-12 -121 -2 -131 L21 -114 Q2 -110 -25 -112Z','#aa986d',dark,1)
    if role=='court':
        a+=path('M-12 -88 Q-19 -74 -15 -54 L0 -52 L13 -76 L7 -80 L-2 -69 L-3 -87Z',mid)+path('M-14 -56 L-1 -54 L10 -77 L5 -78Z',light)+at(fan(),13,-77,.68 if not pose else .83)
    elif role in ('lion','pirate','guard','troop'):
        a+=path('M-13 -89 L-25 -104 L-22 -121 L-27 -124 L-35 -102 L-24 -79 L-11 -74Z',mid)+path('M9 -89 L22 -83 L34 -99 L40 -94 L28 -70 L10 -74Z',mid)+oval(-25,-123,3.4,4,skin)+oval(37,-99,3.4,4,skin)
        if role=='troop':a+=line('M30 -85 L58 -155',dark,2.4)+path('M56 -151 L63 -172 L63 -156 L58 -151Z',light)
        if role=='lion':a+=line('M-25 -121 L-40 -154 M37 -97 L52 -131',light,2.8)
        if role=='guard':a+=line('M29 -83 L48 -144',dark,5)+line('M44 -129 L55 -166',mid,10)
    elif role=='priest':
        a+=path('M-12 -89 L-1 -69 L29 -76 L32 -67 L9 -53 L-12 -57 L-18 -80Z',dark)+path('M8 -88 L19 -80 L30 -84 L34 -75 L17 -68 L7 -72Z',mid)+oval(33,-78,5,3,skin)+line('M28 -74 L78 -96','#bd9563',2.2)+path('M77 -96 Q84 -100 90 -96 Q84 -88 77 -96Z',light)
    else:
        a+=path('M-13 -89 L-27 -76 L-38 -81 L-40 -75 L-24 -64 L-8 -73Z',dark)+path('M8 -89 Q15 -83 23 -77 L44 -82 L46 -76 L24 -66 L9 -72Z',mid)+path('M43 -83 L51 -85 L55 -82 L47 -76Z',skin)+oval(-40,-78,4,3,skin)
    # Small facial planes, collar stitch and pleat strokes prevent a featureless flat cutout.
    a+=path('M-4 -114 Q0 -117 3 -115 L2 -114Z M5 -115 L9 -115 L10 -114 L6 -114Z',dark)+line('M8 -108 L10 -108 M1 -105 Q4 -103 7 -105',dark,.8)+oval(-7,-112,2.1,3.2,skin)+path('M-8 -102 Q-1 -101 3 -104 L2 -99 L-6 -98Z',mid)
    a+=line('M-7 -92 L2 -82 L8 -92 M-14 -57 Q0 -58 11 -60',light,1)+path('M-12 -80 L-7 -67 L-12 -64Z M8 -75 L3 -65 L9 -64Z',dark)
    if role not in ('lion','monk','pirate','dead','ghost'):
        a+=line('M-13 -43 Q-13 -25 -19 -11 M4 -40 L1 -12 M8 -36 L12 -11',dark,1.2)
    return a

def runner():
    a=path('M-11 -82 Q-16 -73 -11 -62 L-3 -44 L-28 -32 L-49 -40 L-54 -37 L-32 -21 Q-26 -18 -19 -23 L4 -33 L19 -18 L24 -5 L36 -2 L36 -5 L29 -10 L25 -28 L11 -48 L7 -68 L17 -80Z','#697d78')
    a+=path('M-11 -78 Q-13 -65 -6 -50 L-20 -35 L-30 -29 L-17 -30 L6 -46 L5 -65 L12 -68Z','#455956')+path('M-12 -73 L-31 -63 L-38 -76 L-42 -75 L-36 -55 L-30 -53 L-8 -62Z M8 -74 L27 -64 L39 -78 L43 -76 L32 -56 L26 -55 L7 -62Z','#798c82')
    a+=path('M1 -80 L2 -88 Q-4 -92 -1 -103 Q3 -112 13 -110 Q23 -109 22 -97 L26 -93 L21 -92 L19 -85 L12 -85 L12 -79Z','#a3afa3')+path('M0 -95 Q-4 -106 3 -111 Q12 -116 19 -108 L23 -103 L11 -106 L1 -99Z','#4c5e59')+line('M-10 -50 L11 -53','#a2aa98',2)+line('M-5 -81 L4 -72 L12 -80','#929e91',2)
    return a

def fish():
    a=path('M-65 8 Q-83 -7 -95 -5 Q-85 5 -84 11 Q-91 20 -94 29 Q-76 25 -64 15 Q-32 12 -16 22 Q19 40 49 20 Q68 8 64 -3 Q59 -16 29 -19 Q2 -21 -25 -9 Q-47 5 -65 8Z','#d7c5aa','#77858a',1)
    a+=path('M-46 3 Q-31 -10 -22 -8 Q-26 -2 -18 1 Q-16 10 -27 13 L-39 11Z M3 -17 Q17 -22 27 -16 Q24 -8 33 -6 Q39 2 24 9 Q5 11 8 0Z M45 -15 Q58 -13 64 -5 Q57 0 52 -2Q44 -4 45 -15Z','#b66546')
    a+=path('M-6 20 Q-9 34 -24 39 Q-26 29 -22 17Z M5 -17 Q-6 -27 -17 -23 L-12 -15Z','#b6aaa0')+oval(52,2,2.6,2,'#323e40')+line('M60 7 Q70 11 72 7','#a49483',1.2)
    return a

def heron():
    a=line('M-8 -48 L-15 -22 L-14 -2 L-22 0 M8 -46 L4 -24 L10 -3 L20 0','#736b50',2.5)
    a+=path('M-64 -55 Q-38 -67 -24 -82 Q-10 -97 11 -87 Q24 -95 23 -109 Q17 -115 10 -133 Q5 -147 20 -151 Q32 -155 39 -147 L55 -145 L39 -140 Q28 -141 24 -140 Q18 -135 28 -124 Q48 -101 32 -81 Q25 -70 12 -63 Q-13 -49 -44 -53Z','#d3d1ba','#808d86',1)+path('M-55 -55 Q-34 -71 -19 -80 Q-5 -87 8 -82 Q-12 -63 -35 -59 L-22 -67Z','#9ba9a5')+path('M-65 -52 L-36 -65 L-52 -54Z M12 -147 Q25 -155 39 -147 L28 -145 L13 -146 L1 -141Z','#344c51')+path('M37 -146 L76 -144 L39 -140Z','#a9975d')+oval(34,-146,1.5,1.5,'#282e2e')
    return a

def drum():
    a=line('M-33 -13 L26 1 M-25 0 L26 -15','#594534',5)+path('M-38 -54 Q-26 -68 15 -66 Q37 -60 39 -34 Q40 -18 23 -14 Q-6 -8 -29 -20 Q-46 -30 -38 -54Z','#764332','#553c32',2)
    a+=oval(24,-40,17,25,'#bd975c')+oval(24,-40,13,21,'#b49b70')+line('M-30 -60 Q-44 -34 -23 -18 M9 -64 Q-10 -39 7 -13','#bb9562',2)
    for y in (-59,-51,-42,-33,-24):a+=oval(13,y,1.3,1.3,'#5b4637')
    return a

def boat():
    a=line('M-70 -17 L-72 -184 M44 -19 L45 -119','#544c48',4)
    a+=path('M-68 -178 Q-104 -150 -137 -100 L-147 -70 Q-101 -82 -68 -75Z','#986d59','#70534d',1.8)+path('M-67 -174 Q-41 -138 -26 -82 L-66 -75Z','#b78668')
    for y in range(-150,-83,17):a+=line(f'M-68 {y} L{-68-(y+178)*.79} {y+13}','#674f48',1.5)
    a+=line('M-70 -182 L-168 -14 M-70 -182 L8 -17 M44 -121 L109 -15','#6a6660',1.2)
    for x,s,f in [(-112,.32,1),(-31,.43,1),(8,.37,-1),(72,.37,-1)]:a+=at(figure('pirate'),x,-14,s,f)
    return a+path('M-181 -36 Q-132 -13 -63 -18 L82 -22 Q107 -25 127 -40 L117 -9 L87 2 L-95 7 Q-153 7 -181 -36Z','#514940')+line('M-174 -29 Q-126 -12 -60 -16 L86 -20 L120 -31','#be9b72',2.5)+line('M-143 -9 Q-59 4 97 -8','#85715b',2)

def banner(x,y,variant):
    a=line('M0 0 L129 4','#4d3939',3)+line('M5 3 L5 15 M119 6 L119 15','#b29b77',1.8)
    a+=path('M4 9 Q31 2 63 12 Q93 21 122 11 C111 44 154 96 136 145 Q104 159 76 148 Q48 137 20 152 C34 99 -6 60 4 9Z','#725772' if not variant else '#715277','#513f55',1.5)+path('M7 13 Q18 10 26 10 C15 56 60 112 36 147 L21 150 C35 97 -3 60 7 13Z','#968094')+path('M86 16 Q104 19 117 14 C106 54 148 101 130 143 L109 148 C125 95 82 55 86 16Z','#59465e')+path('M16 123 Q49 114 80 128 Q105 138 137 126 L138 130 Q106 142 77 133 Q45 121 18 128Z','#c0a77d')
    # Abstract wind-bar pattern, not an invented official clan mon.
    a+=line('M35 42 Q48 35 64 45 T92 49 M40 48 Q52 44 63 51 T91 55','#bdab94',2)
    return at(a,x,y,1.38 if not variant else 1.56)
