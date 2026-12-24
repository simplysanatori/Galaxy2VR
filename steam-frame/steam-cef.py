#!/usr/bin/env python3
"""Steam's non-Steam entries over the CEF remote debugging port (from GalaxyFrame).
  steam-cef.py ping                 exit 0 if Steam answers
  steam-cef.py ours EXE [ID NAME]   app ids of the entries that run EXE, one per line.
                                    ID is a remembered id, looked at first; if Steam says
                                    nothing about its program, its NAME decides
  steam-cef.py named NAME           app ids of the non-Steam entries called NAME
  steam-cef.py exists ID            yes or no
  steam-cef.py add NAME EXE DIR     prints the new entry's app id
  steam-cef.py set ID EXE DIR
  steam-cef.py art ID DIR           the library pictures: DIR's portrait, hero, logo, wide and icon .png
  steam-cef.py remove ID
  steam-cef.py run ID / stop ID     start or stop it as Steam's buttons do
G2F_CEF=host:port names another endpoint (the tests' stand-in)."""
import json, os, socket, struct, sys, base64, urllib.request

def ws_connect(url):
    # ws://host:port/path
    rest = url[len('ws://'):]
    hostport, path = rest.split('/', 1)
    host, port = hostport.split(':')
    s = socket.create_connection((host, int(port)), timeout=30)
    key = base64.b64encode(os.urandom(16)).decode()
    req = (f"GET /{path} HTTP/1.1\r\nHost: {hostport}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
           f"Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n")
    s.sendall(req.encode())
    buf = b''
    while b'\r\n\r\n' not in buf:
        chunk = s.recv(4096)
        if not chunk: raise RuntimeError('handshake failed')
        buf += chunk
    if b' 101 ' not in buf.split(b'\r\n')[0]:
        raise RuntimeError('handshake rejected: ' + buf.decode(errors='replace'))
    return s

def ws_send(s, text):
    data = text.encode()
    hdr = bytearray([0x81])
    n = len(data)
    if n < 126: hdr.append(0x80 | n)
    elif n < 65536: hdr.append(0x80 | 126); hdr += struct.pack('>H', n)
    else: hdr.append(0x80 | 127); hdr += struct.pack('>Q', n)
    mask = os.urandom(4)
    hdr += mask
    s.sendall(bytes(hdr) + bytes(b ^ mask[i % 4] for i, b in enumerate(data)))

def recv_exact(s, n):
    buf = b''
    while len(buf) < n:
        chunk = s.recv(n - len(buf))
        if not chunk: raise RuntimeError('connection closed')
        buf += chunk
    return buf

def ws_recv(s):
    while True:
        b1, b2 = recv_exact(s, 2)
        op = b1 & 0x0f
        n = b2 & 0x7f
        if n == 126: n = struct.unpack('>H', recv_exact(s, 2))[0]
        elif n == 127: n = struct.unpack('>Q', recv_exact(s, 8))[0]
        if b2 & 0x80: mask = recv_exact(s, 4)
        else: mask = None
        payload = recv_exact(s, n)
        if mask: payload = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        if op == 1: return payload.decode()
        if op == 8: raise RuntimeError('closed')
        # ignore ping/pong/binary

CEF = os.environ.get('G2F_CEF', '127.0.0.1:8080')

def evaluate(expr, title='SharedJSContext'):
    pages = json.load(urllib.request.urlopen(f'http://{CEF}/json', timeout=5))
    page = next(p for p in pages if p.get('title') == title)
    s = ws_connect(page['webSocketDebuggerUrl'])
    ws_send(s, json.dumps({'id': 1, 'method': 'Runtime.evaluate',
                           'params': {'expression': expr, 'awaitPromise': True, 'returnByValue': True}}))
    while True:
        msg = json.loads(ws_recv(s))
        if msg.get('id') == 1:
            s.close()
            if 'error' in msg: raise RuntimeError(msg['error'])
            r = msg['result']
            if 'exceptionDetails' in r:
                raise RuntimeError(json.dumps(r['exceptionDetails'].get('exception', r['exceptionDetails']))[:2000])
            return r['result'].get('value')


NON_STEAM = 1073741824
# (appStore lists every entry; an entry's program is in its details.)
LIST = f'(appStore.allApps || []).filter(a => a.app_type === {NON_STEAM})'
EXE_OF = """(id) => new Promise(done => { let h, over = false;
  const end = v => { if (over) return; over = true; done(v); setTimeout(() => h && h.unregister(), 0); };
  h = SteamClient.Apps.RegisterForAppDetails(id, d => end((d && d.strShortcutExe) || ''));
  setTimeout(() => end(null), 5000); })"""


def js(value):
    return json.dumps(value)


def game_id(app):
    return f'(BigInt({int(app)}) << 32n | 0x2000000n).toString()'


def listed():
    return evaluate(f'{LIST}.map(a => [a.appid, a.display_name])')


def exe_of(app):
    """The entry's program, or '' if Steam says nothing about it."""
    exe = evaluate(f'({EXE_OF})({int(app)})')
    return (exe or '').strip().strip('"')


def main(argv):
    cmd, args = argv[0], argv[1:]
    if cmd == 'ping':
        evaluate('1')
    elif cmd == 'ours':
        # By the program it runs, never by name alone: another app's entry is never ours.
        first = int(args[1]) if len(args) > 1 else 0
        name = args[2] if len(args) > 2 else None
        for app, called in sorted(listed(), key=lambda a: a[0] != first):
            exe = exe_of(app)
            if exe == args[0]:
                print(app)
            elif not exe and app == first and called == name:
                print(f'steam-cef: no details for app {app}; taken as ours by its id and name', file=sys.stderr)
                print(app)
    elif cmd == 'named':
        for app, name in listed():
            if name == args[0]:
                print(app)
    elif cmd == 'exists':
        print('yes' if any(app == int(args[0]) for app, _ in listed()) else 'no')
    elif cmd == 'add':
        name, exe, folder = args
        print(evaluate(f'(async () => {{ const id = await SteamClient.Apps.AddShortcut({js(name)}, {js(exe)}, {js(folder)}, ""); '
                       f'SteamClient.Apps.SetShortcutName(id, {js(name)}); return id; }})()'))
    elif cmd == 'set':
        app, exe, folder = int(args[0]), args[1], args[2]
        evaluate(f'(() => {{ SteamClient.Apps.SetShortcutExe({app}, {js(chr(34) + exe + chr(34))}); '
                 f'SteamClient.Apps.SetShortcutStartDir({app}, {js(chr(34) + folder + chr(34))}); return 1; }})()')
    elif cmd == 'art':
        app, folder = int(args[0]), os.path.abspath(args[1])
        for kind, name in enumerate(('portrait', 'hero', 'logo', 'wide')):  # Steam's own numbers for them
            with open(os.path.join(folder, name + '.png'), 'rb') as f:
                picture = base64.b64encode(f.read()).decode()
            evaluate(f'(async () => {{ await SteamClient.Apps.SetCustomArtworkForApp({app}, {js(picture)}, "png", {kind}); return 1; }})()')
        evaluate(f'(() => {{ SteamClient.Apps.SetShortcutIcon({app}, {js(os.path.join(folder, "icon.png"))}); return 1; }})()')
    elif cmd == 'remove':
        evaluate(f'(() => {{ SteamClient.Apps.RemoveShortcut({int(args[0])}); return 1; }})()')
    elif cmd == 'run':
        evaluate(f'(() => {{ SteamClient.Apps.RunGame({game_id(args[0])}, "", -1, 100); return 1; }})()')
    elif cmd == 'stop':
        evaluate(f'(() => {{ SteamClient.Apps.TerminateApp({game_id(args[0])}, false); return 1; }})()')
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == '__main__':
    try:
        sys.exit(main(sys.argv[1:] or ['help']))
    except Exception as e:  # one line for the calling script's log
        print(f'steam-cef: {e}', file=sys.stderr)
        sys.exit(1)
