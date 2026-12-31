import json,re,statistics as st,sys
import matplotlib; matplotlib.use('Agg'); import matplotlib.pyplot as plt
sys.path.insert(0,'/tmp/w')
plt.rcParams.update({'font.family':'serif','font.serif':['Liberation Serif','Nimbus Roman','DejaVu Serif'],'font.size':8,'pdf.fonttype':42,'axes.spines.top':False,'axes.spines.right':False,'axes.edgecolor':'#8a8984','axes.linewidth':.6,'xtick.color':'#52514e','ytick.color':'#52514e'})
B,O='#257de0','#f47230'
d=json.load(open('/tmp/w/stats.json'))['A']; rl,lm=d['rl'],d['learned']
ok=[t for t in rl if rl[t]['g'] and lm[t]['g']]
f,a=plt.subplots(figsize=(3.3,2.35))
x=[rl[t]['apg'] for t in ok];y=[lm[t]['apg'] for t in ok]
a.plot([1,1000],[1,1000],color='#8a8984',lw=.8)
a.scatter(x,y,s=26,color=B,edgecolor='white',lw=.7,zorder=3)
a.set(xscale='log',yscale='log',xlim=(2.4,1100),ylim=(.9,60),xlabel='Actions per goal, RL alone',ylabel='Actions per goal,\nlearned model')
a.set_xticks([10,100,1000],['10','100','1,000']);a.set_yticks([1,10],['1','10'])
a.text(26,36,'equal',color='#52514e',ha='right',fontsize=7)
for t,n,dx,dy,h in(('sokoban','sokoban',-6,-2,'right'),('fifteen-puzzle','fifteen puzzle',5,-2,'left'),('eight-puzzle','eight puzzle',5,-3,'left')):
    a.annotate(n,(rl[t]['apg'],lm[t]['apg']),xytext=(dx,dy),textcoords='offset points',fontsize=7,color='#52514e',ha=h)
a.grid(color='#e6e5e0',lw=.4);a.set_axisbelow(True)
f.tight_layout(pad=.3);f.savefig('scatter.pdf')
def curves(file,start):
    on=False;o=[]
    for l in open('/home/user/soar-rust/tools/confidence/results/'+file):
        if l.startswith('## '): on=l.strip()=='## '+start
        m=on and re.match(r'seed \d+ goals by 10: \[(.*?)\]',l)
        if m:o.append([10*int(v) for v in m[1].split(',')])
    return o
f,a=plt.subplots(figsize=(3.3,1.95))
for s,c,n,mk,y in(('corrected',B,'validated in use','o',88),('main-before-the-correction',O,'compiled for good','s',38)):
    r=curves('compiled-2026-12-31.txt',s);assert len(r)==8
    m=[st.mean(c_) for c_ in zip(*r)];e=[st.stdev(c_)/8**.5 for c_ in zip(*r)]
    a.errorbar([10*i+5 for i in range(6)],m,e,color=c,lw=1.6,marker=mk,ms=5,mec='white',mew=.6,elinewidth=.8,capsize=2)
    a.text(59,y,n,color='#0b0b0b',fontsize=7.5,va='center');print(s,[round(v) for v in m],[round(v) for v in e])
a.set(xlim=(0,83),ylim=(0,105),xlabel='Episodes',ylabel='Goals reached (%)');a.set_xticks(range(0,61,10));a.set_yticks([0,50,100])
a.grid(axis='y',color='#e6e5e0',lw=.4);a.set_axisbelow(True)
f.tight_layout(pad=.3);f.savefig('validate.pdf')
