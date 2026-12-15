#!/usr/bin/env python3
"""Keep the Android build of libVLC free of GPL code.

libVLC is under the LGPL, but some of its modules are under the GPL, and an
application that links one of them has to be distributed under the GPL too.

  modules VLC_SOURCE
      prints the names of the modules that cannot be linked: those that declare
      the GPL and those that compile a file with a GPL header
  verify VLC_SOURCE VLC_BUILD [EVIDENCE.json]
      after the build: no linked module is one of those, and no file compiled
      into a linked object carries a GPL header; the files read for each
      module can be written down, to be read again without the build
  java SOURCE_DIRECTORY
      prints the Java sources with a GPL header, relative to that directory
"""
import json
import re
import sys
from pathlib import Path

GPL = re.compile(r"GNU General Public License")
LESSER = re.compile(r"GNU (Lesser|Library) General Public")
DECLARED = re.compile(r"define\s+VLC_MODULE_LICENSE\s+VLC_LICENSE_GPL")
INCLUDE = re.compile(r'^\s*#\s*include\s+"([^"]+)"', re.M)
ASSIGNMENT = re.compile(r"^[ \t]*(lib\w+)_la_(SOURCES|LIBADD)[ \t]*\+?=[ \t]*(.*)$", re.M)
ENTRY = re.compile(r"\bvlc_entry__(\w+)")


def read(path):
    return path.read_text(errors="replace")


def gpl_header(text):
    """A licence header that names the GPL and not the Lesser one."""
    head = " ".join(text[:8000].split())
    return bool(GPL.search(head)) and not LESSER.search(head)


def reasons(path, text):
    found = []
    if DECLARED.search(text):
        found.append("déclare la GPL")
    if gpl_header(text):
        found.append("en-tête GPL")
    return found


def makefiles(modules):
    """What each library of the modules tree is made of, as its Makefile.am says."""
    sources, libraries = {}, {}
    for makefile in sorted(modules.rglob("Makefile.am")):
        text = read(makefile).replace("\\\n", " ")
        for target, field, value in ASSIGNMENT.findall(text):
            words = [word for word in value.split() if not word.startswith("$")]
            if field == "SOURCES":
                sources.setdefault(target, set()).update(words)
            else:
                libraries.setdefault(target, set()).update(w[:-3] for w in words if w.endswith(".la"))
    return sources, libraries


def with_includes(vlc, modules, files):
    """These files and the files of the VLC tree they include, each with its text."""
    seen, todo = {}, [(modules / name).resolve() for name in files]
    while todo:
        path = todo.pop()
        if path in seen or not path.is_file() or vlc not in path.parents:
            continue
        seen[path] = text = read(path)
        for name in INCLUDE.findall(text):
            for base in (path.parent, modules):
                candidate = (base / name).resolve()
                if candidate.is_file():
                    todo.append(candidate)
                    break
    return seen


def module_sources(modules):
    """Module name -> the files its Makefile.am gives it, those of the helper libraries it links included."""
    sources, libraries = makefiles(modules)

    def every_source(target, visited):
        if target in visited:
            return set()
        visited.add(target)
        files = set(sources.get(target, ()))
        for library in libraries.get(target, ()):
            files |= every_source(library, visited)
        return files

    return {target[3:-len("_plugin")]: every_source(target, set()) for target in sorted(sources)
            if target.endswith("_plugin")}


def flagged_modules(vlc):
    """Module name -> why it cannot be linked."""
    # Included sources are resolved below. macOS temporary roots often
    # start with /var, an alias of /private/var.
    vlc = vlc.resolve()
    modules = vlc / "modules"
    flagged = {}
    for name, files in module_sources(modules).items():
        why = []
        for path, text in sorted(with_includes(vlc, modules, files).items()):
            why += [f"{path.relative_to(vlc)} : {reason}" for reason in reasons(path, text)]
        if why:
            flagged[name] = why
    return flagged


def archive_members(archive):
    """The object names of a static library, in the GNU or the BSD layout."""
    names, table, offset = [], b"", 8
    with archive.open("rb") as data:
        if data.read(8) != b"!<arch>\n":
            raise ValueError(f"Archive inattendue : {archive}")
        end = data.seek(0, 2)
        while offset < end:
            data.seek(offset)
            head = data.read(60)
            if len(head) != 60 or head[58:] != b"`\n" or not head[48:58].strip().isdigit():
                raise ValueError(f"En-tête incorrect à {offset} : {archive}")
            name, size = head[:16].decode("latin-1").rstrip(), int(head[48:58])
            offset += 60 + size + (size & 1)
            if offset > end:
                raise ValueError(f"Membre tronqué : {archive}")
            if name == "//":
                table = data.read(size)
                continue
            if name in ("/", "/SYM64/"):
                continue
            if name.startswith("#1/"):
                length = int(name[3:])
                if not 0 < length <= size:
                    raise ValueError(f"Longueur de nom incorrecte : {archive}")
                name = data.read(length).rstrip(b"\0").decode("latin-1")
            elif name.startswith("/") and name[1:].isdigit():
                start = int(name[1:])
                name = table[start:table.index(b"\n", start)].decode("latin-1").rstrip("/")
            else:
                name = name.rstrip("/")
            if not name:
                raise ValueError(f"Membre sans nom : {archive}")
            if not name.startswith("__.SYMDEF"):
                names.append(name)
    return names


def compiled_files(directory):
    """Object name (without suffix) -> for each object of that name, the files the compiler read, its source first.

    Several modules have an object of the same name (dummy.o, file.o): make's dependency files tell them apart
    by the source they start with."""
    compiled = {}
    for record in list(directory.rglob("*.Plo")) + list(directory.rglob("*.Po")):
        if record.parent.name != ".deps":
            continue
        run = record.parent.parent
        while run != run.parent and not (run / "Makefile").is_file():
            run = run.parent
        for line in read(record).replace("\\\n", " ").splitlines():
            target, colon, files = line.partition(":")
            if not colon or not files.strip():
                continue
            key = re.sub(r"\.l?o$", "", Path(target.strip()).name)
            compiled.setdefault(key, []).append([(run / name).resolve() for name in files.split()])
    return compiled


def verify(vlc, build, evidence=None):
    vlc, build = vlc.resolve(), build.resolve()
    problems, notes, read_for = [], [], {}
    flagged = flagged_modules(vlc)
    own = {name: {(vlc / "modules" / file).resolve() for file in files}
           for name, files in module_sources(vlc / "modules").items()}
    linked = sorted(set(ENTRY.findall(read(build / "ndk/libvlcjni-modules.c"))))
    if not linked:
        raise ValueError("Aucun module dans la liste liée")
    notes.append(f"{len(linked)} modules liés, {len(flagged)} modules de VLC sous GPL connus")
    for name in linked:
        if name in flagged:
            problems.append(f"module sous GPL lié : {name} ({flagged[name][0]})")

    archives = {path.name[3:-len("_plugin.a")]: path for path in (build / "modules").rglob("lib*_plugin.a")
                if ".libs" in path.parts}
    compiled = compiled_files(build / "modules")
    if not compiled:
        raise ValueError("Aucun fichier de dépendances de make : contrôle impossible")
    contrib, checked = vlc / "contrib", {}

    def check(owner, paths):
        for path in sorted(set(paths)):
            if path not in checked:
                if vlc not in path.parents or build in path.parents or not path.is_file():
                    continue
                # Cache the verdict, not the contents of every shared header.
                with path.open(errors="replace") as source:
                    checked[path] = gpl_header(source.read(8000))
            read_for.setdefault(owner, set()).add(path.relative_to(vlc).as_posix())
            if checked[path]:
                kind = "contrib" if contrib in path.parents else "VLC"
                problems.append(f"fichier à en-tête GPL compilé ({kind}) dans {owner} : {path.relative_to(vlc)}")

    for name in linked:
        if name not in archives:
            problems.append(f"archive du module introuvable : {name}")
            continue
        members = archive_members(archives[name])
        if not members:
            problems.append(f"archive du module sans objet : {name}")
        for member in members:
            # libtool renames the objects of a helper library that share a name: lt1-name.o
            key = re.sub(r"^lt\d+-", "", re.sub(r"\.l?o$", "", member))
            if key not in compiled:
                # The sources of such an object were already read from the Makefile.am of its module.
                notes.append(f"objet sans fichier de dépendances, contrôlé par ses sources seulement : {name}/{member}")
                continue
            # Among the objects of that name, the one made from a source of this module.
            mine = [files for files in compiled[key] if files[0] in own.get(name, ())]
            if not mine:
                mine = compiled[key]
                if len(mine) > 1:
                    notes.append(f"objet de même nom dans plusieurs modules, tous contrôlés : {name}/{member}")
            for files in mine:
                check(name, files)
        if members and name not in read_for:
            # Some helper objects have no dependency record. Keep the
            # Makefile fallback only when it actually names readable files.
            check(name, own.get(name, ()))
            if name not in read_for:
                problems.append(f"aucune source contrôlée pour le module {name}")
    for part in ("src", "lib", "compat"):
        core = compiled_files(build / part)
        if not core:
            problems.append(f"aucun fichier de dépendances pour {part}")
        for key, objects in core.items():
            for files in objects:
                check(f"{part}/{key}", files)
        if core and not any(f"{part}/{key}" in read_for for key in core):
            problems.append(f"aucune source contrôlée pour {part}")
    notes.append(f"{len(checked)} fichiers sources et en-têtes contrôlés")
    if evidence:
        evidence.write_text(json.dumps({owner: sorted(files) for owner, files in sorted(read_for.items())}, indent=0))
    return linked, notes, sorted(set(problems))


def main(arguments):
    if len(arguments) == 2 and arguments[0] == "modules":
        flagged = flagged_modules(Path(arguments[1]).resolve())
        if len(flagged) < 20:
            raise ValueError(f"Seulement {len(flagged)} modules sous GPL trouvés : l'arbre de VLC a changé")
        for name, why in flagged.items():
            print(name, "#", " ; ".join(why)[:200])
        return 0
    if len(arguments) in (3, 4) and arguments[0] == "verify":
        linked, notes, problems = verify(Path(arguments[1]).resolve(), Path(arguments[2]).resolve(),
                                         Path(arguments[3]) if len(arguments) == 4 else None)
        print("\n".join(notes))
        print("Modules liés : " + " ".join(linked))
        if problems:
            print("\nCode GPL dans la bibliothèque :\n" + "\n".join(problems))
            return 1
        print("\nAucun module sous GPL et aucun fichier à en-tête GPL dans la bibliothèque.")
        return 0
    if len(arguments) == 2 and arguments[0] == "java":
        root = Path(arguments[1]).resolve()
        for path in sorted(root.rglob("*.java")):
            if gpl_header(read(path)):
                print(path.relative_to(root).as_posix())
        return 0
    sys.exit(__doc__)


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except (OSError, ValueError) as error:
        sys.exit(f"Licences du décodeur Android : {error}")
