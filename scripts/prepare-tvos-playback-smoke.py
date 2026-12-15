#!/usr/bin/env python3
"""Prepare a standalone Xcode test project for a simulator or paired Apple TV."""
import argparse
import hashlib
import json
from pathlib import Path
import plistlib
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET


ROOT = Path(__file__).resolve().parents[1]
NAME = 'FluxPlaybackQualification'
BUNDLE_ID = 'com.m4d135.FluxIPTV.PlaybackQualification'


def omit_trailer_package(objects, root, target):
    # The temporary project has no vendor directory and the playback fixture has no trailers.
    packages = {key for key in root['packageReferences']
                if objects[key].get('relativePath') == 'vendor/YouTubeKit'}
    products = {key for key in target['packageProductDependencies'] if objects[key].get('package') in packages}
    for key in target['buildPhases']:
        phase = objects[key]
        if phase['isa'] == 'PBXFrameworksBuildPhase':
            for link in phase['files'][:]:
                if objects[link].get('productRef') in products:
                    phase['files'].remove(link)
                    del objects[link]
    for key in products:
        target['packageProductDependencies'].remove(key)
        del objects[key]
    for key in packages:
        root['packageReferences'].remove(key)
        del objects[key]


def adaptive_fixture(directory: Path, ffmpeg: str, uhd: bool) -> list[Path]:
    """Two aligned variants. The lower one fits both preview limits."""
    manifest = ['#EXTM3U', '#EXT-X-INDEPENDENT-SEGMENTS']
    top = (3840, 2160, 11500) if uhd else (1920, 1080, 4800)
    for width, height, kbps in [(1280, 720, 1200), top]:
        name = f'hls-{height}'
        subprocess.run([
            ffmpeg, '-nostdin', '-v', 'error', '-f', 'lavfi', '-i', f'testsrc2=size={width}x{height}:rate=25',
            '-f', 'lavfi', '-i', 'anullsrc=r=48000:cl=stereo', '-t', '60', '-c:a', 'aac', '-b:a', '96k',
            '-c:v', 'libx264', '-preset', 'ultrafast', '-pix_fmt', 'yuv420p', '-threads', '4',
            '-g', '50', '-sc_threshold', '0', '-b:v', f'{kbps}k', '-maxrate', f'{kbps}k',
            '-bufsize', f'{2 * kbps}k', '-f', 'hls', '-hls_time', '2', '-hls_playlist_type', 'vod',
            '-hls_segment_filename', name + '-%03d.ts', name + '.m3u8'
        ], cwd=directory, check=True)
        manifest += [f'#EXT-X-STREAM-INF:BANDWIDTH={(kbps + 600) * 1000},RESOLUTION={width}x{height}',
                     name + '.m3u8']
    (directory / 'hls-master.m3u8').write_text('\n'.join(manifest) + '\n')
    return sorted(directory.glob('hls-*'))


def prepare(directory: Path, store_decoder: bool = False, quality_media: Path = None,
            quality_hls: str = None, uhd: bool = False) -> Path:
    source_project = ROOT / ('FluxIPTV-AppStore.xcodeproj' if store_decoder else 'FluxIPTV-AppleTV.xcodeproj')
    project = directory / f'{NAME}.xcodeproj'
    project.mkdir()
    model = json.loads(subprocess.check_output([
        'plutil', '-convert', 'json', '-o', '-', str(source_project / 'project.pbxproj'),
    ]))
    objects = model['objects']
    root = objects[model['rootObject']]
    target_key = next(key for key in root['targets'] if objects[key]['name'] == 'FluxIPTVTV')
    target = objects[target_key]
    root['targets'] = [target_key]
    target['name'] = target['productName'] = NAME
    objects[target['productReference']]['path'] = f'{NAME}.app'
    main_group = objects[root['mainGroup']]
    main_group['children'] = [root['productRefGroup']]
    if store_decoder:
        root['packageReferences'] = []
        reference, = (key for key, entry in objects.items()
                      if entry.get('lastKnownFileType') == 'wrapper.xcframework')
        decoder = ROOT / objects[reference]['path']
        if not (decoder / 'Info.plist').is_file():
            raise SystemExit(f'Décodeur tvOS reconstruit introuvable : {decoder}')
        objects[reference].update(path=str(decoder), sourceTree='<absolute>')
        main_group['children'].append(reference)
    else:
        omit_trailer_package(objects, root, target)

    sources = sorted((ROOT / 'Sources/FluxIPTVCore').glob('*.swift'))
    sources.extend(ROOT / 'FluxIPTVMac' / f'{stem}.swift' for stem in ('PlaybackController', 'PlayerSurface', 'LiveTransportBuffer'))
    sources.extend(ROOT / 'Tests/Native' / f'{stem}.swift' for stem in ('PlaybackResumeSmoke', 'TVPlaybackResumeHost'))
    transport = directory / 'sample.ts'
    transport.write_bytes(b''.join((ROOT / f'web/assets/direct-{i}.ts').read_bytes() for i in range(3)))
    resources = [ROOT / 'Tests/Native/Fixtures/trailer.mp4', transport]
    if quality_hls:
        sources.append(ROOT / 'FluxIPTVMac/LiveTVPreviewController.swift')
        resources.extend(adaptive_fixture(directory, quality_hls, uhd))
    if quality_media is not None:
        local_video = directory / 'qualification-1080p50.mp4'
        shutil.copyfile(quality_media, local_video)
        resources.append(local_video)

    for phase in (objects[key] for key in target['buildPhases']):
        if phase['isa'] == 'PBXSourcesBuildPhase':
            files = sources
        elif phase['isa'] == 'PBXResourcesBuildPhase':
            files = resources
        else:
            continue  # Keep the actual product's VLCKit package link and embedding.
        phase['files'] = []
        for path in files:
            reference, build = (hashlib.sha1((prefix + path.name).encode()).hexdigest()[:24].upper()
                                for prefix in ('smoke file ', 'smoke build '))
            objects[reference] = dict(isa='PBXFileReference', path=str(path), name=path.name, sourceTree='<absolute>',
                                      lastKnownFileType='sourcecode.swift' if path.suffix == '.swift' else 'file')
            objects[build] = dict(isa='PBXBuildFile', fileRef=reference)
            main_group['children'].append(reference)
            phase['files'].append(build)

    info = directory / 'Info.plist'
    info.write_bytes(plistlib.dumps({
        'CFBundlePackageType': 'APPL', 'CFBundleIdentifier': '$(PRODUCT_BUNDLE_IDENTIFIER)',
        'CFBundleExecutable': '$(EXECUTABLE_NAME)', 'CFBundleName': '$(PRODUCT_NAME)',
        'CFBundleDisplayName': 'FLUX QA lecture', 'CFBundleVersion': '1', 'CFBundleShortVersionString': '1.0',
        'UIApplicationSceneManifest': {'UIApplicationSupportsMultipleScenes': False, 'UISceneConfigurations': {}},
        'NSAppTransportSecurity': {'NSAllowsLocalNetworking': True},
    }))
    config_list = objects[target['buildConfigurationList']]
    for key in config_list['buildConfigurations']:
        settings = objects[key]['buildSettings']
        settings.pop('ASSETCATALOG_COMPILER_APPICON_NAME', None)
        settings.pop('SWIFT_OBJC_BRIDGING_HEADER', None)
        settings.update(PRODUCT_NAME=NAME, PRODUCT_BUNDLE_IDENTIFIER=BUNDLE_ID, INFOPLIST_FILE=str(info),
                        SWIFT_ACTIVE_COMPILATION_CONDITIONS='$(inherited) FLUX_PLAYBACK_RESUME_SMOKE')
        if quality_hls:
            settings['SWIFT_ACTIVE_COMPILATION_CONDITIONS'] += ' FLUX_HLS_SMOKE'
    (project / 'project.pbxproj').write_bytes(plistlib.dumps(model))
    # The binary package revision and checksums remain those of the app.
    lockfile = Path('project.xcworkspace/xcshareddata/swiftpm/Package.resolved')
    if not store_decoder:
        (project / lockfile).parent.mkdir(parents=True)
        shutil.copyfile(source_project / lockfile, project / lockfile)
    scheme_path = Path('xcshareddata/xcschemes')
    scheme = ET.parse(source_project / scheme_path / 'FluxIPTVTV.xcscheme')
    for ref in scheme.findall('.//BuildableReference'):
        ref.set('ReferencedContainer', f'container:{project.name}')
        ref.set('BlueprintName', NAME)
        ref.set('BuildableName', f'{NAME}.app')
    (project / scheme_path).mkdir(parents=True)
    scheme.write(project / scheme_path / f'{NAME}.xcscheme', encoding='utf-8', xml_declaration=True)
    return project


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--parent', type=Path, help='Place the new temporary directory under this existing directory.')
    parser.add_argument('--store-decoder', action='store_true', help='Exercise the rebuilt device framework from the generated Store project.')
    parser.add_argument('--quality-media', type=Path, help='Also bundle a local 1080p50 H.264/AAC test file for --quality-video.')
    parser.add_argument('--quality-hls', metavar='FFMPEG', help='Generate 720p and 1080p renditions for --quality-hls.')
    parser.add_argument('--uhd', action='store_true', help='Test 720p and 2160p on a 4K Apple TV configured for 1080p.')
    args = parser.parse_args()
    if args.uhd and not args.quality_hls:
        parser.error('--uhd requires --quality-hls')
    directory = Path(tempfile.mkdtemp(prefix='flux-playback-tv-', dir=args.parent)).resolve()
    print(prepare(directory, args.store_decoder, args.quality_media, args.quality_hls, args.uhd))
