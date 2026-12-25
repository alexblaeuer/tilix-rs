"""Dialogs, and detaching a tab."""
from harness import *
start()
launch('-w', '/usr')
w = main_win()

def tab():
    while len(app()) > 1:
        key('ctrl+shift+q')
        time.sleep(0.8)
    gset(SET, 'use-tabs', 'true')
    time.sleep(0.6)
    click(*cell(20, 10))
    if len(find(role='page tab')) < 2:
        key('ctrl+shift+t')
        time.sleep(1)
    shot('tabs')
    t = find(role='page tab')
    print('   tabs', [(x['name'], x['e']) for x in t])
    program('dragapp', 'label')
    js("global.get_window_actors().map(a=>a.meta_window).filter(w=>w.get_title()=='dragapp')[0].move_frame(true,1050,450);1")
    time.sleep(0.4)
    n0 = len(app())
    drag(at(t[-1]), (1180, 650), steps=20)
    time.sleep(1)
    shot('tabdetached')
    check("dropping a tab on another program's window opens a window", len(app()) == n0 + 1, (n0, len(app())))
    while len(app()) > 1:
        key('ctrl+shift+q')
        time.sleep(0.8)
    gset(SET, 'use-tabs', 'false')

def dialog():
    shot('x')
    print('  windows', [(a['title'], a['focus']) for a in app()])
    js(f'global.get_window_actors().map(a=>a.meta_window).filter(w=>w.get_wm_class()&&w.get_wm_class().includes("ilix"))[0].activate(0);1')
    time.sleep(0.5)
    typ('sleep 100\n')
    time.sleep(0.6)
    key('ctrl+shift+w')
    time.sleep(1)
    shot('prompt')
    print('  dialogs', [a['title'] for a in app()])
    key('esc')
    time.sleep(0.6)
    key('ctrl+c')
    check('focus after closing a dialog', sh('echo k') == 'k')
run(dialog, tab)
