import json,glob,re,sys,unicodedata,os
T=os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
def n(s): return re.sub(r'[^\w ]+',' ',unicodedata.normalize('NFC',s).lower()).split()
def al(r,h):
    # tra ve so loi theo tung tu dung (chen tinh cho tu truoc)
    R,H=len(r),len(h); D=[list(range(H+1))]
    for i in range(1,R+1):
        p=D[-1];c=[i]+[0]*H
        for j in range(1,H+1): c[j]=min(p[j-1]+(r[i-1]!=h[j-1]),p[j]+1,c[j-1]+1)
        D.append(c)
    e=[0]*R;o=[None]*R;i,j=R,H
    while i or j:
        if i and j and D[i][j]==D[i-1][j-1]+(r[i-1]!=h[j-1]): i-=1;j-=1;e[i]+=r[i]!=h[j];o[i]=j
        elif i and D[i][j]==D[i-1][j]+1: i-=1;e[i]+=1
        else: j-=1;e[max(0,i-1)]+=1
    return e,o
for m in ['whisper','tiny']:
    tot=[0,0];sach=[0,0];le=[];giay=dai=0;mat=0;sai=[]
    for f in sorted(glob.glob(f'{T}/dai/bai*.json')):
        b=os.path.basename(f)[:-5]; g=json.load(open(f)); k=json.load(open(f'{T}/kq/{m}-{b}.json'))
        r=[];own=[]
        for ci,c in enumerate(g['cau']):
            for w in n(c['raw']): r.append(w);own.append(ci)
        h=[w for _,x in k['tu'] for w in n(x)]
        e,o=al(r,h); giay+=k['giay'];dai+=g['dai'];E=[0]*len(g['cau']);N=[0]*len(E)
        for a,c in zip(e,own): E[c]+=a;N[c]+=1
        for ci,c in enumerate(g['cau']):
            tot[0]+=E[ci];tot[1]+=N[ci]
            if not re.search(r'\d',c['raw']): sach[0]+=E[ci];sach[1]+=N[ci]
            sai.append((E[ci]/N[ci],b,ci))
        if k['gio'] is None: mat+=len(E)
        else: le+=[t-c['at'] for t,c in zip(k['gio'],g['cau'])]
    a=sorted(map(abs,le)); q=lambda p:a[int(p*(len(a)-1))]
    print(f"{m}: sai tu {100*tot[0]/tot[1]:.1f}% ({tot[1]} tu); cau khong so {100*sach[0]/sach[1]:.1f}%; lech gio giua {q(.5):.2f}s, 90% {q(.9):.2f}s, max {a[-1]:.2f}s, >0,5s: {sum(x>.5 for x in a)}/{len(a)}, >1s: {sum(x>1 for x in a)}, lech tb {sum(le)/len(le):+.2f}; mat {mat}; {giay:.0f}s cho {dai:.0f}s = {dai/giay:.1f}x")
