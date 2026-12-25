"""Sets a shortcut with Super in the preferences and uses it."""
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

def nav(p):
    f = [n for n in find(p, 'label', True) if n['e'][0] < 100][0]
    click(*at(f, pw()))
    time.sleep(0.6)
from PIL import Image, ImageChops as C

def short():
    nav('Shortcuts')
    w = pw()
    shot('s0')
    l = [n for n in find('Open a new session', 'label')][0]
    click(1194, 235)
    click(1194, 751)
    time.sleep(0.6)
    shot('capture')
    print('  ', [x['title'] for x in app()])
    MODE == 'wayland' and (key('enter'), time.sleep(0.6))
    key('super+t')
    time.sleep(0.8)
    shot('captured')
    v = gget(KB, 'app-new-session')
    print('   stored', v)
    b = [n['name'] for n in find(role='push button')]
    print('   buttons', [x for x in b if x][-6:])
    check('a shortcut with Super is accepted', v == "'<Super>t'", v)
    if 'Super' not in v:
        key('esc')
        time.sleep(0.4)
    js(J + ".filter(w=>(w.get_title()||'').startsWith('Tilix'))[0].activate(0);1")
    time.sleep(0.6)
    key('super+t')
    time.sleep(1.2)
    shot('superT')
    check('and it works in the window', bool([n for n in tree() if n['name'] == '2 / 2']))
run(short)
