"""Record and replay percepts (`save percepts`, `load percepts`): a driver for
tools/py/perceptcmp.py. KERNEL=soar|rust as kernelsel.py.

  percepts.py record FILE SEED [flush]   the grid world (gridworld.py's agent) with a small world
                                 of its own: elements made, updated and removed, structures,
                                 a string with spaces, floats, a status on the output link
  percepts.py replay FILE        the same agent with no world, its input from FILE
Prints the trace (level 3), then the input link."""
import os, random, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kernelsel
from kernelsel import sml

mode, path = sys.argv[1], sys.argv[2]
k = kernelsel.kernel()
agent = k.CreateAgent('eater')
log = []
agent.RegisterForPrintEvent(sml.smlEVENT_PRINT, lambda i, u, a, m: log.append(m), None)


def do(line):
    r = agent.ExecuteCommandLine(line)
    # (the seed is the one part that differs between the file's writers)
    log.append('> %s\n%s\n' % (line.replace(path, 'FILE'), r.rstrip()))


here = os.path.dirname(os.path.abspath(__file__))
if not agent.LoadProductions(os.path.join(here, 'gridworld', 'eater.soar')):
    print('load failed'); sys.exit(1)
agent.ExecuteCommandLine('watch 3')
STEPS = 12
if mode == 'record':
    do('srand %s' % sys.argv[3])
    do('save percepts')
    do('save percepts --close')
    do('save percepts --open %s%s' % (path, ' --flush' if len(sys.argv) > 4 else ''))
    do('save percepts --open %s' % path)
    do('save percepts')
    do('load percepts --open %s' % path)
    R = random.Random(int(sys.argv[3]))
    il = agent.GetInputLink()
    eater = agent.CreateIdWME(il, 'eater')
    x = agent.CreateIntWME(eater, 'x', 1)
    agent.CreateFloatWME(eater, 'speed', 0.1)
    agent.CreateFloatWME(eater, 'size', 123456.75)
    name = agent.CreateStringWME(eater, 'full name', 'a small  eater')
    step = agent.CreateIntWME(il, 'step', 0)
    sensor = [None]

    def sense():
        if sensor[0]:
            agent.DestroyWME(sensor[0])
        sensor[0] = agent.CreateIdWME(il, 'sensor')
        for d in ('east', 'north', 'south', 'west'):
            c = agent.CreateIdWME(sensor[0], d)
            agent.CreateStringWME(c, 'content', R.choice(['wall', 'empty', 'normalfood', 'bonusfood']))

    def update(event, data, kernel, flags):
        n = agent.GetNumberCommands()
        for i in range(n):
            agent.GetCommand(i).AddStatusComplete()
        if n:
            agent.Update(x, x.GetValue() + 1)
            sense()
        agent.Update(step, step.GetValue() + 1)
        if step.GetValue() == 5:
            agent.DestroyWME(name)
        agent.Commit()

    sense()
    agent.Commit()
    k.RegisterForUpdateEvent(sml.smlEVENT_AFTER_ALL_OUTPUT_PHASES, update, None)
    log.append('=====\n')
    agent.RunSelf(STEPS)
    log.append('=====\n')
    do('print --depth 3 i2')
    do('save percepts --close')
    do('save percepts')
else:
    do('load percepts')
    do('load percepts --close')
    do('load percepts --open /no/such/file')
    do('load percepts --open %s' % path)
    do('load percepts --open %s' % path)
    do('load percepts')
    log.append('=====\n')
    agent.RunSelf(STEPS)
    log.append('=====\n')
    do('print --depth 3 i2')
    agent.RunSelf(2)
    do('init-soar')
    do('load percepts')
sys.stdout.write('\n=== LOG\n' + ''.join(log))
kernelsel.finish(k, agent)
