"""A launch while the app runs, for each new-instance-mode."""
from harness import *
start()

def quit(p):
    p.terminate()
    wait(lambda: not app(), 4)
    time.sleep(0.3)

def second():
    # Without a token Wayland leaves open windows where they are, see activation.py.
    modes = ('new-window', 'new-session', 'split-right', 'split-down', 'focus-window')
    for m in modes if MODE == 'x11' else modes[:1]:
        gset(SET, 'new-instance-mode', m)
        p = launch()
        o = program('dragapp', 'label')
        f0 = [x['title'] for x in wins() if x['focus']]
        n = len(app())
        q = tilix()
        time.sleep(2)
        a = app()
        shot('second-' + m)
        t = len([x for x in find(role='push button') if x['name'][:2] in ('1:', '2:')])
        check(f'second launch {m} comes to the front', f0 == ['dragapp'] and any((x['focus'] for x in a)), (f0, 'windows', n, len(a), 'terminals', t))
        o.terminate()
        quit(p)
run(second)
