"""A certificate authority made on the runner and trusted by its system, for a search on
loopback that a source list may name: a list's sources have to be https."""

import functools
import pathlib
import platform
import shutil
import subprocess

from .checks import Blocked


def _run(*args, cwd=None):
    done = subprocess.run([str(a) for a in args], cwd=cwd, capture_output=True, text=True, timeout=120)
    if done.returncode:
        raise Blocked(f"{args[0]} {args[1] if len(args) > 1 else ''} failed: {(done.stderr or done.stdout)[-600:]}")
    return done


@functools.lru_cache(maxsize=None)
def trusted(folder: str) -> tuple:
    """(certificate, key) for https://127.0.0.1, signed by a CA the system now trusts. Made
    once a run."""
    openssl = shutil.which("openssl")
    if not openssl:
        raise Blocked("no openssl on this runner to make a certificate with")
    d = pathlib.Path(folder)
    d.mkdir(parents=True, exist_ok=True)
    (d / "leaf.cnf").write_text(
        "subjectAltName=IP:127.0.0.1\nbasicConstraints=critical,CA:FALSE\n"
        "keyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n", encoding="utf-8")
    (d / "ca.cnf").write_text(
        "[req]\ndistinguished_name=dn\nx509_extensions=v3\nprompt=no\n[dn]\nCN=Testbed CA\n"
        "[v3]\nbasicConstraints=critical,CA:TRUE\nkeyUsage=critical,keyCertSign,cRLSign\n"
        "subjectKeyIdentifier=hash\n", encoding="utf-8")
    _run(openssl, "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", "ca.key", "-out", "ca.crt",
         "-days", "3", "-config", "ca.cnf", cwd=d)
    _run(openssl, "req", "-newkey", "rsa:2048", "-nodes", "-keyout", "leaf.key", "-out", "leaf.csr",
         "-subj", "/CN=127.0.0.1", cwd=d)
    _run(openssl, "x509", "-req", "-in", "leaf.csr", "-CA", "ca.crt", "-CAkey", "ca.key", "-CAcreateserial",
         "-out", "leaf.crt", "-days", "2", "-extfile", "leaf.cnf", cwd=d)
    ca = d / "ca.crt"
    system = platform.system()
    if system == "Linux":
        _run("sudo", "cp", ca, "/usr/local/share/ca-certificates/testbed-ca.crt")
        _run("sudo", "update-ca-certificates")
    elif system == "Darwin":
        _run("sudo", "security", "add-trusted-cert", "-d", "-r", "trustRoot", "-k",
             "/Library/Keychains/System.keychain", ca)
    else:
        _run("certutil", "-addstore", "-f", "Root", ca)
    return str(d / "leaf.crt"), str(d / "leaf.key")
