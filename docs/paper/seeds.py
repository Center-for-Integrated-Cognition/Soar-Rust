import re,statistics as st,math
R='/home/user/soar-rust/tools/confidence/results/'
def s(f,start,n=None):
    on=False;o=[]
    for l in open(R+f):
        if l.startswith('## '): on=l.startswith('## '+start)
        m=on and re.match(r'seed (\d+) goals by 10: \[(.*?)\] moves (\d+) dec (\d+) wrong (\d+) none (\d+)',l)
        if m: o.append((sum(map(int,m[2].split(',')))/60*100,int(m[3]),int(m[4])/1000,int(m[5]),int(m[6])))
    return o[-n:] if n else o
def p(name,x):
    print(name,len(x),*['%s %.1f (%.1f) med %.0f'%(k,st.mean(c),st.stdev(c)/math.sqrt(len(c)),st.median(c)) for k,c in zip(('goal%','moves','kdec','wrong','none'),zip(*x))])
i='imagined-relations-2026-12-31.txt';c='compiled-2026-12-31.txt';q='places-2026-12-31.txt'
wb=s(i,'together.py Workroom, seeds 1 to 8, after')+s(i,'together.py Workroom, seeds 9 to 16, after'); wa=s(q,'Workroom, with the two')
p('work before',wb);p('work after',wa)
bb=s(c,'main-before');ba=s(c,'corrected',None)[:8];p('blocks before',bb);p('6conf',s(c,'6-conf'));p('12conf',s(c,'12-conf'));p('blocks corrected',ba);p('blocks final',s(q,'Blocks world, with the'));p('maze final',s(q,'Maze, with the'))
for a,b in((wa,wb),(s(q,'Blocks world, with the'),bb),(ba,bb)):
    for k in(0,1):
        d=[x[k]-y[k] for x,y in zip(a,b)];print(k,'%.1f (%.1f)'%(st.mean(d),st.stdev(d)/len(d)**.5))
print('work last 30 ep, circle seeds',[x[:2] for x in wa])
