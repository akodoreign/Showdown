"""Rebuild the six start frames, source receipt and cut sheet. CPU / Pillow only."""
import argparse, hashlib, json, math
from pathlib import Path
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter, ImageOps, ImageChops

OUT=Path(__file__).resolve().parent
ROOT=OUT.parents[2]
SZ=(1280,704)
RS=Image.Resampling.LANCZOS
BUST='_tools/rpgcobo-tool/project/resource/bust/'
SURF='_art/sources/environment3d/surface_sources/'
REFERENCES={
    'tomb': ('showdown','assets/stages/tomb_of_iuchiban.webp'),
    'portal': ('showdown','art/backdrops/tomb_of_iuchiban_333.png'),
    'corridor': ('showdown','art/backdrops/tomb_of_iuchiban_222.png'),
    'court': ('showdown','art/backdrops/kakita_garden_333.png'),
    'roof': ('showdown','art/backdrops/ryoko_owari_rooftop.png'),
    'crab': ('traveler',BUST+'npc_crab_bushi/neutral.png'),
    'warden': ('traveler',BUST+'npc_hida_bushi/neutral.png'),
    'citizen': ('traveler',BUST+'npc_masked_citizen/neutral.png'),
    'seller': ('traveler',BUST+'npc_masked_sake_seller/neutral.png'),
    'maker': ('traveler',BUST+'npc_mask_maker/neutral.png'),
    'travel': ('traveler',BUST+'mitsue/travel_neutral.png'),
    'court_face': ('traveler',BUST+'mitsue/court_neutral.png'),
    'night': ('traveler',BUST+'mitsue/night_neutral.png'),
    'iron_proxy': ('traveler',SURF+'hoshi_trade_chest.png'),
    'wood': ('traveler',SURF+'castle_lacquer_supply_chest.png'),
    'stand': ('traveler',SURF+'castle_bayushi_mask_stand.png'),
    'mirror': ('traveler',SURF+'kabuki_bronze_mirror.png'),
}
SOURCES={}; used=set(); pins={}
def load(key):
    used.add(key); repo,path=REFERENCES[key]; p=SOURCES[repo]/path
    if key not in pins: pins[key]={'root':repo,'path':path,'sha256':sha(p)}
    with Image.open(p) as im: return im.convert('RGBA')
def sha(p): return hashlib.sha256(p.read_bytes()).hexdigest()
def grade(im, sat=1, light=1, tint=(1,1,1)):
    a=im.getchannel('A'); rgb=ImageEnhance.Color(im.convert('RGB')).enhance(sat)
    rgb=Image.merge('RGB',tuple(ch.point(lambda v,fac=fac: round(v*light*fac)) for ch,fac in zip(rgb.split(),tint))); rgb.putalpha(a); return rgb
def bg(key,sat=1,light=1, tint=(1,1,1),focus=.5):
    return grade(ImageOps.fit(load(key),SZ,method=RS,centering=(focus,.5)),sat,light,tint)
def place(bg,img,x,y,width,opacity=1,angle=0):
    img=img.resize((width,round(width*img.height/img.width)),RS)
    if opacity!=1: img.putalpha(img.getchannel('A').point(lambda v:round(v*opacity)))
    if angle: img=img.rotate(angle,Image.Resampling.BICUBIC,expand=True)
    bg.alpha_composite(img,(round(x-img.width/2),round(y-img.height/2)))
def ellipse(bg,box,color,r):
    a=Image.new('RGBA',SZ); ImageDraw.Draw(a).ellipse(box,fill=color);bg.alpha_composite(a.filter(ImageFilter.GaussianBlur(r)))
def matte(im,pts):
    a=Image.new('L',im.size); ImageDraw.Draw(a).polygon(pts,fill=255); im.putalpha(a.filter(ImageFilter.GaussianBlur(.7)));return im

def mask(i):
    # Trace the outer lacquer, not the ribbons / horizontal dowel. Remove white eye backing.
    polys=[[(238,266),(258,268),(278,277),(289,292),(298,313),(302,337),(302,371),(298,394),(289,418),(277,434),(260,445),(241,449),(222,447),(204,439),(190,421),(182,400),(177,375),(175,345),(177,316),(185,294),(197,279),(216,269)],
           [(390,252),(411,254),(429,262),(444,279),(454,303),(458,331),(459,362),(452,392),(442,417),(429,434),(411,444),(389,447),(369,443),(351,433),(340,414),(332,389),(329,362),(330,326),(337,298),(347,276),(365,259)],
           [(546,268),(569,272),(586,284),(596,303),(604,330),(608,356),(604,386),(597,409),(585,429),(568,443),(548,449),(529,447),(510,437),(497,421),(488,398),(483,371),(482,343),(488,315),(498,290),(517,275)]]
    im=matte(load('stand'),polys[i]);
    if i:
        # White studio sweep seen through the openings is not part of the mask.
        roi=im.crop((0,325,768,410)).convert('L').point(lambda v: 255 if v>222 else 0)
        a=im.getchannel('A'); a.paste(ImageChops.subtract(a.crop((0,325,768,410)),roi),(0,325)); im.putalpha(a)
    return im.crop(im.getbbox())

def vignette(im):
    edge=Image.new('L',(160,88));edge.putdata([round(62*min(1,((x-79.5)/90)**2+((y-43.5)/58)**2)) for y in range(88) for x in range(160)]);shade=Image.new('RGBA',SZ,(14,12,21));shade.putalpha(edge.resize(SZ,RS)); im.alpha_composite(shade);return im.convert('RGB')

def memory_bust(key,sat,light,tint):
    img=grade(load(key),sat,light,tint); w,h=img.size
    # The portrait originals have hard crop edges at the shoulders. Let these disappear into the memory.
    edge=Image.new('L',(w,1)); edge.putdata([round(255*min(1,x/22,(w-1-x)/22)) for x in range(w)]);img.putalpha(ImageChops.multiply(img.getchannel('A'),edge.resize((w,h))));return img

def history():
    im=bg('portal',.61,1.08,(1,.94,.84)); guard=memory_bust('crab',.35,.66,(1.04,.93,.92));place(im,guard,38,437,490);place(im,ImageOps.mirror(memory_bust('warden',.37,.69,(1.04,.94,.92))),1204,456,422);return im

def heartbeat():
    im=bg('roof',.42,.56,(1,.93,1.14),.63).filter(ImageFilter.GaussianBlur(8));ch=matte(load('iron_proxy'),[(61,285),(75,274),(516,201),(701,267),(716,281),(710,520),(706,536),(668,547),(644,544),(311,628),(294,643),(237,655),(202,635),(195,623),(99,555),(87,554),(68,535)])
    ch=grade(ch,.065,1.19,(.93,.99,1.06));# pulse belongs to the seam, not an exposed organ
    seam=Image.new('RGBA',ch.size); d=ImageDraw.Draw(seam);d.line([(157,395),(229,440),(451,395)],fill=(255,68,36,215),width=5);d.line([(520,380),(713,340)],fill=(240,57,29,160),width=3)
    glow=seam.filter(ImageFilter.GaussianBlur(11));ch.alpha_composite(glow);ch.alpha_composite(seam.filter(ImageFilter.GaussianBlur(1.4)));ch=ch.crop((57,196,721,659))
    # Use project-painted flooring as the dark foreground shelf.
    floor=bg('corridor',.26,.64,(.92,.9,1)); strip=floor.crop((0,570,1280,704)).resize((1280,239),RS);im.alpha_composite(strip,(0,465));ellipse(im,(222,528,984,627),(5,4,10,210),13);place(im,ch,621,382,747);return im

def entrants():
    im=bg('corridor',.7,1.1,(.87,.98,1.15));
    # Lower edges fall below the frame; a row of bodies, not heads on cards.
    place(im,memory_bust('maker',.24,.62,(.76,.83,1)),1025,548,270)
    place(im,memory_bust('seller',.32,.76,(.86,.89,1)),762,518,355)
    place(im,memory_bust('citizen',.57,1.04,(.84,.98,1.05)),325,427,578);return im

def arena(): return bg('court',.40,.68,(.84,.79,1.08))

def swirl():
    im=arena().filter(ImageFilter.GaussianBlur(2));im=grade(im,.72,.85); c=matte(load('wood'),[(70,287),(82,276),(554,203),(705,261),(709,273),(700,524),(710,535),(709,560),(657,576),(629,567),(301,654),(276,675),(203,694),(170,670),(159,647),(108,604),(100,604),(68,578),(67,553),(76,546)])
    # Reproject the supplied wood grain onto the raised underside of its hinged lid.
    # Rear hinge is the line (80,278) -> (555,202); lift forward edge by 160 source pixels.
    def lift(x,y):
        h=278-(x-80)*76/475-y
        return (x+.76*h,y+1.43*h)
    p0=lift(0,0);px=lift(1,0);py=lift(0,1)
    lid=load('wood').transform(c.size,Image.Transform.AFFINE,(px[0]-p0[0],py[0]-p0[0],p0[0],px[1]-p0[1],py[1]-p0[1],p0[1]),Image.Resampling.BICUBIC)
    lid=grade(matte(lid,[(83,277),(553,201),(550,65),(86,142)]),.62,.67,(1,.88,.79)); lid.alpha_composite(c); c=lid
    # Convert the top surface into the mouth of the patron's open box; keep the rim and front.
    ImageDraw.Draw(c).polygon([(87,281),(553,209),(689,262),(201,346)],fill=(41,24,29));ImageDraw.Draw(c).line([(90,282),(201,342),(684,263)],fill=(153,95,53),width=4)
    for i,x,y,ww,r in [(0,152,275,55,12),(2,300,278,66,-12),(1,385,258,72,6),(0,471,244,81,-9)]:place(c,grade(mask(i),.72,.78),x,y,ww,1,r)
    c=c.crop((63,60,716,698)); shadow=Image.new('RGBA',SZ);ImageDraw.Draw(shadow).polygon([(281,591),(402,682),(845,571),(744,532)],fill=(24,18,25,223));im.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(9)));place(im,grade(c,.75,.84),564,403,566)
    for i,x,y,ww,r,lv in [(1,365,249,50,23,.8),(2,452,175,59,30,.83),(0,620,134,81,13,.86),(1,828,149,94,-20,.97),(2,1009,232,111,-33,.93),(0,1050,395,151,-16,.93)]:place(im,grade(mask(i),.75,lv),x,y,ww,1,r)
    return im

def peeling():
    im=arena();t=bg('tomb',.78,1.22);a=Image.new('L',SZ);d=ImageDraw.Draw(a)
    # Lacquer delaminates in irregular sheets around the arena's centre arch.
    left=[];right=[]
    for y in range(30,528,4):
        k=(y-30)/496; envelope=math.sin(math.pi*k)**.75;mid=762-239*k+30*math.sin(k*9)
        spread=(182+29*math.sin(k*12))*envelope
        left.append((round(mid-spread+(8*math.sin(y*.14)+4*math.sin(y*.53))*envelope),y));right.append((round(mid+spread+14*math.sin(y/22)*envelope),y))
    d.polygon(left+right[::-1],fill=255);im.paste(t,(0,0),a.filter(ImageFilter.GaussianBlur(.8)));edge=ImageDraw.Draw(im);edge.line(left,fill=(71,38,36),width=5);edge.line(right,fill=(130,76,62),width=2)
    # The lifted left lip casts a soft contact shadow onto the scene behind it.
    sh=Image.new('RGBA',SZ);ImageDraw.Draw(sh).line([(x+7,y+3) for x,y in left],fill=(22,14,20,203),width=13);im.alpha_composite(sh.filter(ImageFilter.GaussianBlur(5)))
    outer=[(x-round(17*math.sin(j*math.pi/(len(left)-1))**2*(1+.42*math.sin(y/45))),y) for j,(x,y) in enumerate(left)];fold=Image.new('L',SZ);ImageDraw.Draw(fold).polygon(outer+left[::-1],fill=255);im.paste(grade(arena(),.45,1.48,(1.07,.99,.94)),(0,0),fold.filter(ImageFilter.GaussianBlur(.6)))
    # Floating flakes are sampled from the arena paint itself.
    for x,y,s,ang in [(404,227,39,22),(905,334,29,-34),(445,421,54,-11),(831,102,29,27),(351,471,17,40)]:
        fl=im.crop((x-s,y-s,x+s,y+s)); fl=matte(fl,[(0,s),(int(s*1.9),0),(s+4,s+8),(s//2,2*s-1)]);place(im,grade(fl,.8,1.22),x-21,y+12,s*2,1,ang)
    return im

def reflection(face):
    m=load('mirror').crop((228,37,552,399));a=Image.new('L',m.size);ImageDraw.Draw(a).ellipse((2,1,319,359),fill=255);m.putalpha(a.filter(ImageFilter.GaussianBlur(.9)))
    glass=Image.new('RGBA',m.size,(28,33,43)); f=load(face); f=f.crop((0,0,f.width,round(f.height*.82)));place(glass,grade(f,.65,.9),160,193,293);glass=Image.blend(glass.convert('RGB'),m.convert('RGB'),.16).convert('RGBA'); a=Image.new('L',m.size);ImageDraw.Draw(a).ellipse((22,21,300,337),fill=255);m.paste(glass,(0,0),a.filter(ImageFilter.GaussianBlur(1)));return m

def mirrors():
    im=bg('portal',.40,.77,(1,.85,1.12));
    for face,x,y,w in [('court_face',521,317,88),('night',751,317,88),('travel',414,335,146),('court_face',878,335,146),('night',171,343,320),('travel',1114,343,320)]: 
        m=reflection(face);squeeze=.7 if w>=300 else .77; m=m.resize((round(m.width*squeeze),m.height),RS); tilt=11 if x>640 else -11
        place(im,m,x,y,round(w*squeeze),1,tilt);
    for i,x,y,w,r in [(2,408,412,52,16),(0,853,400,54,-17),(1,201,493,96,14),(0,1078,488,99,-17)]:place(im,grade(mask(i),.65,.88),x,y,w,1,r)
    return im

CUTS=[('lore_sealed_tomb',history,97,721115,'Painterly feudal Japan. Push slowly between the two still sentries toward the sealed door. The light on its threshold dwindles; hold on the dark seal.'),
 ('lore_iron_heartbeat',heartbeat,97,721203,'Painterly feudal Japan. Lock the camera. A single red heartbeat travels the seam of the closed box and subsides to darkness. Keep the latch still.'),
 ('lore_faceless_queue',entrants,97,721319,'Painterly feudal Japan. Track slowly past the line from the distant entrant to the near one. A narrow bar of shadow passes over each lacquer face. End on the nearest unblinking eyes.'),
 ('lore_masks_take_flight',swirl,121,721421,'Painterly feudal Japan. Hold on the open box as the loose masks lift into one clockwise spiral. Follow the nearest ivory mask up, then ease to a stop before it passes the lens.'),
 ('lore_arena_peels',peeling,121,721523,'Painterly feudal Japan. Hold the central vanishing point steady. The courtyard surface curls away from the existing fissure in slow lacquer flakes, widening the view into the red tomb. Settle on the doorway.'),
 ('lore_hall_of_mirrors',mirrors,121,721617,'Painterly feudal Japan. Glide down the middle of the hall. The suspended masks turn one after another to face the lens while the reflected women stay still. Stop before the far doorway.')]
NEG='shortcut, text, subtitles, watermark, gore, photorealism, flicker, jitter, jump cut, deformed face, new people, duplicate limbs, extra masks appearing, melting props, unstable architecture'

def main():
    ap=argparse.ArgumentParser();ap.add_argument('--traveler',type=Path,required=True);args=ap.parse_args();SOURCES.update(showdown=ROOT,traveler=args.traveler.resolve());(OUT/'plates').mkdir(exist_ok=True)
    shots=[];records={};sheet=Image.new('RGB',(960,3*206),(30,29,32));draw=ImageDraw.Draw(sheet)
    for n,(name,fn,length,seed,prompt) in enumerate(CUTS):
        used.clear();im=vignette(fn());p=OUT/'plates'/(name+'.png');im.save(p,compress_level=6);shots.append(dict(name=name,image=p.relative_to(ROOT).as_posix(),width=1280,height=704,length=length,seed=seed,prompt=prompt,negative=NEG,steps=20));records[name]={'inputs':sorted(used),'sha256':sha(p)}
        x=(n%2)*480;y=(n//2)*206;sheet.paste(im.resize((338,186),RS),(x+71,y));draw.text((x+71,y+188),name,fill=(239,232,222));print(name)
    sheet.save(OUT/'contact-sheet.jpg',quality=92);docs=ROOT/'rust/docs/story-mode';markers={f'{p.relative_to(docs).as_posix()}:{i}':line.strip() for p in sorted(docs.rglob('*.md')) for i,line in enumerate(p.read_text('utf8').splitlines(),1) if '[WAN]' in line}
    for name,data in [('shots',shots),('provenance',{'sources':pins,'plates':records,'literal_markers':markers})]: (OUT/(name+'.json')).write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n',encoding='utf8')
if __name__=='__main__': main()
