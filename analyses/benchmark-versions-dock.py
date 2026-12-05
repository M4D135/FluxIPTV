#!/usr/bin/env python3
"""Reproduit la charge Linux du regroupement sans modifier les sources fournies.

Exemple : python3 benchmark-catalog-versions.py --reference /tmp/flux-reference \
  --candidate /tmp/flux-patched --swift /opt/swift/usr/bin/swift \
  --output /tmp/catalog-version-benchmark

Les mesures historiques ont été produites par run.py puis run-optimized.py avec
exactement le même main.swift. Ce script regroupe leur préparation et leur
exécution pour de nouvelles mesures ; il ne remplace pas les résultats archivés.
"""

import argparse
import hashlib
import json
import platform
import resource
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path


# Source identique à CatalogBench.swift, conservée inline pour un script autonome.
SOURCE_SWIFT = 'import Foundation\nimport FluxIPTVCore\n\nfunc residentKiB() -> Int? {\n    guard let status = try? String(contentsOfFile: "/proc/self/status"),\n          let line = status.split(separator: "\\n").first(where: { $0.hasPrefix("VmRSS:") }) else { return nil }\n    return line.split(whereSeparator: { $0.isWhitespace }).dropFirst().first.flatMap { Int($0) }\n}\nlet arguments = Array(CommandLine.arguments.dropFirst())\nlet paired = arguments.first == "paired"\nlet onlyTotals = arguments.contains("totals")\nlet source = UUID(uuidString: "00000000-0000-0000-0000-000000000001")!\nlet inputStart = Date()\nlet rows: [IPTVItem] = (0..<60_000).map { number in\n    let work = paired ? number / 2 : number\n    let language = number.isMultiple(of: 2) ? "FR" : "EN"\n    let quality = number.isMultiple(of: 2) ? "HD" : "FHD"\n    let name = paired ? "\\(language) - Film \\(work) (2021) \\(quality)" : "\\(language) - Programme \\(work) \\(quality)"\n    return IPTVItem(id: "item-\\(number)", sourceID: source, name: name, group: "\\(language) | Catégorie \\(work % 120)",\n                    logoURL: nil, kind: .movie, directURL: nil, xtreamStreamID: String(number), fileExtension: "mkv",\n                    details: IPTVDetails(year: paired ? "2021" : nil))\n}\nlet inputMS = Date().timeIntervalSince(inputStart) * 1000\nvar report: [String: Any] = ["dataset": paired ? "30000-works-two-versions" : "60000-ungroupable",\n                           "inputRows": rows.count, "inputMS": inputMS, "rssAfterInputKiB": residentKiB() ?? -1]\n#if CATALOG_VERSIONS_BENCH\nreport["mode"] = "grouped"\nif onlyTotals {\n    let started = Date()\n    let totals = CatalogIndex.groupedTotals(rows)\n    report["totalsMS"] = Date().timeIntervalSince(started) * 1000\n    report["totals"] = totals\n    report["rssAfterTotalsKiB"] = residentKiB() ?? -1\n    let data = try JSONSerialization.data(withJSONObject: report, options: [.sortedKeys])\n    print(String(decoding: data, as: UTF8.self))\n    exit(0)\n}\n#else\nreport["mode"] = "baseline-99f4331"\n#endif\nlet construction = Date()\n#if CATALOG_VERSIONS_BENCH\nlet index = CatalogIndex(rows, groupingVersions: true)\n#else\nlet index = CatalogIndex(rows)\n#endif\nreport["constructionMS"] = Date().timeIntervalSince(construction) * 1000\nreport["visibleItems"] = index.items.count\nreport["rssAfterIndexKiB"] = residentKiB() ?? -1\nlet noun = paired ? "film" : "programme"\nlet queries = [noun, noun + " 12", "introuvable", "catégorie 7", ""]\nlet searching = Date()\nvar checksum = 0\nfor iteration in 0..<20 {\n    let result = try index.matching(kind: .movie, search: queries[iteration % queries.count], countryCodes: ["fr"])\n    checksum += result.all.items.count + result.groups.count\n}\nreport["matching20MS"] = Date().timeIntervalSince(searching) * 1000\nreport["matchingChecksum"] = checksum\nwithExtendedLifetime((rows, index)) {\n    report["rssAfterQueriesKiB"] = residentKiB() ?? -1\n    let data = try! JSONSerialization.data(withJSONObject: report, options: [.sortedKeys])\n    print(String(decoding: data, as: UTF8.self))\n}\n'


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def child_measure(arguments):
    binary, dataset, *extra = arguments
    started = time.perf_counter()
    completed = subprocess.run([binary, dataset, *extra], text=True,
                               capture_output=True, check=True)
    elapsed = time.perf_counter() - started
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    result = json.loads(completed.stdout.strip().splitlines()[-1])
    result.update(processWallS=elapsed, processUserS=usage.ru_utime,
                  processSystemS=usage.ru_stime, processPeakRSSKiB=usage.ru_maxrss)
    print(json.dumps(result, sort_keys=True))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--reference', type=Path, required=True,
                        help='Dossier racine du dépôt exact 99f4331, en lecture seule.')
    parser.add_argument('--candidate', type=Path, required=True,
                        help='Dossier racine du dépôt après application du patch.')
    parser.add_argument('--first-candidate', type=Path,
                        help='Facultatif : copie conservée du premier candidat.')
    parser.add_argument('--swift', default=shutil.which('swift'),
                        help='Chemin de swift (même version pour chaque variante).')
    parser.add_argument('--output', type=Path, required=True,
                        help='Nouveau dossier de sorties, hors des sources fournies.')
    parser.add_argument('--cache-path', type=Path)
    parser.add_argument('--repetitions', type=int, choices=range(1, 4), default=3)
    args = parser.parse_args()
    if platform.system() != 'Linux':
        parser.error('Ce protocole RSS utilise Linux (/proc et ru_maxrss en KiB).')
    if not args.swift:
        parser.error('Indiquer --swift ou rendre swift disponible dans PATH.')

    inputs = [('baseline-99f4331', args.reference.resolve())]
    if args.first_candidate:
        inputs.append(('first-candidate', args.first_candidate.resolve()))
    inputs.append(('final-candidate', args.candidate.resolve()))
    output = args.output.resolve()
    for role, source in inputs:
        if not (source / 'Sources/FluxIPTVCore/CatalogIndex.swift').is_file():
            parser.error(f'Sources FluxIPTVCore introuvables dans {source}')
        if output == source or source in output.parents:
            parser.error('Le dossier de sorties doit être extérieur aux sources.')
    if output.exists():
        parser.error('Le dossier de sorties existe déjà ; choisir un nouveau chemin.')
    output.mkdir(parents=True)
    swift_version = subprocess.check_output([args.swift, '--version'], text=True).strip()
    report = {
        'schemaVersion': 1,
        'scope': 'Diagnostic Release Linux x86_64 ; aucune mesure Apple TV/A8 ou UI.',
        'referenceExpectedCommit': '99f433151bc1d3009e04996ac6b07f47445dec97',
        'referenceRevisionMustBeVerifiedByCaller': True,
        'swiftVersion': swift_version,
        'system': platform.platform(), 'architecture': platform.machine(),
        'repetitions': args.repetitions,
        'procedure': 'Nouveau processus par échantillon, ordre alterné par répétition ; 20 requêtes par échantillon. Helper totals : une observation.',
        'rssDefinition': 'ru_maxrss de tout le processus en KiB Linux, pas un nombre d’allocations.',
        'sourceSHA256': {}, 'runs': [], 'summaries': [],
    }
    binaries = {}
    for role, source in inputs:
        package = output / role
        shutil.copytree(source / 'Sources/FluxIPTVCore', package / 'Sources/FluxIPTVCore')
        bench = package / 'Sources/CatalogBench/main.swift'
        bench.parent.mkdir(parents=True)
        bench.write_text(SOURCE_SWIFT)
        setting = '' if role == 'baseline-99f4331' else ', swiftSettings: [.define("CATALOG_VERSIONS_BENCH")]'
        (package / 'Package.swift').write_text(
            '// swift-tools-version: 5.9\nimport PackageDescription\n'
            'let package = Package(name: "CatalogBench", products: '
            '[.executable(name: "CatalogBench", targets: ["CatalogBench"])], targets: [\n'
            '    .target(name: "FluxIPTVCore", path: "Sources/FluxIPTVCore"),\n'
            '    .executableTarget(name: "CatalogBench", dependencies: ["FluxIPTVCore"]'
            + setting + ')\n])\n')
        command = [args.swift, 'build', '--package-path', str(package),
                   '--configuration', 'release', '--product', 'CatalogBench', '--jobs', '2']
        if args.cache_path:
            command.extend(['--cache-path', str(args.cache_path.resolve())])
        with (output / (role + '-build.log')).open('w') as log:
            subprocess.run(command, text=True, stdout=log, stderr=subprocess.STDOUT, check=True)
        binaries[role] = package / '.build/release/CatalogBench'
        report['sourceSHA256'][role] = {
            str(path.relative_to(package)): sha256(path)
            for path in sorted((package / 'Sources').rglob('*.swift'))
        }

    def measure(role, dataset, repetition, task):
        command = [sys.executable, str(Path(__file__).resolve()), '--child',
                   str(binaries[role]), dataset]
        if task == 'grouped-totals':
            command.append('totals')
        result = json.loads(subprocess.check_output(command, text=True))
        result.update(role=role, task=task, repetition=repetition)
        report['runs'].append(result)
        with (output / 'runs.jsonl').open('a') as log:
            log.write(json.dumps(result, sort_keys=True) + '\n')
        (output / 'results.json').write_text(json.dumps(report, indent=2, ensure_ascii=False) + '\n')
        print(json.dumps(result, sort_keys=True), flush=True)

    for dataset in ['paired', 'unique']:
        for repetition in range(1, args.repetitions + 1):
            for role, _ in inputs:
                measure(role, dataset, repetition, 'index-and-matching')
    for role, _ in inputs:
        if role != 'baseline-99f4331':
            for dataset in ['paired', 'unique']:
                measure(role, dataset, 1, 'grouped-totals')

    for dataset in ['30000-works-two-versions', '60000-ungroupable']:
        dataset_checksums = set()
        for role, _ in inputs:
            rows = [r for r in report['runs'] if r['dataset'] == dataset
                    and r['role'] == role and r['task'] == 'index-and-matching']
            dataset_checksums.update(r['matchingChecksum'] for r in rows)
            expected_visible = 30000 if dataset == '30000-works-two-versions' and role != 'baseline-99f4331' else 60000
            if any(r['visibleItems'] != expected_visible for r in rows):
                raise RuntimeError(f'Nombre de cartes inattendu pour {role}, {dataset}')
            report['summaries'].append({
                'dataset': dataset, 'role': role, 'n': len(rows), 'statistic': 'median',
                'matchingChecksum': rows[0]['matchingChecksum'], 'visibleItems': expected_visible,
                **{metric: statistics.median(r[metric] for r in rows)
                   for metric in ['constructionMS', 'matching20MS', 'processPeakRSSKiB']},
            })
        if len(dataset_checksums) != 1:
            raise RuntimeError(f'Checksum différent entre variantes pour {dataset}')
    (output / 'results.json').write_text(json.dumps(report, indent=2, ensure_ascii=False) + '\n')


if __name__ == '__main__':
    if len(sys.argv) > 1 and sys.argv[1] == '--child':
        child_measure(sys.argv[2:])
    else:
        main()
