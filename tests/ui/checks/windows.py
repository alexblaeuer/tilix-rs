"""Options for the state and style of windows."""
from harness import *
start()

def quit(p):
    p.terminate()
    wait(lambda: not app(), 4)
    time.sleep(0.3)

def states():
    p = launch('--maximize')
    w = main_win()
    check('--maximize', w['max'] == 3, w['max'])
    quit(p)
    p = launch('--full-screen')
    w = main_win()
    check('--full-screen', w['full'])
    quit(p)
    p = tilix('--minimize')
    time.sleep(3)
    w = app()
    check('--minimize', bool(w) and w[-1]['min'], [(x['min'], x['w']) for x in w])
    quit(p)
    gset(SET, 'window-save-state', 'true')
    p = launch()
    js("global.get_window_actors().map(a=>a.meta_window).filter(w=>(w.get_wm_class()||'').includes('ilix'))[0].maximize(3);1")
    time.sleep(0.8)
    key('ctrl+shift+q')
    wait(lambda: not app(), 5)
    print('   saved state', gget(SET, 'window-state'))
    p = launch()
    w = main_win()
    check('window-save-state reopens maximized', w['max'] == 3, w['max'])
    gset(SET, 'window-save-state', 'false')
    quit(p)

def styles():
    for s in ('normal', 'disable-csd', 'disable-csd-hide-toolbar', 'borderless'):
        p = launch('--window-style=' + s)
        w = main_win()
        shot('style-' + s)
        names = [n['name'] for n in find(role='push button')] + [n['name'] for n in find(role='toggle button')]
        print('   ', s, 'server decoration:', w['deco'], 'toolbar:', 'Create a new session' in names, 'close:', names.count('Close'), (w['w'], w['h']))
        check('typing in ' + s, sh('echo k') == 'k')
        quit(p)
run(states, styles)
