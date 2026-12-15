"""Validate the Mac download and install the verified release files."""
from contextlib import ExitStack
import fcntl
import os
import plistlib
from shutil import copy2
import signal
from stat import S_IFMT, S_ISREG, S_IXUSR
from uuid import uuid4
import zipfile


def install(outputs):
    # Keep concurrent runs out of the short commit and rollback window.
    outputs = list(outputs)
    with ExitStack() as cleanup:
        for directory in sorted({target.parent.resolve() for _, target in outputs}):
            handle = os.open(directory, os.O_RDONLY)
            cleanup.callback(os.close, handle)
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        pending = {signal.SIGHUP, signal.SIGINT, signal.SIGTERM}
        previous = signal.pthread_sigmask(signal.SIG_BLOCK, pending)
        cleanup.callback(signal.pthread_sigmask, signal.SIG_SETMASK, previous)
        _replace(outputs)


def _replace(outputs):
    # Keep backups beside their targets, outside the disposable staging folders.
    backups = []
    with ExitStack() as rollback:
        for source, target in outputs:
            backup = None
            if target.is_symlink():
                raise ValueError(f"Unexpected symlink: {target}")
            if target.exists():
                backup = target.with_name(f".{target.name}.{uuid4().hex}")

            try:
                if backup is not None:
                    copy2(target, backup)
                    backups.append(backup)
                source.replace(target)
            finally:
                if not source.exists():
                    if backup is None:
                        rollback.callback(target.unlink)
                    else:
                        rollback.callback(backup.replace, target)
                elif backup is not None:
                    backup.unlink(missing_ok=True)
        rollback.pop_all()
    for backup in backups:
        backup.unlink()


def mac_metadata(path):
    root = "FluxIPTV.app/Contents/"
    with zipfile.ZipFile(path) as package:
        # A readable plist does not prove that the application survived packaging.
        names = package.namelist()
        for item in ("Info.plist", "MacOS/FluxIPTV", "Frameworks/VLCKit.framework/Versions/A/VLCKit"):
            name = root + item
            if names.count(name) != 1 or not package.getinfo(name).file_size:
                raise ValueError(f"Fichier absent, vide ou en double dans le ZIP Mac : {item}")
            entry = package.getinfo(name)
            mode = entry.external_attr >> 16
            if entry.create_system == 3 and S_IFMT(mode) and not S_ISREG(mode):
                raise ValueError(f"Fichier non ordinaire dans le ZIP Mac : {item}")
            if item == "MacOS/FluxIPTV" and (entry.create_system != 3 or not mode & S_IXUSR):
                raise ValueError("Droit d’exécution absent dans le ZIP Mac.")
        corrupt = package.testzip()
        if corrupt is not None:
            raise ValueError(f"Fichier corrompu dans le ZIP Mac : {corrupt}")
        metadata = plistlib.loads(package.read(root + "Info.plist"))
        if metadata.get("CFBundleExecutable") != "FluxIPTV":
            raise ValueError("Exécutable Mac inattendu.")
        return metadata
