"""Sends description.bbcode and summary.txt to Stroma's Nexus Mods page (v3 API: PATCH /mods/{id}).

Signs in with the API key Stroma keeps in Windows Credential Manager ("Nexus Mods.Stroma"); the key is never printed.
"""

import ctypes
import ctypes.wintypes as w
import json
import pathlib
import sys
import urllib.error
import urllib.request

API = 'https://api.nexusmods.com/v3'
GAME, PAGE = 'site', '2794'  # nexusmods.com/games/site/mods/2794
HERE = pathlib.Path(__file__).parent


class Credential(ctypes.Structure):
    _fields_ = [('Flags', w.DWORD), ('Type', w.DWORD), ('TargetName', w.LPWSTR), ('Comment', w.LPWSTR),
                ('LastWritten', w.FILETIME), ('CredentialBlobSize', w.DWORD),
                ('CredentialBlob', ctypes.POINTER(ctypes.c_ubyte)), ('Persist', w.DWORD),
                ('AttributeCount', w.DWORD), ('Attributes', ctypes.c_void_p), ('TargetAlias', w.LPWSTR),
                ('UserName', w.LPWSTR)]


def api_key() -> str:
    found = ctypes.POINTER(Credential)()
    if not ctypes.windll.advapi32.CredReadW('Nexus Mods.Stroma', 1, 0, ctypes.byref(found)):
        sys.exit('Sign in to Nexus Mods in Stroma first.')
    c = found.contents
    blob = bytes(c.CredentialBlob[:c.CredentialBlobSize])
    ctypes.windll.advapi32.CredFree(found)
    for encoding in ('utf-8', 'utf-16-le'):
        try:
            return json.loads(blob.decode(encoding))['auth']['key']
        except (ValueError, KeyError, UnicodeDecodeError):
            pass
    sys.exit("Stroma's sign-in isn't an API key.")


def call(method: str, path: str, body: dict | None = None):
    request = urllib.request.Request(
        API + path, method=method, data=json.dumps(body).encode() if body else None,
        headers={'apikey': api_key(), 'Content-Type': 'application/json', 'User-Agent': 'Stroma page publisher'})
    with urllib.request.urlopen(request) as response:
        text = response.read()
        return json.loads(text) if text else None


def main() -> None:
    mod = call('GET', f'/games/{GAME}/mods/{PAGE}')['data']
    description = (HERE / 'description.bbcode').read_text(encoding='utf-8')
    summary = (HERE / 'summary.txt').read_text(encoding='utf-8').strip()
    try:
        call('PATCH', f"/mods/{mod['id']}", {'summary': summary, 'description': description})
    except urllib.error.HTTPError as e:
        sys.exit(f'{e.code}: {e.read().decode("utf-8", "replace")}')
    print(f"Updated {mod['name']} ({mod['status']}).")


if __name__ == '__main__':
    main()
