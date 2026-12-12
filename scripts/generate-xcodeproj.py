#!/usr/bin/env python3
"""Regenerate the shared and Apple TV-only Xcode projects from the same sources."""
from __future__ import annotations
import argparse
import hashlib
import os
import plistlib
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CORE = sorted((ROOT / 'Sources' / 'FluxIPTVCore').glob('*.swift'))
MAC = sorted((ROOT / 'FluxIPTVMac').glob('*.swift'))
COMPAT = sorted((ROOT / 'FluxIPTVMac' / 'Compatibility').glob('*.[ch]'))
assert CORE and MAC and len(COMPAT) == 2
# The Apple TV has the pictures behind the screens at the size it decodes
# them, 1920 pixels (scripts/make-tv-backdrops.swift); the Mac, the iPhone
# and the iPad use the Full HD or 4K originals.
BACKDROPS = sorted(p.name for p in (ROOT / 'FluxIPTVMac' / 'Backdrops').glob('*.jpg'))
TV_BACKDROPS = sorted(p.name for p in (ROOT / 'FluxIPTVMac' / 'BackdropsTV' / 'Backdrops').glob('*.jpg'))
if not BACKDROPS or BACKDROPS != TV_BACKDROPS:
    raise SystemExit('FluxIPTVMac/BackdropsTV/Backdrops does not hold the pictures of FluxIPTVMac/Backdrops: '
                     'run xcrun swift scripts/make-tv-backdrops.swift')


def uid(value: str) -> str:
    return hashlib.sha1(value.encode()).hexdigest()[:24].upper()


def item(key: str, isa: str, body: str) -> str:
    return f'\t\t{uid(key)} /* {key} */ = {{isa = {isa}; {body.rstrip()}{"" if body.rstrip().endswith(";") else ";"} }};'


def refs(files, phase=''):
    return ' '.join(f'{uid(str(p))} /* {p.name}{phase} */,' for p in files)


def bfile(p):
    return uid('build ' + str(p.relative_to(ROOT)))


def fref(p):
    return uid('file ' + str(p.relative_to(ROOT)))

# Shared sources, distinct application targets and bundle IDs; the macOS ID is unchanged.
PLATFORMS = [
    dict(name='FluxIPTV', suffix='mac', sdk='macosx', supported='macosx', deployment='MACOSX_DEPLOYMENT_TARGET = 14.0;', bundle='com.m4d135.FluxIPTV', plist='Info.plist', family='', extra='CODE_SIGN_ENTITLEMENTS = FluxIPTVMac/FluxIPTV.entitlements; ENABLE_APP_SANDBOX = YES; SWIFT_OBJC_BRIDGING_HEADER = FluxIPTVMac/Compatibility/LegacyKeychainInteraction.h;'),
    dict(name='FluxIPTViOS', suffix='ios', sdk='iphoneos', supported='"iphoneos iphonesimulator"', deployment='IPHONEOS_DEPLOYMENT_TARGET = 17.0;', bundle='com.m4d135.FluxIPTV.ios', plist='Info-iOS.plist', family='TARGETED_DEVICE_FAMILY = "1,2";', extra='SUPPORTS_MACCATALYST = NO;'),
    dict(name='FluxIPTVTV', suffix='tv', sdk='appletvos', supported='"appletvos appletvsimulator"', deployment='TVOS_DEPLOYMENT_TARGET = 17.0;', bundle='com.m4d135.FluxIPTV.tv', plist='Info-tvOS.plist', family='TARGETED_DEVICE_FAMILY = 3;', extra='SWIFT_OBJC_BRIDGING_HEADER = FluxIPTVMac/Compatibility/LegacyKeychainInteraction.h;'),
]
META = ['Info.plist', 'Info-iOS.plist', 'Info-tvOS.plist', 'FluxIPTV.entitlements']
# Catalog of each platform and the name of its icon in it.
ASSETS = {'mac': ('assets', 'AppIcon'), 'ios': ('assets', 'AppIcon'), 'tv': ('assets-tv', '"App Icon & Top Shelf Image"')}
CATALOG_PATHS = {'assets': 'Assets.xcassets', 'assets-tv': 'AssetsTV.xcassets'}

def k(p, key):
    # Retain the original Mac target ID / scheme compatibility.
    return key if p['suffix'] == 'mac' else key + '-' + p['suffix']

def bkey(p, file): return k(p, 'build ' + str(file.relative_to(ROOT)))

def ref_list(ids): return ' '.join(uid(i) + ',' for i in ids)

# Generate the distribution project separately to preserve direct updates.
APP_STORE = os.environ.get('FLUX_APP_STORE') == '1'

def conditions(config):
    names = (['DEBUG'] if config == 'Debug' else []) + (['FLUX_APP_STORE'] if APP_STORE else [])
    return f'SWIFT_ACTIVE_COMPILATION_CONDITIONS = "{" ".join(names)}";' if names else ''

def generate(platforms, project_name):
    objects = []
    compat = COMPAT if any(p['suffix'] in ('mac', 'tv') for p in platforms) else []
    for file in CORE + MAC:
        objects.append(f'\t\t{fref(file)} /* {file.name} */ = {{isa = PBXFileReference; lastKnownFileType = sourcecode.swift; path = {file.name}; sourceTree = "<group>"; }};')
    for file in compat:
        file_type = 'sourcecode.c.c' if file.suffix == '.c' else 'sourcecode.c.h'
        objects.append(f'\t\t{fref(file)} /* {file.name} */ = {{isa = PBXFileReference; lastKnownFileType = {file_type}; path = {file.name}; sourceTree = "<group>"; }};')
    if compat:
        objects.append(item('compat', 'PBXGroup', 'children = (' + ' '.join(f'{fref(p)},' for p in compat) + '); path = Compatibility; sourceTree = "<group>"'))
    for name in META:
        objects.append(f'\t\t{uid("meta " + name)} /* {name} */ = {{isa = PBXFileReference; lastKnownFileType = text.plist.xml; path = {name}; sourceTree = "<group>"; }};')
    # The pictures drawn for the screens, chosen in the studio of the appearance;
    # those of the Apple TV are smaller, under the same name in its bundle.
    backdrops = []
    if any(p['suffix'] != 'tv' for p in platforms):
        objects.append(item('backdrop-resources', 'PBXFileReference', 'lastKnownFileType = folder; path = Backdrops; sourceTree = "<group>"'))
        backdrops.append('backdrop-resources')
    if any(p['suffix'] == 'tv' for p in platforms):
        objects.append(item('backdrop-tv-resources', 'PBXFileReference', 'lastKnownFileType = folder; name = Backdrops; path = BackdropsTV/Backdrops; sourceTree = "<group>"'))
        backdrops.append('backdrop-tv-resources')
    objects.append(item('strings-catalog', 'PBXFileReference', 'lastKnownFileType = text.json.xcstrings; name = Localizable.xcstrings; path = ../web/Localizable.xcstrings; sourceTree = "<group>"'))
    # The Mac shows the name of the bundle, which its updates keep, unless it is told another one in the language of its user.
    names = any(p['suffix'] == 'mac' for p in platforms)
    if names:
        objects.append(item('name-catalog', 'PBXFileReference', 'lastKnownFileType = text.json.xcstrings; path = InfoPlist.xcstrings; sourceTree = "<group>"'))
    objects.append(item('dockpack-resources', 'PBXFileReference', 'lastKnownFileType = folder; path = DockPacks; sourceTree = "<group>"'))
    # What the applications and VLCKit read of the device, for the App Store.
    objects.append(item('privacy-policy', 'PBXFileReference', 'lastKnownFileType = text; path = ../docs/CONFIDENTIALITE.md; sourceTree = "<group>"'))
    objects.append(item('vlc-license', 'PBXFileReference', 'lastKnownFileType = text; path = ../docs/VLCKit-LGPL-2.1.txt; sourceTree = "<group>"'))
    objects.append(item('privacy-resource', 'PBXFileReference', 'lastKnownFileType = text.xml; path = PrivacyInfo.xcprivacy; sourceTree = "<group>"'))
    # The icons, drawn by scripts/make-icons.swift: one catalog for the Mac
    # and the iPhone, one for the layered icon and the Top Shelf of tvOS.
    catalogs = sorted({ASSETS[p['suffix']][0] for p in platforms})
    for catalog in catalogs:
        objects.append(item(catalog, 'PBXFileReference', f'lastKnownFileType = folder.assetcatalog; path = {CATALOG_PATHS[catalog]}; sourceTree = "<group>"'))
    root_groups = ['core-parent', 'mac-parent', 'products']
    if APP_STORE and any(p['suffix'] == 'tv' for p in platforms):
        objects.append(item('store-tv-decoder', 'PBXFileReference',
                            'lastKnownFileType = wrapper.xcframework; path = build/AppStoreDecoder/VLCKit.xcframework; sourceTree = SOURCE_ROOT'))
        root_groups.append('store-tv-decoder')
    children = ', '.join(uid(group) for group in root_groups)
    objects.append(item('root', 'PBXGroup', f'children = ({children},); sourceTree = "<group>"'))
    objects.append(item('core-parent', 'PBXGroup', f'children = ({uid("core")},); path = Sources; sourceTree = "<group>"'))
    objects.append(item('core', 'PBXGroup', 'children = (' + ' '.join(f'{fref(p)},' for p in CORE) + '); path = FluxIPTVCore; sourceTree = "<group>"'))
    objects.append(item('mac-parent', 'PBXGroup', 'children = (' + ' '.join(f'{fref(p)},' for p in MAC) + ' ' + ref_list(['meta '+s for s in META] + backdrops + ['dockpack-resources', 'privacy-resource', 'privacy-policy', 'vlc-license', 'strings-catalog'] + catalogs + (['compat'] if compat else []) + (['name-catalog'] if names else [])) + '); path = FluxIPTVMac; name = FluxIPTVShared; sourceTree = "<group>"'))
    objects.append(item('products', 'PBXGroup', f'children = ({ref_list([k(p, "product") for p in platforms])}); name = Products; sourceTree = "<group>"'))
    package_keys = []
    if any(p['suffix'] == 'ios' or (p['suffix'] == 'tv' and not APP_STORE) for p in platforms):
        objects.append(item('vlc-package', 'XCRemoteSwiftPackageReference', 'repositoryURL = "https://github.com/videolan/vlckit.git"; requirement = {kind = revision; revision = 7f98c70f9f0c11fbdf828220890bd6280361ae99; }'))
        package_keys.append('vlc-package')
    if not APP_STORE and any(p['suffix'] == 'tv' for p in platforms):
        # The Apple TV reads the YouTube trailer of the fiche itself, with the
        # local package (lot YT, 12/12); the build sent to the App Store leaves
        # it out, against the terms of YouTube (rules 5.2.2 and 5.2.3).
        objects.append(item('youtube-package', 'XCLocalSwiftPackageReference', 'relativePath = vendor/YouTubeKit'))
        package_keys.append('youtube-package')
    if not APP_STORE and any(p['suffix'] == 'mac' for p in platforms):
        objects.append(item('update-package', 'XCRemoteSwiftPackageReference', 'repositoryURL = "https://github.com/sparkle-project/Sparkle.git"; requirement = {kind = exactVersion; version = 2.10.1; }'))
        package_keys.append('update-package')

    for p in platforms:
        n=p['name']; u=lambda key:uid(k(p,key))
        objects.append(item(k(p,'product'), 'PBXFileReference', f'explicitFileType = wrapper.application; includeInIndex = 0; path = {n}.app; sourceTree = BUILT_PRODUCTS_DIR'))
        target_sources = CORE + MAC + ([file for file in compat if file.suffix == '.c'] if p['suffix'] in ('mac', 'tv') else [])
        for file in target_sources:
            objects.append(item(bkey(p,file), 'PBXBuildFile', f'fileRef = {fref(file)}'))
        objects.append(item(k(p,'sources-phase'), 'PBXSourcesBuildPhase', f'buildActionMask = 2147483647; files = ({ref_list([bkey(p,file) for file in target_sources])}); runOnlyForDeploymentPostprocessing = 0'))
        framework_keys = []
        product_keys = []
        embed = ''
        if APP_STORE and p['suffix'] == 'tv':
            objects.append(item(k(p,'vlc-build'), 'PBXBuildFile', f'fileRef = {uid("store-tv-decoder")}'))
            objects.append(item(k(p,'vlc-embed'), 'PBXBuildFile',
                                f'fileRef = {uid("store-tv-decoder")}; settings = {{ATTRIBUTES = (CodeSignOnCopy, RemoveHeadersOnCopy,); }}'))
            objects.append(item(k(p,'embed-frameworks'), 'PBXCopyFilesBuildPhase',
                                f'buildActionMask = 2147483647; dstPath = ""; dstSubfolderSpec = 10; files = ({u("vlc-embed")},); name = "Embed tvOS decoder"; runOnlyForDeploymentPostprocessing = 0'))
            framework_keys.append(k(p, 'vlc-build'))
            embed = ' ' + u('embed-frameworks') + ','
        elif p['suffix'] != 'mac':
            objects.append(item(k(p,'vlc-product'), 'XCSwiftPackageProductDependency', f'package = {uid("vlc-package")}; productName = VLCKit'))
            objects.append(item(k(p,'vlc-build'), 'PBXBuildFile', f'productRef = {u("vlc-product")}'))
            framework_keys.append(k(p, 'vlc-build'))
            product_keys.append(k(p, 'vlc-product'))
        if p['suffix'] == 'tv' and not APP_STORE:
            objects.append(item(k(p,'youtube-product'), 'XCSwiftPackageProductDependency', f'package = {uid("youtube-package")}; productName = YouTubeKit'))
            objects.append(item(k(p,'youtube-build'), 'PBXBuildFile', f'productRef = {u("youtube-product")}'))
            framework_keys.append(k(p, 'youtube-build'))
            product_keys.append(k(p, 'youtube-product'))
        if p['suffix'] == 'mac' and not APP_STORE:
            objects.append(item(k(p,'update-product'), 'XCSwiftPackageProductDependency', f'package = {uid("update-package")}; productName = Sparkle'))
            objects.append(item(k(p,'update-build'), 'PBXBuildFile', f'productRef = {u("update-product")}'))
            framework_keys.append(k(p, 'update-build'))
            product_keys.append(k(p, 'update-product'))
        objects.append(item(k(p,'frameworks-phase'), 'PBXFrameworksBuildPhase', f'buildActionMask = 2147483647; files = ({ref_list(framework_keys)}); runOnlyForDeploymentPostprocessing = 0'))
        objects.append(item(k(p,'backdrop-build'), 'PBXBuildFile', f'fileRef = {uid("backdrop-tv-resources" if p["suffix"] == "tv" else "backdrop-resources")}'))
        objects.append(item(k(p,'dockpack-build'), 'PBXBuildFile', f'fileRef = {uid("dockpack-resources")}'))
        objects.append(item(k(p,'strings-build'), 'PBXBuildFile', f'fileRef = {uid("strings-catalog")}'))
        objects.append(item(k(p,'policy-build'), 'PBXBuildFile', f'fileRef = {uid("privacy-policy")}'))
        objects.append(item(k(p,'license-build'), 'PBXBuildFile', f'fileRef = {uid("vlc-license")}'))
        objects.append(item(k(p,'privacy-build'), 'PBXBuildFile', f'fileRef = {uid("privacy-resource")}'))
        catalog, icon = ASSETS[p['suffix']]
        objects.append(item(k(p,'assets-build'), 'PBXBuildFile', f'fileRef = {uid(catalog)}'))
        name_build = ''
        if p['suffix'] == 'mac':
            objects.append(item(k(p,'name-build'), 'PBXBuildFile', f'fileRef = {uid("name-catalog")}'))
            name_build = u('name-build') + ', '
        objects.append(item(k(p,'resources-phase'), 'PBXResourcesBuildPhase', f'buildActionMask = 2147483647; files = ({name_build}{u("backdrop-build")}, {u("dockpack-build")}, {u("strings-build")}, {u("privacy-build")}, {u("policy-build")}, {u("license-build")}, {u("assets-build")},); runOnlyForDeploymentPostprocessing = 0'))
        prepare = ''
        if p['suffix'] == 'mac':
            objects.append(item('prepare-mac-decoder', 'PBXShellScriptBuildPhase',
                'buildActionMask = 2147483647; files = (); inputPaths = ("$(SRCROOT)/scripts/prepare-mac-decoder.sh",); '
                'outputPaths = ("$(TARGET_BUILD_DIR)/$(FRAMEWORKS_FOLDER_PATH)/VLCKit.framework/Versions/A/VLCKit",); '
                'name = "Prepare stable macOS decoder"; runOnlyForDeploymentPostprocessing = 0; shellPath = /bin/bash; '
                r'shellScript = "/bin/bash \"$SRCROOT/scripts/prepare-mac-decoder.sh\"";'))
            prepare = uid('prepare-mac-decoder') + ', '
        objects.append(item(k(p,'target'), 'PBXNativeTarget', f'buildConfigurationList = {u("target-configs")}; buildPhases = ({prepare}{u("sources-phase")}, {u("frameworks-phase")}, {u("resources-phase")},{embed}); buildRules = (); dependencies = (); packageProductDependencies = ({ref_list(product_keys)}); name = {n}; productName = {n}; productReference = {u("product")}; productType = "com.apple.product-type.application"'))
        info_path = p.get('info_path', 'FluxIPTVMac/' + p['plist'])
        for config in ['Debug','Release']:
            settings = f"""
            ASSETCATALOG_COMPILER_APPICON_NAME = {icon};
            CODE_SIGN_STYLE = Automatic;
            CURRENT_PROJECT_VERSION = 106;
            GENERATE_INFOPLIST_FILE = NO;
            INFOPLIST_FILE = {info_path};
            SDKROOT = {p['sdk']};
            {p['deployment']}
            {p['family']}
            {p['extra']}
            LD_RUNPATH_SEARCH_PATHS = "$(inherited) @executable_path/{'../Frameworks' if p['suffix'] == 'mac' else 'Frameworks'}";
            {'ENABLE_DEBUG_DYLIB = NO; ENABLE_USER_SCRIPT_SANDBOXING = NO; FRAMEWORK_SEARCH_PATHS = "$(TARGET_BUILD_DIR)/$(FRAMEWORKS_FOLDER_PATH)"; OTHER_SWIFT_FLAGS = "$(inherited) -D FLUX_MAC_VLC";' if p['suffix'] == 'mac' else ''}
            MARKETING_VERSION = 0.9.64;
            PRODUCT_BUNDLE_IDENTIFIER = {p['bundle']};
            PRODUCT_NAME = "$(TARGET_NAME)";
            SWIFT_VERSION = 5.0;
            SWIFT_STRICT_CONCURRENCY = minimal;
            SUPPORTED_PLATFORMS = {p['supported']};
            {'ONLY_ACTIVE_ARCH = YES;' if config == 'Debug' else ''}
            {conditions(config)}
            """
            objects.append(item(k(p,f'target-{config}'), 'XCBuildConfiguration', f'buildSettings = {{{settings}}}; name = {config}'))
        objects.append(item(k(p,'target-configs'), 'XCConfigurationList', f'buildConfigurations = ({u("target-Debug")}, {u("target-Release")},); defaultConfigurationIsVisible = 0; defaultConfigurationName = Release'))

    attrs=' '.join(f'{uid(k(p,"target"))} = {{CreatedOnToolsVersion = 16.0;}};' for p in platforms)
    objects.append(item('project', 'PBXProject', f'attributes = {{BuildIndependentTargetsInParallel = 1; LastUpgradeCheck = 1600; TargetAttributes = {{{attrs}}}; }}; buildConfigurationList = {uid("project-configs")}; compatibilityVersion = "Xcode 14.0"; developmentRegion = fr; hasScannedForEncodings = 0; knownRegions = (fr, en, Base,); mainGroup = {uid("root")}; productRefGroup = {uid("products")}; projectDirPath = ""; projectRoot = ""; packageReferences = ({ref_list(package_keys)}); targets = ({ref_list([k(p,"target") for p in platforms])})'))
    for config in ['Debug','Release']:
        opt = '"-Onone"' if config == 'Debug' else '"-O"'
        # Release compiles the module whole, as SwiftPM does: a generic of one
        # file is then specialized where another file calls it. File by file,
        # the twelve titles of the dock took 69 to 94 µs instead of 11 to 21
        # on a Mac (bench of the 0.9.10). Release also strips the executable,
        # as an archive does: 19 MB of names that only a debugger reads, which
        # the dSYM beside the application keeps. Debug stays incremental and
        # keeps its symbols.
        release = ' SWIFT_COMPILATION_MODE = wholemodule; DEPLOYMENT_POSTPROCESSING = YES;' if config == 'Release' else ''
        objects.append(item(f'project-{config}', 'XCBuildConfiguration', f'buildSettings = {{ALWAYS_SEARCH_USER_PATHS = NO; CLANG_ENABLE_MODULES = YES; CLANG_ENABLE_OBJC_ARC = YES; SWIFT_OPTIMIZATION_LEVEL = {opt};{release} }}; name = {config}'))
    objects.append(item('project-configs','XCConfigurationList', f'buildConfigurations = ({uid("project-Debug")}, {uid("project-Release")},); defaultConfigurationIsVisible = 0; defaultConfigurationName = Release'))
    text = '// !$*UTF8*$!\n{\n    archiveVersion = 1;\n    classes = {};\n    objectVersion = 56;\n    objects = {\n' + '\n'.join(objects) + f'\n    }};\n    rootObject = {uid("project")};\n}}\n'
    project = ROOT / project_name
    project.mkdir(exist_ok=True)
    output = project / 'project.pbxproj'
    output.write_text('\n'.join(line.rstrip() for line in text.splitlines()) + '\n')
    # Each project has only its own shared schemes and keeps stable target IDs.
    scheme_dir = project / 'xcshareddata' / 'xcschemes'
    scheme_dir.mkdir(parents=True, exist_ok=True)
    base = (ROOT / 'FluxIPTV.xcodeproj' / 'xcshareddata' / 'xcschemes' / 'FluxIPTV.xcscheme').read_text()
    for p in platforms:
        n = p['name']
        scheme = base.replace(uid('target'), uid(k(p, 'target'))).replace('BuildableName="FluxIPTV.app"', f'BuildableName="{n}.app"').replace('BlueprintName="FluxIPTV"', f'BlueprintName="{n}"').replace('container:FluxIPTV.xcodeproj', f'container:{project_name}')
        if p['suffix'] == 'tv':
            # The normal Apple TV launch installs the optimized app without a
            # debugger. Debug remains available for development and UI fixtures.
            scheme = scheme.replace('<LaunchAction buildConfiguration="Debug" selectedDebuggerIdentifier="Xcode.DebuggerFoundation.Debugger.LLDB" selectedLauncherIdentifier="Xcode.IDEFoundation.Launcher.LLDB"',
                                    '<LaunchAction buildConfiguration="Release" selectedDebuggerIdentifier="" selectedLauncherIdentifier="Xcode.IDEFoundation.Launcher.PosixSpawn"')
        (scheme_dir / f'{n}.xcscheme').write_text(scheme)
    workspace = project / 'project.xcworkspace'
    workspace.mkdir(exist_ok=True)
    (workspace / 'contents.xcworkspacedata').write_text('<?xml version="1.0" encoding="UTF-8"?>\n<Workspace version="1.0"><FileRef location="self:"></FileRef></Workspace>\n')
    print(f'Generated {output} ({len(MAC) + len(CORE)} shared Swift files, {len(platforms)} targets)')


parser = argparse.ArgumentParser(description='Generate the FLUX Xcode projects.')
parser.add_argument('--mac-tv-only', action='store_true',
                    help='Generate the Mac and Apple TV Store schemes without resolving the iOS SDK.')
args = parser.parse_args()
if args.mac_tv_only and not APP_STORE:
    parser.error('--mac-tv-only requires FLUX_APP_STORE=1')

if APP_STORE:
    project_name = 'FluxIPTV-AppStore.xcodeproj'
    store = ROOT / project_name
    store.mkdir(exist_ok=True)
    mac, ios, tv = PLATFORMS
    # The direct Mac channel uses Sparkle helpers. Exclude its feed, keys and
    # sandbox exceptions from the Store app as well as excluding the SDK itself.
    inputs = ROOT / 'FluxIPTVMac'
    info = plistlib.loads((inputs / mac['plist']).read_bytes())
    info = {key: value for key, value in info.items() if not key.startswith('SU')}
    (store / 'Info-Mac.plist').write_bytes(plistlib.dumps(info))
    entitlements = plistlib.loads((inputs / 'FluxIPTV.entitlements').read_bytes())
    entitlements.pop('com.apple.security.temporary-exception.mach-lookup.global-name')
    (store / 'Mac.entitlements').write_bytes(plistlib.dumps(entitlements))
    mac = dict(mac, info_path=f'{project_name}/Info-Mac.plist',
               extra=mac['extra'].replace('FluxIPTVMac/FluxIPTV.entitlements', f'{project_name}/Mac.entitlements'))
    generate([mac, tv] if args.mac_tv_only else [mac, ios, tv], project_name)
    lock = Path('project.xcworkspace/xcshareddata/swiftpm/Package.resolved')
    if args.mac_tv_only:
        (store / lock).unlink(missing_ok=True)
        (store / 'xcshareddata/xcschemes/FluxIPTViOS.xcscheme').unlink(missing_ok=True)
    else:
        # The iOS Store target uses the same package as the direct TV project.
        (store / lock.parent).mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / 'FluxIPTV-AppleTV.xcodeproj' / lock, store / lock)
else:
    generate(PLATFORMS, 'FluxIPTV.xcodeproj')
    generate([p for p in PLATFORMS if p['suffix'] == 'tv'], 'FluxIPTV-AppleTV.xcodeproj')
