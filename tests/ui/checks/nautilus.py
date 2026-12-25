"""Drops a file from Nautilus."""
from harness import *
start()
launch('-w', '/usr')
P = prof()
w = main_win()
js("global.get_window_actors().map(a=>a.meta_window).filter(w=>(w.get_wm_class()||'').includes('ilix'))[0].move_frame(true,10,40);1")
time.sleep(0.5)

def nautilus():
    d = HOME + '/files'
    os.makedirs(d)
    open(d + '/my file.txt', 'w').write('x')
    spawn(['nautilus', '--new-window', d], 'naut.log')
    wait(lambda: [x for x in wins() if 'autilus' in (x['cls'] or '')], 10)
    time.sleep(4)
    n = [x for x in wins() if 'autilus' in (x['cls'] or '')][0]
    js("global.get_window_actors().map(a=>a.meta_window).filter(w=>(w.get_wm_class()||'').includes('autilus'))[0].move_frame(true,640,250);1")
    time.sleep(0.6)
    shot('naut')
    n = [x for x in wins() if 'autilus' in (x['cls'] or '')][0]
    print('  ', n['x'], n['y'], n['w'], n['h'])
    p = (n['x'] + 280, n['y'] + 125)
    click(200, 350)
    typ('clear; printf "%s|" ')
    # With 30 steps GNOME loses the drop on Wayland, also on a plain GTK window.
    drag(p, (200, 350), steps=20, shot_at='nautdrag')
    time.sleep(0.5)
    shot('nautdrop')
    time.sleep(1)
    click(200, 350)
    typ(f' > {S}/nd\n')
    time.sleep(0.5)
    r = open(S + '/nd').read()
    check('file dropped from Nautilus', r == d + '/my file.txt|', r)
run(nautilus)
