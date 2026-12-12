# Generates fake icon/*.png for the UI demo (screenshots only; never shipped).
import math, os, sys
from PIL import Image, ImageDraw, ImageFilter
out = sys.argv[1]; os.makedirs(out, exist_ok=True)
def grad(w,h,c1,c2,diag=True):
    im = Image.new("RGB",(w,h)); px = im.load()
    for y in range(h):
        for x in range(w):
            t = ((x+y)/(w+h)) if diag else y/h
            px[x,y] = tuple(int(c1[i]+(c2[i]-c1[i])*t) for i in range(3))
    return im
def app(name,c1,c2,shape):
    s=96; im=grad(s,s,c1,c2).convert("RGBA"); d=ImageDraw.Draw(im)
    w=(255,255,255,255)
    if shape=="spotify":
        im=Image.new("RGBA",(s,s),(30,215,96,255)); d=ImageDraw.Draw(im)
        for i,(y,r) in enumerate([(34,30),(50,25),(64,19)]):
            d.arc([48-r*1.3,y-2,48+r*1.3,y+r*1.6],200,340,fill=(0,0,0,255),width=7-i)
    elif shape=="telegram":
        d.polygon([(22,48),(74,26),(64,72),(48,60),(40,70),(40,56)],fill=w)
    elif shape=="insta":
        d.rounded_rectangle([22,22,74,74],16,outline=w,width=7); d.ellipse([36,36,60,60],outline=w,width=7); d.ellipse([62,28,68,34],fill=w)
    elif shape=="gmail":
        im=Image.new("RGBA",(s,s),(255,255,255,255)); d=ImageDraw.Draw(im)
        d.line([(20,30),(48,52),(76,30)],fill=(234,67,53,255),width=10); d.line([(20,28),(20,72)],fill=(66,133,244,255),width=10); d.line([(76,28),(76,72)],fill=(52,168,83,255),width=10)
    elif shape=="dl":
        d.line([(48,22),(48,62)],fill=w,width=8); d.polygon([(32,50),(64,50),(48,68)],fill=w); d.line([(26,74),(70,74)],fill=w,width=8)
    elif shape=="phone":
        d.ellipse([22,22,74,74],outline=w,width=8)
    elif shape=="mci":
        d.ellipse([26,26,70,70],fill=w); d.ellipse([38,38,58,58],fill=c1)
    im.save(os.path.join(out,name+".png"))
app("com.spotify.music",(30,215,96),(30,215,96),"spotify")
app("org.telegram.messenger",(64,179,232),(34,139,211),"telegram")
app("com.instagram.android",(250,180,60),(200,40,150),"insta")
app("com.google.android.gm",(255,255,255),(255,255,255),"gmail")
app("com.android.providers.downloads",(80,130,250),(50,90,220),"dl")
app("com.android.dialer",(40,190,120),(20,150,100),"phone")
app("ir.mci.ecareapp",(0,160,220),(0,110,190),"mci")
# album art: dusk gradient, sun, city skyline
s=400; im=grad(s,s,(40,20,90),(240,110,80),False).convert("RGBA"); d=ImageDraw.Draw(im)
d.ellipse([130,150,270,290],fill=(255,190,120,255))
import random; random.seed(3)
x=0
while x<s:
    w=random.randint(24,60); hgt=random.randint(60,200); d.rectangle([x,s-hgt,x+w,s],fill=(20,12,40,255))
    for wy in range(s-hgt+10,s-10,18):
        for wx in range(x+6,x+w-6,12):
            if random.random()<.35: d.rectangle([wx,wy,wx+4,wy+7],fill=(255,210,130,255))
    x+=w+4
im.save(os.path.join(out,"art1.png"))
# picture: desert sunset
w,h=800,450; im=grad(w,h,(255,170,90),(120,60,140),False).convert("RGBA"); d=ImageDraw.Draw(im)
d.ellipse([340,170,460,290],fill=(255,230,170,255))
pts=[(0,h)]+[(x, 300+40*math.sin(x/90)+20*math.sin(x/37)) for x in range(0,w+10,10)]+[(w,h)]
d.polygon(pts,fill=(170,90,60,255))
pts=[(0,h)]+[(x, 360+30*math.sin(x/70+1)) for x in range(0,w+10,10)]+[(w,h)]
d.polygon(pts,fill=(110,55,45,255))
im.save(os.path.join(out,"pic1.png"))
print("ok")
