"""Standalone concept sheet. Run with python capital_atlas.py."""
from pathlib import Path
from concurrent.futures import ProcessPoolExecutor
from settlements import K, Scene, STYLES, house, patch, ragged, curtain, gatehouse, np
from settle_parts import slit
from settle_civs import leaves, plain

OUT = Path(__file__).resolve().parent / 'capital-atlas'
ART = OUT.parents[2] / 'crates/ffh-play/assets/app/r3d/hd2d/art'
if (OUT.parent / "ordinary").is_dir():
    ART = OUT.parent / "ordinary"


from copy import copy
from settle_civs import tower
from settle_parts import disc


def halo(s, st, w, big):
    s.drum(0,0,w*.6,2,st.metal)
    s.lathe(0,0,2,[(w*.5,0),(w*.44,w*.19),(w*.29,w*.32),(0,w*.38)],st.roof,16)
    # Keep the gilded field parallel to the picture plane behind the dome.
    center = np.array([0, 0, w*.29]) - K.VIEW*w*.84
    up = np.array([0, K.SIN, K.COS])
    for i,(radius,color) in enumerate([(.83,'#aa5715'),(.78,'#ffeb93'),
                                       (.715,'#bc761e'),(.67,'#ffcd46')]):
        origin = center + K.VIEW*(i*.12)
        pts = [origin + [x,0,0] + up*z for x,z in disc(0,0,radius*w,64)]
        s.new()
        s.poly(pts,plain(color,light=.64),origin-K.VIEW,line=0,cast=False)
    s.lamp((0,-4,w*.68),.85,w,st.lamp)


def draw(c):
    K.SS = 2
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

    def ridge(heights,w=19,y=23):
        for x,h in zip(np.linspace(-101,101,len(heights)), heights):
            if h:
                spire(x+r(-3,3),y+r(-8,8),w*r(.78,1.24),h)

    def flag(x,h,y=8):
        line((x,y,0),(x,y,h),1.2)
        s.poly([(x,y,h),(x+31,y,h-5),(x+17,y,h-9),(x+25,y,h-16),(x,y,h-13)],st.roof)

    def hall(x,y,w,h,turn=0,z=0):
        with s.at(x,y,z,turn):
            s.gable(w,34,h,w*.42,st.wall,st.roof)
            with s.at(0,-18):
                st.door(s,st,9,16)
                for a in range(10,int(w/2),8):
                    for sign in [-1,1]:
                        slit(s,st,a*sign,9,3,9)

    def bridge(a,b,z,y=9):
        block((a+b)/2,y,b-a,10,10,z)
        for x in range(a,b,21):
            s.box(x,y,4,6,z,st.wall)

    def trees(xs,k):
        for x in xs:
            with s.at(x,r(-24,5),scale=k*r(.7,1.25)):
                st.tree(s,0,0,g)

    def rampart(h):
        curtain(s,st,[(-116,-6),(-87,-25),(-38,-31),(16,-29),(72,-35),(111,-13)],h)

    if c=='amurites':
        ridge([69,155,116,181,88,67,102,135,62])
        for x,z,w in [(-71,95,25),(22,64,29),(78,113,18)]:
            block(x,1,w*1.6,31,z)
            s.bush(x,1,w,z,st.roof,w*.82)
            line((x,1,z),(x+24,1,z+w+17),3,st.trim)
        bridge(-74,81,47)
    elif c=='balseraphs':
        for x in range(-105,110,17):
            spire(x,r(2,32),r(15,36),r(67,156),lean=r(-24,24))
        for x,h in [(-89,138),(-23,193),(54,121),(82,158)]:
            flag(x,h)
            s.bush(x,8,17,h-35,st.roof,23)
        for a,b,h in [(-89,-23,123),(-23,82,145)]:
            s.tube([(a,8,h),((a+b)/2,7,h-41),(b,8,h)], [2]*3,st.trim)
    elif c=='grigori':
        ridge([72,90,58,69,52,73,148,100,61])
        for x,h in [(-87,42),(-41,58),(8,35),(68,51)]:
            hall(x,-1,46,h,r(-14,14))
        bridge(-107,89,26,-22)
        spire(44,-9,24,129)
    elif c=='malakim':
        for y in [26,1,-20]:
            for x in range(-98,108,29):
                h=r(27,62)+y*.55
                block(x,y,31,29,h)
                if r()<.55:
                    s.bush(x,y,16,h,st.roof,14)
        for x,h,w in [(-80,147,11),(-54,107,10),(19,96,48),(81,128,13)]:
            spire(x,7,w,h)
        trees([-103,-36,62,101],3)
    elif c=='hippus':
        for y in [24,-8,-25]:
            for x in range(-111,115,32):
                spire(x+r(-7,7),y,r(26,39),r(34,76))
        for x,h in [(-105,93),(-67,119),(-51,98),(11,83),(62,122),(83,108)]:
            flag(x,h)
    elif c=='kuriotates':
        ridge([89,143,172,132,82,53,88,93,109,76],22)
        for i,x in enumerate(range(-107,113,16)):
            other=STYLES[['elohim','grigori','malakim'][i//5]]
            other.tower(s,other,x,r(-24,1),18,r(44,98),turn=0,lean=0)
        bridge(-61,78,73)
        bridge(-32,96,46,-9)
    elif c=='elohim':
        for x,y,h,w in [(-89,7,91,30),(-35,24,176,42),(16,11,113,29),(73,23,137,38),(98,-9,67,23)]:
            spire(x,y,w,h)
        trees([-109,-69,-11,49,87],4)
        for x in [-64,6,59]:
            hall(x,-15,46,23)
    elif c=='doviello':
        ridge([32,74,56,85,41,53,66,42])
        for x,y,w,h,t in [(-74,8,71,38,-26),(6,14,81,51,18),(78,3,57,29,-12),(-27,-19,67,27,-14)]:
            hall(x,y,w,h,t)
            for a in [-1,1]:
                line((x,y,h+w*.4),(x+w*.31*a,y,h+w*.55),3)
        trees([-109,46,107],2)
    elif c=='clan_of_embers':
        ridge([79,105,65,98,67,147,116,169,94,62],23)
        for i in range(-108,114,12):
            line((i,-20,0),(i+r(-17,17),-20,r(30,72)),3)
        rampart(24)
        for x in [-74,-22,41,89]:
            spire(x,-18,24,r(49,91))
    elif c=='luchuirp':
        ridge([141,116,133,68,79,63,107,91,56],19)
        for x,h in [(-85,37),(-29,51),(26,40),(81,29)]:
            block(x,0,55,40,h)
        for x,h in [(-41,108),(44,156),(87,83)]:
            line((x,0,0),(x,0,h),4)
            line((x-23,0,h-18),(x+42,0,h-5),3)
            line((x,0,h),(x+41,0,h-5))
            line((x+39,0,h-5),(x+39,0,h-38),1)
            s.box(x+39,0,8,8,9,wood,z=h-41)
    elif c=='illians':
        ridge([67,86,101,133,112,89,110,69,48],25)
        for x in range(-110,110,13):
            h=195-abs(x+62)*.91+r(-25,22)
            s.tube([(x,36,0),(x-13,36,h*.75),(x-29,36,h)], [21,12,0],st.roof)
        trees([-88,-43,-14,35,73,100],3)
    elif c=='infernal':
        ridge([166,139,106,78,93,55,85,123,184],22)
        for x in [-104,-76,-44,36,62,94]:
            h=abs(x)*1.8
            s.tube([(x,3,0),(x*1.28,3,h*.62),(x*.79,3,h+22)],[14,9,0],st.dark)
            spire(x,-12,21,r(42,96))
        for z in [80,110]:
            s.tube([(-100,3,z),(0,3,z-48),(100,3,z)],[2]*3,st.trim)
        for x in [-51,0,37]:
            s.lamp((x,-30,27),4,62,st.lamp)
    elif c=="mercurians":
        st = copy(st)
        st.tower = tower(halo, 0, (.62,.38), .82, peak=1.7)
        st.cap = lambda scene,x,y,w,z: scene.drum(x,y,w*.65,3,st.metal,z=z)
        for i in range(3):
            for j in range(5-i):
                spire(-97+47*j+i*22,32-i*20,23,168-19*j-36*i+r(-7,7))
        rampart(29)
        gatehouse(s,st,-32,34,48)
    elif c=='sidar':
        ridge([57,122,134,0,0,62,91,94,84,46],17)
        for a,b,h in [(-106,-41,63),(-44,53,29),(40,102,47)]:
            bridge(a,b,h)
            for x in range(a,b,14):
                block(x,3,10,16,r(18,h))
        trees([-90,-37,4,83],3)
    elif c=='svartalfar':
        for x,h in [(-93,154),(-57,112),(-12,129),(27,202),(79,164),(101,94)]:
            s.tube([(x,20,0),(x-14,20,h*.6),(x,20,h)],[10,7,2],wood)
            for a in [-1,1]:
                line((x-12,20,h*.56),(x+a*27,20,h-8),3)
                s.bush(x+a*16,20,23,h-12,leaves('#384856'),14)
            spire(x,1,14,h-5)
        for z in [54,92]:
            s.tube([(-93,6,z),(-42,6,z-29),(27,6,z+12),(90,6,z-8)],[3]*4,st.trim)
        ridge([56,73,85,48,65,82,123,82,55],14,-14)
    elif c=='aifon':
        ridge([55,82,125,79,55,95,139,111,74],26)
        for i in range(15):
            x=r(-105,105)
            a=r(18,39)
            h=r(36,81)
            s.tube([(x,-3,0),(x-a,-3,h*.6),(x,-3,h),(x+a,-3,h*.63),(x+6,-3,h*.42)],[9,7,5,4,1],st.trim)
        trees([-110,-61,-22,41,87],4)
    elif c=='brood':
        for x,h in [(-91,41),(-56,91),(-15,51),(26,145),(63,108),(94,54)]:

            for z in range(0,int(h),21):
                s.boulder(x+r(-6,6),14,r(16,25),28,st.wall,z=z,seed=int(z+x+200))
            spire(x,7,28,71,h-19)
            for z in range(28,h,32):
                spire(x-8,-6,19,39,z)
        ridge([49,72,56,41,57,88,69,48],25,-15)
    elif c=='fey_court':
        for x in range(-108,110,22):
            spire(x,r(5,30),r(25,51),r(78,164),lean=r(-12,12))
        ridge([34,59,76,51,89,47,57],32,-13)
        trees([-99,-65,-38,22,67,108],2)
    elif c=='necropolis':
        for x in range(-103,107,17):
            h=199-abs(x-56)*.78+r(-21,17)
            spire(x,r(12,33),r(9,15),h)
        for x in range(-93,100,33):
            block(x,-4,29,38,r(22,63))
            spire(x,-10,10,r(62,101))
        trees([-101,-42,19,81],4)
    elif c=='patrians':
        for x,w,h in [(-78,29,53),(-9,43,99),(63,32,72),(96,21,44)]:
            s.drum(x,19,w,h,st.wall)
            s.bush(x,19,w+3,h,st.roof,w*.83)
            spire(x,19,10,32,h+w*.63)
        for x in range(-104,108,12):
            s.drum(x,-13,4,41,st.trim)
        block(0,-13,216,15,10,41)
        hall(-28,-22,58,38)
    elif c=='scaled_kingdom':
        for x,y,w,n in [(-78,12,74,4),(12,25,113,7),(82,0,61,3)]:
            for j in range(n):
                block(x,y,w-j*12,w*.57-j*5,15,j*15)
            spire(x,y,25,48,n*15)
        trees([-107,-51,58,97],3)
    elif c=='barbarian':
        ridge([53,82,51,67,115,76,53,37],31)
        for x in range(-109,115,6):
            line((x,-18,0),(x+r(-9,9),-18,r(20,49)),3)
        for x in [-93,-65,78]:
            spire(x,-12,19,145 if x<0 else 107)
            flag(x,169 if x<0 else 129)
    elif c=='dawn_knights':
        ridge([48,71,80,111,123,161,189,128,71],21)
        for x in range(-95,98,25):
            spire(x,-6,18,r(51,78))
        for x,h in [(-70,105),(20,164),(78,147)]:
            flag(x,h)
        rampart(19)
    elif c=='free_city':
        for x in range(-100,111,22):
            hall(x,21,26,r(43,89),r(-14,14))
        for x in range(-112,105,28):
            hall(x,-6,29,r(24,59),r(-13,13))
        for x,h in [(-72,122),(88,95)]:
            spire(x,16,26,h)
        bridge(-76,87,26,-23)
    elif c=='free_companies':
        for x,w,h in [(-91,35,67),(-46,46,111),(8,40,64),(71,58,88)]:
            block(x,15,w,37,h)
            for a in [-1,1]:
                spire(x+w*.41*a,2,16,h+r(10,29))
            flag(x,h+48)
        rampart(36)
        gatehouse(s,st,-35,28,48)
    elif c=='hill_clans':
        for x,y,h in [(-82,24,56),(-26,16,27),(28,31,86),(84,10,41)]:
            for i in range(7):
                s.boulder(x+r(-24,24),y+r(-18,12),r(17,28),r(.77,1.22)*h,st.rock,seed=i)
            for j in [-18,0,18]:
                spire(x+j,y,21,r(34,81),h*.75)
        trees([-105,-56,3,54,98],3)
    elif c=='scorched_host':
        for x in range(-100,112,15):
            spire(x,r(0,28),r(12,19),r(52,131),lean=22)
            line((x,-13,0),(x+38,-13,r(56,98)),2,st.dark)
        for x,h in [(-101,146),(-86,122),(-39,113),(45,138)]:
            flag(x,h)
        rampart(14)
    else:
        raise ValueError(c)
    street(-107,107,-32,23)
    street(-94,94,-44,16)
    street(-54,51,-54,11)
    K.render(s,width=320,height=310,bloom=.12).save(OUT/f'{c}.png')


def batch(names):
    OUT.mkdir(exist_ok=True)
    with ProcessPoolExecutor(4) as pool:
        for f in [pool.submit(draw,n) for n in names]:
            f.result()

GROUPS = [
    dict(amurites='Observatory colleges', balseraphs='Festival ropes', grigori='Guildhall square',
         elohim='Orchard monasteries', kuriotates='Bridged quarters', malakim='Courtyard domes',
         hippus='Gathering of banners', luchuirp='Crane yards', doviello='Antler halls'),
    dict(illians='Glacier shelf', infernal='The chained gorge', mercurians='Ranks of halos',
         clan_of_embers='Brazier wards', sidar='Broken arcades', svartalfar='Suspended galleries',
         aifon='Spiral reefs', brood='Stacked nests', fey_court='Cap gardens'),
    dict(patrians='Domed forums', scaled_kingdom='Temple terraces', necropolis='Sepulchral ridge',
         free_city='Gable streets', free_companies='Company keeps', dawn_knights='Pennant stair',
         hill_clans='Hilltop villages', barbarian='Stockade camps', scorched_host='Raked palisades')
]


def boards():
    from PIL import Image, ImageDraw, ImageFont
    from six_capitals import NAMES
    roster = [c for group in GROUPS for c in group]
    assert len(set(roster)) == len(roster) and set(roster) == set(STYLES)-set(NAMES)
    index = Image.new('RGB',(1500,1080),'#151e22')
    for n,group in enumerate(GROUPS):
        page = Image.new('RGB',(2025,1530),'#151e22')
        d = ImageDraw.Draw(page)
        def label(x,y,t,size,col='#efe6d4',font='Sans',canvas=d):
            face=ImageFont.truetype('DejaVu'+font+'.ttf',size)
            canvas.text((x,y),t,fill=col,font=face,anchor='mm')
        label(1012,48,f'Capital skylines   /   {n+1:02}',43,font='Serif')
        for k in range(3):
            for x,name in [(143,'ORDINARY CITY'),(460,'CAPITAL')]:
                label(25+k*666+x,104,name,17,'#b8ccc6')
        for i,(c,name) in enumerate(group.items()):
            title=c.replace('_',' ').title().replace(' Of ',' of ')
            x,y=25+i%3*666,132+i//3*389
            d.rectangle((x,y,x+642,y+374),'#344343')
            d.rectangle((x,y,x+642,y+49),'#253133')
            label(x+321,y+25,title+'   /   '+name,23,'#ecc589','Serif')
            for a,path in [(143,ART/f'city_{c}_3.png'),(460,OUT/f'{c}.png')]:
                im=Image.open(path).convert('RGBA')
                page.paste(im,(x+a-im.width//2,y+365-im.height),im)
            mask=im.getchannel('A').point(lambda v:255 if v>105 else 0)
            mask.thumbnail((177,145),Image.Resampling.LANCZOS)
            mid=124+222*i
            page.paste('#c4d4cb',(mid-mask.width//2,1464-mask.height,mid-mask.width//2+mask.width,1464),mask)
            label(mid,1493,title,18)
            mid=83+166*i
            small=im.copy()
            small.thumbnail((158,145),Image.Resampling.LANCZOS)
            index.paste(small,(mid-small.width//2,n*360+151-small.height),small)
            mask.thumbnail((138,121),Image.Resampling.LANCZOS)
            base=n*360+291
            index.paste('#c4d4cb',(mid-mask.width//2,base-mask.height,mid-mask.width//2+mask.width,base),mask)
            label(mid,base+26,title,15,canvas=ImageDraw.Draw(index))
        page.save(OUT/f'comparison-{n+1}.png')
    index.save(OUT/'overview.png')


if __name__=='__main__':
    batch([c for group in GROUPS for c in group])
    boards()
