"""Notifications of finished commands and after silence."""
from harness import *

def pre():
    d = HOME + '/.local/share/applications'
    os.makedirs(d, exist_ok=True)
    t = open(f'{REPO}/data/{ID}.desktop').read()
    import re
    open(f'{d}/{ID}.desktop', 'w').write(re.sub('(?m)^Exec=tilix-rs', f'Exec={BIN}', t))
start(pre=pre)
launch('-w', '/usr')
P = prof()
w = main_win()
NOTE = 'Main.messageTray.getSources().flatMap(s=>s.notifications.map(n=>[s.title,n.title,n.body||n.bannerBodyText]))'

def other():
    return program('dragapp', 'label')

def clear():
    js('Main.messageTray.getSources().forEach(s=>s.notifications.slice().forEach(n=>n.destroy()));1')

def done():
    clear()
    key('ctrl+alt+r')
    time.sleep(0.8)
    typ('sleep 4\n')
    key('alt+left')
    time.sleep(0.3)
    o = other()
    time.sleep(4 if MODE == 'wayland' else 2.2)
    n = js(NOTE)
    shot('note')
    check('notification when a command completes', any(('sleep 4' in str(x) for x in n)), n)
    banner()
    time.sleep(1)
    shot('clicked')
    f = [n['name'] for n in tree() if n['focus']]
    check('clicking it raises the window', main_win()['focus'])
    typ('tty\n')
    r = sh('echo $COLUMNS $PWD; true')
    x = [n for n in tree() if n['focus']]
    check('and focuses the right terminal', x and x[0]['e'][0] > 300, (x and x[0]['e'], r))
    o.terminate()
    key('ctrl+shift+w')
    time.sleep(0.6)

def silence():
    clear()
    gset(P, 'notify-silence-threshold', '2')
    t = [n for n in find(role='toggle button') if n['name'].startswith('1:')][0]
    click(*at(t))
    time.sleep(0.3)
    shot('titlemenu')
    c = at(t)
    click(c[0] + 5, c[1] + 106)
    time.sleep(0.6)
    shot('silence')
    typ('sleep 6; echo LOUD; sleep 30\n')
    o = other()
    time.sleep(6.5)
    n = js(NOTE)
    check('Monitor Silence from the title menu', any(('LOUD' in str(x) for x in n)), n)
    o.terminate()
    time.sleep(0.4)
    key('ctrl+c')

def banner():
    r = js('(()=>{let b=Main.messageTray._banner;if(!b)return null;let [x,y]=b.get_transformed_position();return [x,y,b.width,b.height]})()')
    print('   banner', r)
    click(r[0] + r[2] / 2, r[1] + r[3] - 20)
run(done, silence)
