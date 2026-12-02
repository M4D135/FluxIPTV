#!/usr/bin/env python3
"""Collect upstream notices from a completed, device-only VideoLAN source build."""
import argparse
import os
from pathlib import Path
import re
import sys

# These contrib targets install a build configuration or host tools, with no
# target library. GLAD, which generates graphics source, keeps its notices.
BUILD_ONLY = {"meson-machinefile", "cargo-c", "protoc", "luac", "jinja", "markupsafe"}
NOTICE = re.compile(r"^(copying|licen[cs]es?|notices?|copyrights?|patents)(?:[._ -]|$)", re.I)
EXTRA = {"docs/FTL.TXT", "docs/GPLv2.TXT", "README.ijg"}
SKIP_DIRS = {"test", "tests", "testing", "example", "examples", "demo", "demos", "vlc_build", "cmakefiles"}


def notice_files(root):
    paths = []
    for directory, dirs, names in os.walk(root):
        dirs[:] = [d for d in dirs if not d.startswith('.') and d.lower() not in SKIP_DIRS]
        for name in names:
            path = Path(directory) / name
            relative = path.relative_to(root)
            in_licenses = any(d.lower() in {"licenses", "licences"} for d in relative.parts[:-1])
            if not (NOTICE.match(name) or in_licenses or relative.as_posix() in EXTRA):
                continue
            if path.suffix.lower() in {".c", ".h", ".cpp", ".o", ".py", ".in", ".cmake", ".orig", ".rej"}:
                continue
            if path.is_file() and path.resolve().is_relative_to(root):
                paths.append(path)
    return sorted(paths)


def upstream_text(path):
    data = path.read_bytes()
    if not data.strip() or b'\x00' in data:
        return ''
    try:
        return data.decode('utf-8-sig')
    except UnicodeDecodeError:
        return data.decode('latin-1')


def collect(wrapper):
    vlc = wrapper / 'libvlc/vlc'
    contrib = vlc / 'contrib'
    builds = sorted(contrib.glob('contrib-arm64-apple-tvOS_*'))
    if len(builds) != 1:
        raise ValueError(f'Un arbre contrib de compilation tvOS arm64 est attendu, trouvé {len(builds)}')
    build = builds[0]
    # This file is the actual -filelist argument passed to Apple libtool.
    link_list = vlc / 'build-appletvos-arm64/static-lib/static-libs-list'
    archives = []
    for line in link_list.read_text().splitlines():
        library = Path(line).resolve()
        if library.is_relative_to(contrib) and library.suffix == '.a':
            if not library.is_file():
                raise ValueError(f'Archive contrib introuvable : {library.name}')
            archives.append(library.relative_to(contrib).as_posix())
    if not archives:
        raise ValueError('Aucune archive contrib dans la liste du libtool tvOS')
    parts = ['VLCKit — tvOS arm64', '', 'Archives contrib utilisées pour assembler libVLC :', *sorted(set(archives))]

    def add(component, name, text):
        parts.extend(['', '=' * 72, f'{component} — {name}', '', text.rstrip()])

    for component, source, name in [('VLCKit', wrapper, 'COPYING'), ('libVLC', vlc, 'COPYING.LIB'),
                                    ('libVLC', vlc, 'AUTHORS')]:
        add(component, name, (source / name).read_text())
    header = wrapper / 'Headers/Public/VLCLibrary.h'
    add('VLCKit', 'VLCLibrary.h (preamble)', header.read_text().split('*/', 1)[0] + '*/')
    packages = []
    for checksum in sorted(build.glob('.sum-*')):
        package = checksum.name[len('.sum-'):]
        # .sum-PKG can exist after fetch alone. .PKG is touched after installation.
        if package in BUILD_ONLY or not (build / f'.{package}').is_file():
            continue
        rules = (contrib / 'src' / package / 'rules.mak').read_text()
        source_rule = re.search(rf'^\.{re.escape(package)}:[ \t]+([\w+-]+)(?=[ \t]|$)', rules, re.M)
        if not source_rule or not (source := build / source_rule[1]).is_dir():
            raise ValueError(f'Sources de la contrib compilée introuvables : {package}')
        files = notice_files(source)
        notices = [(p.relative_to(source).as_posix(), upstream_text(p)) for p in files]
        # These distributions also place their attribution in a source preamble.
        for name in {'sqlite': ['sqlite3.h'], 'jpeg': ['src/turbojpeg.c', 'turbojpeg.c']}.get(package, []):
            if (source / name).is_file():
                header = (source / name).read_text().partition('*/')[0]
                if 'copyright' in header.lower() or 'public domain' in header.lower():
                    notices.append((f'{name} (preamble)', header + '*/'))
        if not any(text for _, text in notices):
            raise ValueError(f'Aucune notice textuelle identifiée pour la contrib compilée {package} ({source.name})')
        for name in ('AUTHORS', 'CREDITS'):
            if (source / name).is_file():
                notices.append((name, upstream_text(source / name)))
        for name, text in notices:
            if text:
                add(package, name, text)
        packages.append(package)
    if not packages:
        raise ValueError('Aucun marqueur de contrib compilée pour tvOS')
    parts[1:1] = ['', 'Composants contrib installés depuis les sources : ' + ', '.join(packages)]
    return '\n'.join(parts) + '\n'


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('vlckit', type=Path, help='VLCKit source checkout used for the build')
    parser.add_argument('output', type=Path, help='ThirdPartyNotices.txt resource')
    args = parser.parse_args()
    try:
        args.output.write_text(collect(args.vlckit.resolve()), encoding='utf-8')
    except (OSError, ValueError) as error:
        sys.exit(f'Notices VLCKit : {error}')
