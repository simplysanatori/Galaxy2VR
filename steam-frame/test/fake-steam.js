// Stand-in for Steam's CEF port: a SharedJSContext that runs what steam-cef.py sends against a
// made-up appStore and SteamClient.Apps. RunGame starts the entry's program, TerminateApp ends it.
//   node fake-steam.js STATE.json PORTFILE
const http = require('http'), crypto = require('crypto'), vm = require('vm'), fs = require('fs');
const { spawn } = require('child_process');
const [stateFile, portFile] = process.argv.slice(2);
const load = () => JSON.parse(fs.readFileSync(stateFile));
const save = s => fs.writeFileSync(stateFile, JSON.stringify(s, null, 1));
const running = new Map();
const gameId = id => (BigInt(id) << 32n | 0x2000000n).toString();
const appOf = game => load().apps.find(a => gameId(a.appid) === game);
const unquote = s => s.replace(/^"|"$/g, '');
const edit = (id, f) => { const s = load(); const a = s.apps.find(x => x.appid === id); if (a) f(a); save(s); };
const Apps = {
  async AddShortcut(name, exe, dir) {
    const s = load(); const appid = s.next++;
    s.apps.push({ appid, display_name: 'launch', app_type: 1073741824, exe: `"${exe}"`, dir }); save(s); return appid;
  },
  SetShortcutName(id, name) { edit(id, a => a.display_name = name); },
  SetShortcutExe(id, exe) { edit(id, a => a.exe = exe); },
  SetShortcutStartDir(id, dir) { edit(id, a => a.dir = dir); },
  SetShortcutIcon(id, icon) { edit(id, a => a.icon = icon); },
  async SetCustomArtworkForApp(id, picture, type, kind) {
    const png = Buffer.from(picture, 'base64');
    edit(id, a => { a.art = a.art || {}; a.art[kind] = `${png.readUInt32BE(16)}x${png.readUInt32BE(20)}`; });
  },
  RemoveShortcut(id) { const s = load(); s.apps = s.apps.filter(a => a.appid !== id); save(s); },
  RegisterForAppDetails(id, cb) {
    const a = load().apps.find(x => x.appid === id);
    setTimeout(() => cb({ strShortcutExe: a && !load().mute ? a.exe : '' }), 5);
    return { unregister() {} };
  },
  RunGame(game) {
    const a = appOf(game);
    const child = spawn(unquote(a.exe), [], { detached: true, stdio: 'ignore', env: { ...process.env, SteamAppId: String(a.appid) } });
    running.set(game, child);
    child.on('exit', () => running.delete(game));
  },
  TerminateApp(game) { const c = running.get(game); if (c) process.kill(-c.pid, 'SIGTERM'); },
};
const context = vm.createContext({ SteamClient: { Apps }, appStore: { get allApps() { return load().apps; } }, setTimeout, BigInt, Promise });

const server = http.createServer((req, res) => {
  res.end(JSON.stringify([{ title: 'SharedJSContext', webSocketDebuggerUrl: `ws://127.0.0.1:${server.address().port}/page` }]));
});
server.on('upgrade', (req, sock) => {
  const accept = crypto.createHash('sha1').update(req.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
  sock.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  let buf = Buffer.alloc(0);
  sock.on('error', () => {});
  sock.on('data', async data => {
    buf = Buffer.concat([buf, data]);
    if (buf.length < 2) return;
    let n = buf[1] & 0x7f, at = 2;
    if (n === 126) { n = buf.readUInt16BE(2); at = 4; } else if (n === 127) { n = Number(buf.readBigUInt64BE(2)); at = 10; }
    if (buf.length < at + 4 + n) return;
    const mask = buf.subarray(at, at + 4), body = Buffer.from(buf.subarray(at + 4, at + 4 + n));
    body.forEach((_, i) => body[i] ^= mask[i % 4]);
    const msg = JSON.parse(body);
    let result;
    try { result = { result: { value: await vm.runInContext(msg.params.expression, context) } }; }
    catch (e) { result = { exceptionDetails: { exception: { description: String(e) } }, result: {} }; }
    const out = Buffer.from(JSON.stringify({ id: msg.id, result }));
    const head = out.length < 126 ? Buffer.from([0x81, out.length]) : Buffer.from([0x81, 126, out.length >> 8, out.length & 255]);
    sock.end(Buffer.concat([head, out]));
  });
});
server.listen(0, '127.0.0.1', () => fs.writeFileSync(portFile, String(server.address().port)));
