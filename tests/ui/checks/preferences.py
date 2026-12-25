"""Changes in the preferences show in an open terminal."""
from harness import *
start(monitors=('1920x1080',))
launch('-w', '/usr')
P = prof()
typ('ls --color=always /\n')
gset(KB, 'app-preferences', '<Ctrl>comma')
time.sleep(0.4)
key('ctrl+,')
time.sleep(1.5)
J = 'global.get_window_actors().map(a=>a.meta_window).filter(w=>w.get_window_type()==0||w.get_window_type()==3)'
js(J + ".forEach(w=>{let p=!(w.get_title()||'').startsWith('Tilix');w.move_frame(true,p?900:20,p?60:60)});1")
time.sleep(0.6)

def pw():
    return [x for x in app() if x['title'][:4] in ('Pref', 'Prof')][0]

def tw():
    return [x for x in app() if x['title'][:5] == 'Tilix'][0]

def nav(p):
    f = [n for n in find(p, 'label', True) if n['e'][0] < 100][0]
    click(*at(f, pw()))
    time.sleep(0.6)

def lab(p, **k):
    f = find(p, **k)
    click(*at(f[-1], pw()))
    time.sleep(0.5)
from PIL import Image, ImageChops as C

def diff(a, b, top=48):
    w = tw()
    x = (w['x'], w['y'] + top, w['x'] + w['w'], w['y'] + w['h'])
    return C.difference(Image.open(f'{S}/{a}.png').convert('RGB').crop(x), Image.open(f'{S}/{b}.png').convert('RGB').crop(x)).getbbox()

def live():
    nav('Default')
    shot('a')
    w = pw()
    click(w['x'] + 600, w['y'] + 157)
    key('ctrl+a')
    typ('XX ${id}')
    time.sleep(0.7)
    shot('b')
    check('terminal title changes while typing', gget(P, 'terminal-title') == "'XX ${id}'" and bool(find('XX 1', 'label')), gget(P, 'terminal-title'))
    c = find('Cursor', 'toggle button', True)[0]
    click(*at(c, pw()))
    time.sleep(0.4)
    key('down')
    key('enter')
    time.sleep(0.6)
    shot('c')
    check('cursor shape changes', gget(P, 'cursor-shape') != "'block'" and diff('b', 'c') is not None, (gget(P, 'cursor-shape'), diff('b', 'c')))
    s0 = (tw()['w'], tw()['h'])
    gset(P, 'font', 'Monospace 18')
    time.sleep(0.3)
    f = [n for n in tree() if n['show'] and n['role'] == 'check box' and (380 < n['e'][0] < 440) and (370 < n['e'][1] < 420)]
    print('   font box', [(n['name'], n['e']) for n in f])
    click(*at(f[0], w))
    time.sleep(0.8)
    shot('d')
    check('custom font shows at once', gget(P, 'use-system-font') == 'false' and diff('c', 'd') is not None, (gget(P, 'use-system-font'), diff('c', 'd'), s0, (tw()['w'], tw()['h'])))
    lab('Color', role='page tab')
    lab('Use theme colors', role='check box')
    shot('e')
    t = tw()
    check('colors change', px('e', t['x'] + 700, t['y'] + 500) == (0, 0, 0), px('e', t['x'] + 700, t['y'] + 500))
    c = [n for n in find('Custom', 'toggle button')][0]
    click(*at(c, pw()))
    time.sleep(0.6)
    shot('schemes')
    key('home')
    key('down')
    key('down')
    key('enter')
    time.sleep(0.7)
    shot('f')
    check('choosing a color scheme recolors', diff('e', 'f') is not None, (gget(P, 'background-color'), px('f', t['x'] + 700, t['y'] + 500)))
run(live)
