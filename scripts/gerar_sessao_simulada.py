# Gera uma sessão simulada (.dai) com 4 voltas, curvas e posição do carro e o botão do volante
# (segurar na volta 2, toque na volta 3), para ver o ecrã ao vivo.
import struct, math
LEN=4000.0; VMAX=300/3.6
TRACK=[(700,90,2,40),(1800,160,4,40),(3000,120,3,40)]
def hdr(i): return struct.pack('<HBBBBBQfIIBB',2026,25,1,20,1,i,42,0.0,0,0,0,255)
def session():
    b=bytearray(hdr(1)); b+=bytes(926-len(b)); b[29]=0; b[30]=31; b[33:35]=struct.pack('<H',int(LEN)); return bytes(b)
def tele(v,thr,brk,g,st):
    b=bytearray(hdr(6)); b+=struct.pack('<Hfffbb',int(v),thr,st,brk,0,g); b+=bytes(1448-len(b)); return bytes(b)
def pos(d):
    # Traçado fechado com LEN metros: oval deformado, só para o mapa ter forma.
    a=2*math.pi*d/LEN
    r=600+120*math.cos(3*a)
    return r*math.cos(a), r*0.6*math.sin(a)
def motion(d):
    # Pacote 0 (2026): 24 carros × 54 bytes; só o carro do jogador (índice 0) tem posição.
    x,z=pos(d)
    b=bytearray(hdr(0)); b+=struct.pack('<6f9h3f',x,0.0,z,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0); b+=bytes(1325-len(b)); return bytes(b)
def butn(status):
    # Evento BUTN (pacote 3, 45 bytes): botões carregados. UDP Action 1 = 0x00100000.
    b=bytearray(hdr(3)); b+=b'BUTN'+struct.pack('<I',status); b+=bytes(45-len(b)); return bytes(b)
def lapd(n,d,t,last):
    b=bytearray(hdr(2)); b+=struct.pack('<II',last,t)+bytes(12)+struct.pack('<f',d)+bytes(8)+bytes([1,n])+bytes(3)+bytes([0])+bytes(6)+bytes([4]); b+=bytes(1399-len(b)); return bytes(b)
def speed(c,d):
    v=VMAX; br=False
    for apex,vmin,g,dec in c:
        vm=vmin/3.6
        lim=math.sqrt(vm*vm+2*dec*(apex-d)) if d<=apex else math.sqrt(vm*vm+2*9*(d-apex))
        if lim<v: v=lim; br=d<=apex
    return v,br
out=bytearray(b'DAIREC'+struct.pack('<HQ',1,0))
def rec(us,data):
    out.extend(struct.pack('<QH',us,len(data))+data)
now=0.0; rec(0,session()); last=0
laps=[TRACK,[(700,90,2,22),(1800,160,4,40),(3000,120,3,40)],[(700,90,2,40),(1800,140,4,40),(3000,120,3,40)],TRACK]
for n,c in enumerate(laps,1):
    d=0.0;t=0.0
    while d<LEN:
        v,br=speed(c,d); near=[x for x in c if abs(d-x[0])<40]
        g=near[0][2] if near else 8
        us=int((now+t)*1e6)
        rec(us,tele(v*3.6,0.0 if br else (0.5 if near else 1.0),1.0 if br else 0.0,g,0.4 if near else 0.0))
        # Volta 2: o piloto segura o botão (UDP Action 1) dos 500 aos 1000 m; volta 3: um toque.
        if n==2 and abs(d-500)<v/120: rec(us,butn(0x00100000))
        if n==2 and abs(d-1000)<v/120: rec(us,butn(0))
        if n==3 and abs(d-2500)<v/120: rec(us,butn(0x00100000)); rec(us+150000,butn(0))
        rec(us,motion(d))
        rec(us,lapd(n,d,int(t*1000),last))
        if int(t*60)%120==0: rec(us,session())
        d+=v/60;t+=1/60
    now+=t; last=int(t*1000)+n
open('sim.dai','wb').write(out); print(len(out))
