"""The question, the notification and the preferences of the update check, with a server of our own."""
import http.server
import threading

from harness import *

answer = {'status': 200, 'version': 'v99.1.0'}
requests = []


class Server(http.server.BaseHTTPRequestHandler):

    def do_GET(self):
        requests.append(dict(self.headers))
        body = json.dumps({'tag_name': answer['version']}).encode()
        self.send_response(answer['status'])
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *a):
        pass


server = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Server)
threading.Thread(target=server.serve_forever, daemon=True).start()
os.environ['TILIX_RS_UPDATE_URL'] = f'http://127.0.0.1:{server.server_port}/latest'
OPENED = S + '/opened'
NOTES = 'Main.messageTray.getSources().flatMap(s=>s.notifications.map(n=>n.title))'


def pre():
    gset(SET, 'update-check-offered', 'false')
    d = HOME + '/.local/share/applications'
    os.makedirs(d, exist_ok=True)
    import re
    t = open(f'{REPO}/data/{ID}.desktop').read()
    open(f'{d}/{ID}.desktop', 'w').write(re.sub('(?m)^Exec=tilix-rs', f'Exec={BIN}', t))
    open(S + '/browser', 'w').write(f'#!/bin/sh\necho "$1" >{OPENED}\n')
    os.chmod(S + '/browser', 0o755)
    open(d + '/browser.desktop', 'w').write(f'[Desktop Entry]\nType=Application\nName=Browser\nExec={S}/browser %u\nMimeType=x-scheme-handler/https;\n')
    open(d + '/mimeapps.list', 'w').write('[Default Applications]\nx-scheme-handler/https=browser.desktop\n')


def quit_app(p):
    p.terminate()
    wait(lambda: not app())


def question():
    p = launch('-w', '/usr')
    time.sleep(5)
    check('the first start asks', bool(find('Look for new versions?')))
    shot('question')
    check('nothing is sent before the answer', not requests, requests)
    key('esc')
    time.sleep(0.6)
    check('no is saved', (gget(SET, 'update-check'), gget(SET, 'update-check-offered')) == ('false', 'true'))
    quit_app(p)
    p = launch('-w', '/usr')
    time.sleep(6)
    check('asks only once', not find('Look for new versions?'))
    check('nothing is sent after a no', not requests, requests)
    quit_app(p)


def notification():
    gset(SET, 'update-check-offered', 'false')
    p = launch('-w', '/usr')
    key('enter')
    check('yes looks right away', bool(wait(lambda: requests, 4)))
    check('yes is saved', gget(SET, 'update-check') == 'true')
    sent = requests[0] if requests else {}
    check('the request does not tell the version', sent.get('User-Agent') == 'tilix-rs', sent)
    note = 'Tilix-rs 99.1.0 is available'
    check('notifies', bool(wait(lambda: note in js(NOTES), 4)), js(NOTES))
    time.sleep(0.6)
    shot('notification')
    js("(()=>{let n=Main.messageTray.getSources().flatMap(s=>s.notifications).find(n=>n.title.includes('available'));n.actions[0].activate();return 1})()")
    opened = wait(lambda: os.path.exists(OPENED) and open(OPENED).read().strip(), 5)
    check('the button opens the download page', opened == 'https://github.com/alexblaeuer/tilix-rs/releases/latest', opened)
    quit_app(p)
    count = len(requests)
    p = launch('-w', '/usr')
    time.sleep(6)
    check('looks only once a day', len(requests) == count)
    quit_app(p)
    notes_clear()
    gset(SET, 'update-last-check', '1')
    launch('-w', '/usr')
    check('looks again after a day', bool(wait(lambda: len(requests) > count, 8)))
    time.sleep(1)
    check('announces a version only once', note not in js(NOTES), js(NOTES))


def preferences():
    tilix('--preferences')
    time.sleep(2)
    w = [w for w in app() if w['title'].startswith('Pref')][0]
    move(w['x'] + 600, w['y'] + 400)
    scroll(30)
    time.sleep(0.5)
    for status, version, text in ((200, 'v99.1.0', 'Version 99.1.0 is available'), (200, 'v0.0.1', 'You have the latest version'),
                                  (404, '', 'You have the latest version'), (500, '', 'Could not reach GitHub')):
        answer.update(status=status, version=version)
        press('Check Now', 'push button', w)
        check(f'Check Now with {status} {version}', bool(wait(lambda: find(text), 4)))
        link = bool(find('Open Download Page'))
        check('  link only if there is a new one', link == ('is available' in text))
        shot(f'preferences-{status}-{version}')


start(pre=pre)
run(question, notification, preferences)
