"""Standalone concept sheet. Run with python six_capitals.py."""
from pathlib import Path
from concurrent.futures import ProcessPoolExecutor
from settlements import K, Scene, STYLES, house, patch, ragged, curtain, gatehouse, np
from settle_parts import slit
from settle_civs import leaves, plain

OUT = Path(__file__).resolve().parent / 'six-capitals'
ART = OUT.parents[2] / 'crates/ffh-play/assets/app/r3d/hd2d/art'
NAMES = dict(bannor='Cathedral wards', khazad='Mountain stairs', sheaim='Hanging streets',
             lanun='Tidal docks', ljosalfar='High groves', calabim='Estate cliffs')


def draw(c):
    K.SS = 3
    s, st = Scene(), STYLES[c]
    g = np.random.default_rng(st.seed+88)
    r = g.uniform
    wood = K.wood()
    patch(s, ragged(123, 58, 3), st.soil)

    def spire(x,y,w,h,z=0,lean=0):
        with s.at(z=z):
            st.tower(s, st, x,y,w,h, turn=g.choice(st.turns) if st.turns else r(-32,32), lean=lean)

    def block(x,y,w,d,h,z=0):
        s.box(x,y,w,d,h,st.wall,z=z)
        s.box(x,y,w+3,d+2,3,st.trim,z=z+h-2)
        with s.at(x,y-d/2-1,z):
            for a in range(5,int(w)-2,9):
                slit(s,st,a-w/2,h*.27,3,h*.49)

    def street(a,b,y,h,z=0):
        x=a
        while x<b:
            w=r(8,13)
            with s.at(z=z):
                house(s,st,x,y+r(-5,5),w,r(.55,1.26)*h,r(-39,39))
            x+=w*.92

    def line(a,b,d=1.5,mat=wood):
        s.tube([a,b],[d,d],mat,n=5)

    if c=='bannor':
        for x,y,h in [(-91,16,93),(-50,30,171),(-3,17,119),(45,23,152),(88,4,77),(-31,-15,86)]:
            with s.at(x,y,turn=r(-16,16)):
                s.gable(35,44,h*.46,25,st.wall,st.roof)
                for a,b,k in [(-13,-16,1),(11,-17,.82),(3,13,.73)]:
                    spire(a,b,16,h*k)
                with s.at(0,-23):
                    st.door(s,st,10,25)
        curtain(s,st,[(-112,-9),(-73,-26),(-47,-25),(-12,-35),(30,-26),(72,-31),(109,-12)],18)
        for x in [-87,-53,20,53,94]:
            spire(x,-30,14,r(40,76))
        gatehouse(s,st,-38,25,30)
    elif c=='khazad':
        for i in range(19):
            x=r(-110,103)
            s.boulder(x,32,r(18,34),205-abs(x+57)*.98+r(-17,17),st.rock,seed=i)
        for i,(x,w) in enumerate([(0,209),(-9,175),(-32,133),(-49,89),(-58,51)]):
            y=-25+i*15
            block(x,y,w,33,29,i*29)
            for a in np.arange(x-w/2+6,x+w/2-3,19):
                spire(a,y-9,r(12,18),r(26,55),29*i)
            street(x-w/2,x+w/2,y-14,12,i*29)
        with s.at(21,-44):
            st.door(s,st,22,30)
    elif c=='sheaim':
        for x,h in [(-102,132),(-87,173),(-65,99),(-46,130),(-23,202),(-8,237),(9,182),(31,95),(58,142),(79,200),(94,154)]:
            spire(x,19,15,h,lean=x*.19)
        for a,b,z in [(-96,-21,87),(-85,-16,64),(-19,86,109),(7,78,73)]:
            for dz in (0,6):
                s.tube([(a,19,z+dz),((a+b)/2,19,z-14+dz),(b,19,z+dz)], [2]*3,st.trim)
        for x in range(-110,114,11):
            spire(x,r(-25,4),r(9,14),r(44,115),lean=r(-12,12))
        for x in [-63,-11,46]:
            s.lamp((x,-31,35),3,44,st.lamp)
    elif c=='lanun':
        with s.at(1,-36):
            patch(s,ragged(157,49,6),plain('#31797e'),.6)
        for x in range(-112,114,15):
            spire(x,r(4,32),r(13,22),r(42,88)+max(0,44-abs(x+50)))
        street(-116,112,-9,33)
        for x,y,h in [(-129,-13,78),(-94,-54,110),(-63,-65,83),(26,-61,65),(78,-39,133),(115,-31,90),(138,-12,59)]:
            s.box(x,y,32,11,6,wood)
            line((x,y,2),(x,y,h),1.6)
            line((x-15,y,4),(x,y,h-6),.65)
            line((x+14,y,4),(x,y,h-6),.65)
            for z,w in [(h*.58,14),(h*.81,10)]:
                line((x-w,y,z),(x+w,y,z),1)
                s.poly([(x-w,y,z),(x+w,y,z),(x+w*.65,y-4,z-14),(x-w*.8,y-4,z-17)],st.trim)
            s.poly([(x,y,h),(x+18,y,h-4),(x,y,h-9)],plain('#e55630'))
        for x in [-110,-42,3,58,95]:
            s.box(x,-45,10,r(48,76),4,wood)
            street(x,x+5,-30,15,4)
    elif c=='ljosalfar':
        for x,y,h,w in [(-88,22,108,38),(-46,32,159,47),(4,24,142,35),(56,20,88,40),(91,14,119,31),(-73,-19,62,30),(34,-13,57,25)]:
            s.tube([(x,y,0),(x-8,y,h*.55),(x+5,y,h)],[14,9,5],wood)
            for j in range(10):
                a,b,z=x+r(-w,w),y+r(-15,15),h+r(-19,14)
                line((x-6,y,h*.54),(a,b,z),3)
                s.bush(a,b,r(13,27),z,leaves(g.choice(['#47782e','#759733','#325f38'])),r(9,21))
            spire(x,y,17,r(51,82),h-23)
            s.drum(x,y-8,23,5,wood,z=h*.55)
            street(x-14,x+16,y-14,17,h*.55+5)
        for x in range(-100,110,16):
            spire(x,r(-32,-10),14,r(47,104))
    else:
        for x,y,z in [(-77,19,63),(47,24,98),(90,10,54)]:
            for i in range(8):
                s.boulder(x+r(-25,25),y-9,r(15,25),z+r(1,12),st.rock,seed=i)
            block(x,y,60,42,31,z)
            with s.at(x,y,z+30):
                s.gable(57,39,7,23,st.wall,st.roof)
            for a in [-27,-13,9,26]:
                spire(x+a,y+r(-23,17),r(12,18),r(62,116),z)
        for y in [8,-7,-20]:
            street(-104,109,y,17)
        for x in [-97,-54,-23,27,83]:
            spire(x,-26,12,r(38,61))
    if c!='lanun':
        street(-109,109,-35,21)
        street(-83,83,-48,13)
        street(-49,41,-56,9)
    K.render(s,width=320,height=310,bloom=.12).save(OUT/f'{c}.png')


if __name__=='__main__':
    OUT.mkdir(exist_ok=True)
    with ProcessPoolExecutor(4) as pool:
        list(pool.map(draw,NAMES))


def board():
    from PIL import Image, ImageDraw, ImageFont
    page = Image.new('RGB',(1360,1530),'#151e22')
    d = ImageDraw.Draw(page)
    def label(x,y,t,n,col='#efe6d4',font='Sans'):
        d.text((x,y),t,fill=col,font=ImageFont.truetype('DejaVu'+font+'.ttf',n),anchor='mm')
    label(680,49,'Six capital skylines',42,font='Serif')
    for start in (26,692):
        for x,name in [(143,'ORDINARY CITY'),(460,'CAPITAL')]:
            label(start+x,107,name,16,'#b8ccc6')
    for i,(c,name) in enumerate(NAMES.items()):
        x=26+i%2*666
        y=132+i//2*389
        d.rectangle((x,y,x+642,y+374),'#344343')
        d.rectangle((x,y,x+642,y+49),'#253133')
        label(x+321,y+25,c.title()+'   /   '+name,22,'#ecc589','Serif')
        for a,path in [(143,ART/f'city_{c}_3.png'),(460,OUT/f'{c}.png')]:
            im=Image.open(path).convert('RGBA')
            page.paste(im,(x+a-im.width//2,y+365-im.height),im)
        mask=im.getchannel('A').point(lambda v:255 if v>105 else 0)
        mask.thumbnail((179,141),Image.Resampling.LANCZOS)
        mid=130+220*i
        page.paste('#c4d4cb',(mid-mask.width//2,1464-mask.height,mid-mask.width//2+mask.width,1464),mask)
        label(mid,1493,c.title(),18)
    page.save(OUT/'comparison.png')


if __name__=='__main__':
    board()
