"""Download a pinned Gradle binary after checksum verification, then build (CI only).

The release APK, signed with the fixed key, is built only when the key is
given (AFFICHAGE_KEYSTORE and its passwords, from the repository's secrets)."""
from pathlib import Path
import hashlib
import os
import subprocess
import urllib.request
import zipfile

VERSION = '8.10.2'
SHA = '31c55713e40233a8303827ceb42ca48a47267a0ad4bab9177123121e71524c26'
root = Path(os.environ['RUNNER_TEMP']) / 'moli-affichage-gradle'
root.mkdir(exist_ok=True)
archive = root / 'gradle.zip'
urllib.request.urlretrieve(f'https://services.gradle.org/distributions/gradle-{VERSION}-bin.zip', archive)
if hashlib.sha256(archive.read_bytes()).hexdigest() != SHA:
    raise RuntimeError('Gradle checksum mismatch')
with zipfile.ZipFile(archive) as package:
    package.extractall(root)
gradle = root / f'gradle-{VERSION}' / 'bin' / 'gradle'
gradle.chmod(0o755)
tasks = [':app:assembleDebug', ':app:lintDebug']
if os.environ.get('AFFICHAGE_KEYSTORE') and Path(os.environ['AFFICHAGE_KEYSTORE']).is_file():
    tasks.append(':app:assembleRelease')
subprocess.run([str(gradle), '--no-daemon', *tasks], check=True, cwd=Path(__file__).resolve().parents[1])
