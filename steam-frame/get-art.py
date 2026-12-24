#!/usr/bin/env python3
"""Library pictures from SteamGridDB, downloaded by the player's own install and never shipped.
  get-art.py DIR    replaces DIR's portrait, wide and hero .png; one that can't be had stays as it is
The links need no key. If one is gone, the picture is looked up by its number with the key in
$SGDB_API_KEY or ~/.config/steamgriddb/api_key, if there is one. GQ_NO_SGDB=1 leaves them all.
Who made them: art/CREDITS.md."""
import hashlib, json, os, sys, urllib.request

CDN = os.environ.get('G2F_ART_CDN', 'https://cdn2.steamgriddb.com')
GAME = 1690  # Super Mario Galaxy 2
PICTURES = {  # name: kind, number, file, sha256
    'portrait': ('grid', 109071, '9338a2b3062b5a6d52a48206346efe2a.png',
                 'a8966aa1ce34c22427686fbe03f8264cf72809882efc72370e7051157e3f9007'),
    'wide': ('grid', 263986, '1449d19b24c7049b786c25298e1c3ebb.png',
             '7104b9dabc823158ffada36e9880ae2d0d3dced5b4dda49fd55d3f3d397b4924'),
    'hero': ('hero', 148799, 'c42443441c156569a17da99a99990e88.png',
             'b7980f97d62bd3ea0207c6033aff852c299b7d74bb63bb4c873a87333c103b43'),
}


def get(url, key=None):
    headers = {'User-Agent': 'library-art/1'}
    if key:
        headers['Authorization'] = 'Bearer ' + key
    with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=30) as r:
        return r.read(20 << 20)


def look_up(kind, number):
    key = os.environ.get('SGDB_API_KEY', '').strip()
    path = os.path.expanduser('~/.config/steamgriddb/api_key')
    if not key and os.path.exists(path):
        with open(path) as f:
            key = f.read().strip()
    if not key:
        raise RuntimeError('the link is gone')
    many = {'grid': 'grids', 'hero': 'heroes'}[kind]
    for a in json.loads(get(f'https://www.steamgriddb.com/api/v2/{many}/game/{GAME}', key)).get('data') or []:
        if a['id'] == number and a['url'].startswith('https://cdn2.steamgriddb.com/'):
            return get(a['url'])
    raise RuntimeError('SteamGridDB no longer has it')


def main(folder):
    if os.environ.get('GQ_NO_SGDB'):
        return
    for name, (kind, number, file, digest) in PICTURES.items():
        try:
            try:
                data = get(f'{CDN}/{kind}/{file}')
            except Exception:
                data = look_up(kind, number)
            if hashlib.sha256(data).hexdigest() != digest:
                raise RuntimeError('it is not the picture it was')
            path = os.path.join(folder, name + '.png')
            with open(path + '.new', 'wb') as f:
                f.write(data)
            os.replace(path + '.new', path)
            print(f'{name}: SteamGridDB {kind} {number}')
        except Exception as e:
            print(f'{name}: our own picture stays ({e})')


if __name__ == '__main__':
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
