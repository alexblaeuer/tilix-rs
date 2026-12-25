"""The sidebar, fullscreen and resizing."""
from harness import *
start()
launch('-w', '/usr')
w = main_win()

def sidebar():
    if len(app()) > 1:
        raise RuntimeError('extra window')
    click(*cell(20, 10))
    key('ctrl+shift+t')
    time.sleep(1.2)
    if find('Session', 'frame'):
        print('dialog')
    key('f12')
    time.sleep(0.8)
    shot('sidebar')
    rows = find(role='list item')
    print('   rows', [(r['name'], r['e']) for r in rows])
    key('esc')
    time.sleep(0.5)
    check('focus after closing the sidebar', sh('echo k') == 'k')
    key('f12')
    time.sleep(0.8)
    rows = find(role='list item')
    n0 = len(app())
    p = at(rows[-1])
    drag(p, (1180, 720), steps=20, shot_at='rowdrag')
    time.sleep(1)
    shot('rowdetached')
    check('dropping a sidebar row on the desktop opens a window', len(app()) == n0 + 1, len(app()))

def full():
    key('f11')
    time.sleep(0.8)
    a = main_win()
    shot('full')
    r = sh('echo k')
    key('f11')
    time.sleep(0.8)
    b = main_win()
    check('F11 and back', a['full'] and a['w'] == 1280 and (r == 'k') and (not b['full']) and (b['w'] < 1280), (a['w'], a['h'], b['w'], b['h']))

def resize():
    c = main_win()
    drag((c['x'] + c['w'] + 2, c['y'] + c['h'] + 2), (c['x'] + c['w'] - 150, c['y'] + c['h'] - 120))
    d = main_win()
    check('resizing with the mouse', d['w'] < c['w'] - 80 and d['h'] < c['h'] - 60, (c['w'], c['h'], d['w'], d['h']))
run(sidebar, full, resize)
