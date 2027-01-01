"""Small projects whose packages come from outside, made without a network.

Each function writes one committed project and the caches a real tool would
have left behind. Used by the checks that prove Formation can test them.
"""

import base64
import hashlib
import json
import platform
import struct
import sys
import zipfile
from pathlib import Path


def commit(git, root, files):
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
    git(root, "init", "-q", "-b", "main")
    git(root, "add", "-A")
    git(root, "commit", "-q", "-m", "First")


def go(git, root, cache):
    """A module in Go's download cache, with the hashes go.sum pins."""
    name, version = "example.invalid/Greeting", "v1.0.0"
    prefix = f"{name}@{version}/"
    parts = {
        "go.mod": f"module {name}\n\ngo 1.21\n",
        "greeting.go": 'package greeting\n\nfunc Hello() string { return "hello" }\n',
    }

    def h1(files):
        lines = "".join(f"{hashlib.sha256(text.encode()).hexdigest()}  {path}\n" for path, text in sorted(files.items()))
        return "h1:" + base64.b64encode(hashlib.sha256(lines.encode()).digest()).decode()

    at = cache / "cache/download/example.invalid/!greeting/@v"
    at.mkdir(parents=True)
    (at / f"{version}.mod").write_text(parts["go.mod"])
    (at / f"{version}.info").write_text(json.dumps({"Version": version, "Time": "2026-01-01T00:00:00Z"}))
    with zipfile.ZipFile(at / f"{version}.zip", "w") as z:
        for path, text in parts.items():
            z.writestr(prefix + path, text)
    whole = h1({prefix + p: t for p, t in parts.items()})
    commit(
        git,
        root,
        {
            "go.mod": f"module example.invalid/app\n\ngo 1.21\n\nrequire {name} {version}\n",
            "go.sum": f"{name} {version} {whole}\n{name} {version}/go.mod {h1({'go.mod': parts['go.mod']})}\n",
            "app.go": f'package app\n\nimport greeting "{name}"\n\nfunc Hello() string {{ return greeting.Hello() }}\n',
            "app_test.go": 'package app\n\nimport "testing"\n\nfunc TestHello(t *testing.T) {\n\tif Hello() != "hello" {\n\t\tt.Fatal("wrong")\n\t}\n}\n',
        },
    )


def library(names):
    """A small compiled file for this computer that asks for some libraries."""
    machine = {"x86_64": 62, "aarch64": 183}[platform.machine()]
    strings, entries = b"\0", []
    for name in names:
        entries.append((1, len(strings)))
        strings += name.encode() + b"\0"
    table = 64 + 2 * 56
    text = table + 16 * (len(names) + 2)
    entries += [(5, text), (0, 0)]
    head = struct.pack("<16sHHIQQQIHHHHHH", b"\x7fELF\2\1\1", 3, machine, 1, 0, 64, 0, 0, 64, 56, 2, 0, 0, 0)
    whole = text + len(strings)
    for kind, at, size in ((1, 0, whole), (2, table, text - table)):
        head += struct.pack("<IIQQQQQQ", kind, 4, at, at, at, size, size, 8)
    return head + b"".join(struct.pack("<QQ", *e) for e in entries) + strings


def python(git, root, base):
    """An environment with a tiny stand-in for pytest and one package.

    `base` is the folder of the interpreter the environment was made from."""
    commit(
        git,
        root,
        {
            "pyproject.toml": '[project]\nname = "app"\nversion = "1"\n[tool.pytest.ini_options]\n',
            "src/app/__init__.py": "import greeting\n\ndef hello():\n    return greeting.hello()\n",
            "tests/test_app.py": 'import app\n\ndef test_hello():\n    assert app.hello() == "hello"\n',
            ".gitignore": ".venv\n",
        },
    )
    version = f"python{sys.version_info[0]}.{sys.version_info[1]}"
    site = root / ".venv/lib" / version / "site-packages"
    (site / "pytest").mkdir(parents=True)
    (root / ".venv/pyvenv.cfg").write_text(f"home = {base}\nversion = 3\n")
    (site / "pytest/__init__.py").write_text("")
    (site / "pytest/__main__.py").write_text(
        "import runpy, pathlib\n"
        "n = 0\n"
        "for path in sorted(pathlib.Path('tests').glob('test_*.py')):\n"
        "    for name, item in runpy.run_path(str(path)).items():\n"
        "        if name.startswith('test_'):\n            item(); n += 1\n"
        "print(n, 'passed')\nassert n\n"
    )
    (site / "greeting.py").write_text('def hello():\n    return "hello"\n')
    (site / "secret").symlink_to(root.parent)


def node(git, root):
    """Installed packages, one of which needs another beside it."""
    commit(
        git,
        root,
        {
            "package.json": json.dumps(
                {
                    "name": "app",
                    "type": "module",
                    "scripts": {"test": "tiny-runner"},
                    "devDependencies": {"tiny-runner": "1.0.0"},
                }
            ),
            "app.js": "export const hello = () => 'hello'\n",
            "check.js": "import { hello } from './app.js'\nimport { same } from 'same'\nsame(hello(), 'hello')\n",
            ".gitignore": "node_modules\n",
        },
    )
    modules = root / "node_modules"
    for name, text in {
        "same": "exports.same = (a, b) => { if (a !== b) throw new Error(`${a} is not ${b}`) }\n",
        "tiny-runner": "#!/usr/bin/env node\nrequire('same').same(1, 1)\n"
        # Like Vite, it writes beside the packages, wherever they were found.
        "const fs = require('fs')\nconst beside = fs.existsSync('node_modules') ? 'node_modules' : '/node_modules'\n"
        "fs.mkdirSync(beside + '/.tiny-temp', { recursive: true })\nfs.writeFileSync(beside + '/.tiny-temp/config.mjs', '')\n"
        "import(process.cwd() + '/check.js').then(() => console.log('1 passed'))\n",
    }.items():
        (modules / name).mkdir(parents=True)
        (modules / name / "package.json").write_text(json.dumps({"name": name, "version": "1.0.0", "main": "index.js"}))
        (modules / name / "index.js").write_text(text)
    (modules / "tiny-runner/index.js").chmod(0o755)
    (modules / ".bin").mkdir()
    (modules / ".bin/tiny-runner").symlink_to("../tiny-runner/index.js")


def rust(git, root, needs):
    """A library that commits no lock file and ignores the one Cargo writes."""
    commit(
        git,
        root,
        {
            "Cargo.toml": f'[package]\nname = "app"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n{needs}',
            "src/lib.rs": 'pub fn hello() -> &\'static str {\n    "hello"\n}\n\n#[test]\nfn says_hello() {\n    assert_eq!(hello(), "hello");\n}\n',
            ".gitignore": "target\nCargo.lock\n",
        },
    )
