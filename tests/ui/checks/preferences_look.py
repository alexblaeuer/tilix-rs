"""Takes screenshots of the preferences for a person to look at."""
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

def look():
    js(J + ".filter(w=>!(w.get_title()||'').startsWith('Tilix'))[0].activate(0);1")
    for d in ('default', 'prefer-dark'):
        gset('org.gnome.desktop.interface', 'color-scheme', d)
        time.sleep(0.8)
        for p in ('Global', 'Appearance', 'Quake', 'Shortcuts', 'Default'):
            nav(p)
            shot(f'look-{d}-{p}')
run(look)
