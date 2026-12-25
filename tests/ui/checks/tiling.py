"""Splitting, dragging and detaching terminals."""
from harness import *
start()
launch('-w', '/usr')
w = main_win()

def terms():
    return [n for n in find(role='push button') if n['name'][:2] in ('1:', '2:', '3:', '4:', '5:')]

def lay():
    return [(n['name'][:1], n['e'][0], n['e'][1]) for n in terms()]

def shortcuts():
    key('ctrl+alt+d')
    time.sleep(1)
    check('Ctrl+Alt+D adds a terminal below', len(terms()) == 2, lay())
    print('   show-desktop binding here:', gget('org.gnome.desktop.wm.keybindings', 'show-desktop'))
    shot('split')
    time.sleep(0.2)
    key('ctrl+shift+w')
    time.sleep(0.8)
    check('closing one leaves one', len(terms()) == 1)

def dnd():
    key('ctrl+alt+r')
    time.sleep(1)
    a = lay()
    shot('look-light')
    typ('echo RIGHT\n')
    t = terms()
    src = at(t[1])
    drag((src[0] + 60, src[1]), (w['x'] + 200, w['y'] + 570), shot_at='hint')
    b = lay()
    shot('dropped')
    check('drag by title bar to the bottom of the other', len(b) == 2 and a != b and (b[0][1] == b[1][1]) and (b[0][2] != b[1][2]), (a, b))
    check('typing after drop', sh('echo k') == 'k')
    bot = max(terms(), key=lambda n: n['e'][1])
    s = (w['x'] + 300, w['y'] + bot['e'][1] + 100)
    drag(s, (w['x'] + 780, w['y'] + 150), mods=('alt',), shot_at='alt')
    c = lay()
    print('   window moved by Alt+drag:', main_win()['x'] != w['x'])
    check('Alt+drag moves the terminal to the right of the other', len(c) == 2 and c[0][1] != c[1][1], (b, c))
    shot('dropped2')

def detach():
    n0 = len(app())
    r = max(terms(), key=lambda n: n['e'][0])
    p = at(r)
    drag((p[0] + 60, p[1]), (80, 740), steps=20)
    time.sleep(1)
    shot('detached')
    ws = app()
    check('dropping a terminal on the desktop opens a window', len(ws) == n0 + 1, len(ws))
    if len(ws) > n0:
        check('detached window has the keyboard', sh('echo k') == 'k')
        key('ctrl+shift+q')
        time.sleep(0.8)
        shot('afterq')
        print('   windows after closing:', len(app()))

def esc():
    if MODE == 'x11':
        return
    if len(terms()) < 2:
        key('ctrl+alt+r')
        time.sleep(1)
    n = len(app())
    t = terms()
    a = at(t[0])
    a = (a[0] + 60, a[1])
    move(*a)
    btn(1)
    time.sleep(0.2)
    move(80, 740, 15, a)
    time.sleep(0.4)
    key('esc')
    time.sleep(0.6)
    btn(0)
    time.sleep(0.6)
    check('Esc cancels a drag without detaching', len(app()) == n, (n, len(app())))
run(shortcuts, dnd, detach, esc)
