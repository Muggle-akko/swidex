#!/usr/bin/env python3
"""Isolated native Codex CLI compatibility smoke test; never reads user's HOME."""
import argparse
import http.server
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading

KEY = 'swidex-fake-key-not-a-secret'

class Relay(http.server.BaseHTTPRequestHandler):
    received = []
    def log_message(self, *_):
        pass
    def do_GET(self):
        if self.path != '/v1/models':
            self.send_error(404)
            return
        if self.headers.get('Authorization') != 'Bearer ' + KEY:
            self.send_error(401)
            return
        body = json.dumps({'data': [{'id': self.model}]}).encode()
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def do_POST(self):
        length = int(self.headers.get('Content-Length', '0'))
        body = self.rfile.read(length)
        self.received.append((self.path, self.headers.get('Authorization'), body))
        if self.path != '/v1/responses' or self.headers.get('Authorization') != 'Bearer ' + KEY:
            self.send_error(401)
            return
        self.send_response(200)
        self.send_header('Content-Type', 'text/event-stream')
        self.end_headers()
        for event in [
            {'type': 'response.created', 'response': {'id': 'resp_test'}},
            {'type': 'response.output_item.done', 'item': {'type': 'message', 'role': 'assistant', 'id': 'msg_test', 'content': [{'type': 'output_text', 'text': 'TEST_OK'}]}},
            {'type': 'response.completed', 'response': {'id': 'resp_test', 'status': 'completed', 'output': []}},
        ]:
            self.wfile.write(('data: ' + json.dumps(event) + '\n\n').encode())


def toml_string(value):
    return json.dumps(str(value), ensure_ascii=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--codex', required=True, type=Path, help='Absolute path to a test Codex executable')
    parser.add_argument('--repo', type=Path, default=Path(__file__).resolve().parent.parent)
    parser.add_argument('--node', type=Path, help='Node executable when --codex is codex.js')
    parser.add_argument('--protocol-only', action='store_true', help='Do not access OS credentials; use a mock command')
    args = parser.parse_args()
    binary = args.codex.resolve(strict=True)
    model = next(m for m in json.loads((args.repo / 'src-tauri/model-data/codex-models.json').read_text(encoding='utf-8'))['models'] if m.get('visibility') == 'list')
    Relay.model = model['slug']
    with tempfile.TemporaryDirectory(prefix='swidex-cross-') as temp:
        root = Path(temp)
        home = root
        (home / '.swidex-ci-fixture').write_text('isolated test fixture\n', encoding='utf-8')
        codex_home = home / '.codex'
        codex_home.mkdir(parents=True)
        catalog = home / 'models.json'
        catalog.write_text(json.dumps({'models': [model]}), encoding='utf-8')
        helper = home / 'credential.py'
        helper.write_text('print(' + repr(KEY) + ')\n', encoding='utf-8')
        with http.server.HTTPServer(('127.0.0.1', 0), Relay) as server:
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            base_url = f'http://127.0.0.1:{server.server_port}/v1'
            config = f'''model_provider = "codex"
model = {toml_string(model['slug'])}
model_catalog_json = {toml_string(catalog)}
cli_auth_credentials_store = "file"
[analytics]
enabled = false
[model_providers.codex]
name = "codex"
base_url = {toml_string(base_url)}
wire_api = "responses"
requires_openai_auth = false
[model_providers.codex.auth]
command = {toml_string(sys.executable)}
args = [{toml_string(helper)}]
timeout_ms = 60000
'''
            env = {'HOME': str(home), 'USERPROFILE': str(home), 'CODEX_HOME': str(codex_home),
                   'TMPDIR': str(root), 'TEMP': str(root), 'TMP': str(root),
                   'PATH': os.environ.get('PATH', os.defpath), 'NO_PROXY': '127.0.0.1,localhost',
                   'HTTP_PROXY': 'http://127.0.0.1:1', 'HTTPS_PROXY': 'http://127.0.0.1:1',
                   'ALL_PROXY': 'http://127.0.0.1:1', 'RUST_LOG': 'error'}
            # Windows process startup and platform APIs require these system paths.
            if os.name == 'nt':
                for name in ('SYSTEMROOT', 'WINDIR', 'COMSPEC', 'PATHEXT'):
                    if name in os.environ:
                        env[name] = os.environ[name]
            # These identify the CI toolchain and, on Linux, the private test bus.
            # The caller must provide isolated CI-owned directories and session.
            for name in ('DBUS_SESSION_BUS_ADDRESS', 'XDG_RUNTIME_DIR', 'XDG_DATA_HOME'):
                if name in os.environ:
                    env[name] = os.environ[name]
            env['APPDATA'] = str(home / 'AppData' / 'Roaming')
            env['LOCALAPPDATA'] = str(home / 'AppData' / 'Local')
            env['CODEX_SWITCH_HOME'] = str(home)
            env['SWIDEX_SMOKE_DIR'] = str(home)
            env['SWIDEX_MOCK_RELAY'] = base_url
            fixture_started = False
            cargo = ['cargo', 'test', '--locked', '--manifest-path', str(args.repo.resolve() / 'src-tauri' / 'Cargo.toml'), '--lib']
            try:
                if args.protocol_only:
                    (codex_home / 'config.toml').write_text(config, encoding='utf-8')
                else:
                    build = subprocess.run(cargo + ['--no-run', '--message-format=json'], cwd=args.repo, env=os.environ.copy(), capture_output=True, text=True, timeout=1200)
                    assert build.returncode == 0, 'Test build failed: ' + build.stderr[-5000:]
                    artifacts = []
                    for line in build.stdout.splitlines():
                        try:
                            item = json.loads(line)
                        except json.JSONDecodeError:
                            continue
                        if (item.get('reason') == 'compiler-artifact'
                                and item.get('target', {}).get('name') == 'swidex_lib'
                                and item.get('profile', {}).get('test')
                                and item.get('executable')):
                            artifacts.append(Path(item['executable']))
                    assert len(artifacts) == 1, f'Expected one swidex_lib test executable, found {artifacts}'
                    test_executable = artifacts[0]
                    test_command = [str(test_executable), 'native_relay_fixture', '--ignored', '--test-threads=1']
                    if os.name == 'nt':
                        import shutil
                        sidecar = args.repo / 'src-tauri' / 'binaries' / 'swidex-credential-x86_64-pc-windows-msvc.exe'
                        assert sidecar.is_file(), 'Build Windows credential sidecar first'
                        shutil.copy2(sidecar, test_executable.parent / 'swidex-credential.exe')
                    env['SWIDEX_SMOKE_MODE'] = 'create'
                    fixture_started = True
                    fixture = subprocess.run(test_command, cwd=home, env=env, capture_output=True, text=True, timeout=120)
                    assert fixture.returncode == 0, 'Native fixture failed: ' + fixture.stdout[-3000:] + fixture.stderr[-3000:]
                    assert '1 passed' in fixture.stdout, 'Native fixture was not executed: ' + fixture.stdout[-3000:]
                    assert (codex_home / 'config.toml').is_file(), 'Native fixture did not produce config.toml'
                cli = ([str(args.node.resolve(strict=True)), str(binary)] if args.node else [str(binary)])
                result = subprocess.run(cli + ['exec', '--ephemeral', '--skip-git-repo-check', '--sandbox', 'read-only', 'reply TEST_OK'], cwd=home, env=env, capture_output=True, text=True, timeout=45)
            finally:
                if fixture_started:
                    env['SWIDEX_SMOKE_MODE'] = 'cleanup'
                    cleanup = subprocess.run(test_command, cwd=home, env=env, capture_output=True, text=True, timeout=120)
                    if cleanup.returncode != 0 or '1 passed' not in cleanup.stdout:
                        print('Native credential cleanup failed: ' + cleanup.stdout[-2000:] + cleanup.stderr[-2000:], file=sys.stderr)
                        raise RuntimeError('Native fixture cleanup failed')
                server.shutdown()
                thread.join()
            assert result.returncode == 0, f'CLI failed ({result.returncode}): {result.stderr[-2500:]}'
            assert Relay.received, 'No request reached local relay'
            assert all(path == '/v1/responses' and auth == 'Bearer ' + KEY for path, auth, _ in Relay.received)
            assert any(model['slug'].encode() in body for _, _, body in Relay.received)
            assert 'TEST_OK' in result.stdout
            assert not (codex_home / 'auth.json').exists(), 'Official auth file unexpectedly created'
            assert KEY not in (codex_home / 'config.toml').read_text(encoding='utf-8')
            print(f'PASS: native CLI, local relay, credential command, model {model["slug"]}, no auth.json')

if __name__ == '__main__':
    main()
