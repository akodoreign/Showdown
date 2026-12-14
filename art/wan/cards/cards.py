"""Shot recipes. Crop=(left,top,width), height=width*11/20 in original source pixels."""
from motifs import *

def group(role,positions):return ''.join(at(figure(role,i%2),*p) for i,p in enumerate(positions))
def ripple(x,y,s):return at(line('M-64 -1 Q-45 -12 -14 -10 M30 -9 Q88 -7 67 3 M51 8 Q5 16 -41 8','#d9d9be',1.4),x,y,s,opacity=.63)
def shadow():
    # Articulated fox mask and small attendant on rods behind the illuminated lattice.
    a=path('M-23 0 L-22 -19 Q-35 -36 -28 -51 L-40 -63 L-42 -94 L-21 -77 Q-9 -83 2 -75 L23 -92 L20 -65 L36 -56 L44 -53 L32 -44 L15 -40 Q5 -30 6 -17 L22 -2Z','#462d32')+line('M-22 -33 L-48 -16 L-51 -1 M12 -35 L36 -24 L53 -38','#412a2c',5)+path('M-14 -66 Q-5 -71 2 -65 L-7 -62Z','#d07b4e')
    return at(a,288,206,.93)+at(a,442,200,.68,-1)+line('M262 245 L273 180 M454 242 L447 188','#493336',2)

def lantern():return path('M-20 0 L-17 -13 L-9 -17 L-6 -38 L-17 -43 L-25 -55 Q0 -50 24 -55 L16 -43 L5 -38 L9 -17 L18 -12 L23 0Z','#403e43')+path('M-17 -57 Q-22 -72 -9 -80 Q-8 -69 -1 -74 Q4 -80 1 -94 Q23 -81 12 -68 Q22 -72 21 -80 Q30 -63 15 -56Z','#7f9872')+path('M-7 -57 Q-10 -68 0 -73 Q-1 -66 6 -68 Q11 -70 14 -71 Q10 -61 6 -57Z','#b6b791')

def cards():
    return [
    ('unicorn_steppe','banner_outer','ambient','middle',(0,404,240),banner(145,83,0),'A breeze lifts the free hem outward, then it settles back against the pole. Only the cloth moves.'),
    ('unicorn_steppe','banner_inner','ambient','middle',(216,363,240),banner(116,73,1),'One shallow wave passes down the hanging cloth. The tether, pole and horizon hold still.'),
    ('kakita_garden','fan_gallery','ambient','middle',(48,311,520),group('court',[(112,321,.85,1),(213,318,1,-1),(320,320,.87,1),(442,318,1.06,-1),(553,322,.8,-1)]),'The courtiers tilt their open fans toward their cheeks and back, slightly out of time.'),
    ('kakita_garden','pond_koi','ambient','middle',(398,684,160),at(fish(),305,212,.65)+at(fish(),480,156,.45,-1)+ripple(305,218,.9),'The larger koi breaks the surface, sweeps its tail, and sinks just below the ripples.'),
    ('dragon_monastery','courtyard_kata','ambient','far',(1536,404,480),group('monk',[(67,242,.68,1),(191,242,.78,1),(329,242,.86,1),(461,244,.84,1),(568,241,.65,1)]),'The monks shift weight into one low kata block together and return to their starting guards. Feet stay planted.'),
    ('phoenix_temple','flame_tender','ambient','middle',(558,558,480),at(figure('priest'),375,318,1.55)+at(figure('priest'),153,321,1.07),'The nearest shugenja extends the ladle toward the brazier, pauses, then draws the sleeve back. The attendant holds still.'),
    ('plains_of_thunder','horizon_walkers','lightning flash','far',(1460,400,560),group('dead',[(134,194,.50,1,.7),(259,203,.62,1,.8),(381,195,.45,-1,.63),(452,203,.58,1,.7)]),'The distant silhouettes shamble one slow step through the haze. The existing light holds steady.'),
    ('plains_of_thunder','jade_brazier','ambient','middle',(1850,400,440),at(lantern(),252,259,1.45),'Only the small jade flame leans and straightens above the stone cup.'),
    ('river_bridge','heron_strike','ko','middle',(305,472,360),at(heron(),181,231,.95)+ripple(181,232,.7),'The heron draws its neck back and darts its beak into the water once; small rings spread as it straightens.'),
    ('river_bridge','village_washers','super_flash','middle',(308,438,520),group('washer',[(163,205,.68,1),(269,206,.83,1),(403,205,.77,-1)])+at(path('M-50 -4 Q-7 2 49 -5 L41 12 Q-5 19 -41 10Z','#796c50')+oval(0,-4,50,5,'#53685e'),306,210,.65),'The villagers pause by the wash tub and glance toward the fighting, then bend toward the cloth again.'),
    ('scorpion_rooftops','shoji_foxes','ambient','middle',(1680,405,220),shadow(),'Two mask puppets bow and turn in profile behind the fixed paper lattice; the lantern and window bars remain still.'),
    ('kaiu_wall','parapet_sentries','ko','middle',(140,280,340),group('guard',[(150,266,1.06,1),(410,266,1.02,-1)]),'The Crab sentries lift their studded clubs in salute, hold one beat, and lower them.'),
    ('lion_ford','lion_war_drums','round_index','middle',(1425,396,500),at(figure('lion'),171,266,1.04)+at(drum(),222,268,1.05)+at(figure('lion'),389,265,.92)+at(drum(),430,267,.92),'The two Lion drummers alternate downward strokes onto the drumheads in a measured march and rebound to the opening beat.'),
    ('lion_ford','troop_roar','ko','middle',(2000,418,480),group('troop',[(77,251,.63,1),(169,249,.74,1),(271,252,.88,1),(395,247,.79,1),(510,245,.61,1)]),'The formation raises a single victory shout; shoulders lift in a wave and settle.'),
    ('squid_shrine','junk_at_anchor','ambient','far',(145,366,560),at(boat(),332,254,1.15),'The anchored junk rocks gently on one swell; its hull returns to the original waterline.'),
    ('squid_shrine','deck_cheer','ko','far',(205,386,400),at(boat(),368.8,323.6,1.61),'The pirates on deck lift their arms in a staggered cheer and lower them. Hull and rigging stay nearly still.'),
    ('tomb_of_iuchiban','ghost_runner','trap fires','far',(310,362,560),at(runner(),250,239,1.07,1,.67)+at(runner(),143,235,.61,1,.36),'A running shade takes one stride and breaks apart into a faint trail of dust; the colonnade does not move.'),
    ]

OVERRIDE={'pond_koi':'art/arena_refs/kakita_garden.png','heron_strike':'art/arena_refs/river_bridge.png','shoji_foxes':'art/backdrops/ryoko_owari_rooftop.png','parapet_sentries':'art/backdrops/kaiu_wall_battlement.png'}
