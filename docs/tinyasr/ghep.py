# Ghep cac cau (moi cau mot nguoi doc) thanh bai doc ~5 phut, biet dung giay moi cau bat dau.
import csv,json,random,os,struct,wave,sys
import numpy as np
T=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
rows=[r for r in csv.reader(open(T+'/data/dev.tsv'),delimiter='\t',quoting=csv.QUOTE_NONE)]
seen={}
for r in rows: seen.setdefault(r[0],[]).append(r)
random.seed(7)
ids=list(seen); random.shuffle(ids)
print(len(ids),'cau khac nhau')
def rd(p):
    b=open(p,'rb').read(); i=12
    while i<len(b):
        k,n=b[i:i+4],struct.unpack('<I',b[i+4:i+8])[0]
        if k==b'data': return np.frombuffer(b[i+8:i+8+n],dtype='<f4').copy()
        i+=8+n+(n&1)
def onset(x):
    f=160; e=np.array([np.sqrt((x[i:i+f]**2).mean()) for i in range(0,len(x)-f,f)])
    lo=np.percentile(e,10); hi=np.percentile(e,95); t=lo+(hi-lo)*.12
    on=e>t
    a=next(i for i in range(len(on)-6) if on[i:i+6].sum()>=5); b=len(on)-next(i for i in range(len(on)-6) if on[::-1][i:i+6].sum()>=5)
    return a*f,min(len(x),b*f)
bai=[];cur=[];pos=0;out=[]
n=0
for i in ids:
    r=random.choice(seen[i]); x=rd(T+'/data/dev/'+r[1])
    a,b=onset(x); a2=max(0,a-800); b=min(len(x),b+1600); y=x[a2:b]
    y=y/max(1e-4,np.sqrt((y**2).mean()))*.07
    cur.append({'raw':r[2],'at':(pos+a-a2)/16000}); out.append(y); pos+=len(y)
    g=int(random.uniform(.25,.7)*16000); out.append(np.random.default_rng(n).normal(0,.0004,g).astype('f4')); pos+=g
    if pos>300*16000:
        pcm=np.clip(np.concatenate(out),-1,1); w=wave.open(f'{T}/dai/bai{n}.wav','wb'); w.setparams((1,2,16000,0,'NONE','')); w.writeframes((pcm*32767).astype('<i2').tobytes()); w.close()
        json.dump({'dai':pos/16000,'cau':cur},open(f'{T}/dai/bai{n}.json','w'),ensure_ascii=False); print(n,len(cur),round(pos/16000)); n+=1; cur=[];out=[];pos=0
        if n==5: break
