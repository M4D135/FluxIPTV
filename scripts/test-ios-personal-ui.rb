#!/usr/bin/env ruby
# Add an isolated XCTest target to a disposable iOS checkout.
require 'xcodeproj'
require 'fileutils'

source = File.expand_path('..', __dir__)
fixture, sim, output, packages = ARGV
abort 'Usage: test-ios-personal-ui.rb COPY SIMULATOR_UUID OUTPUT_DIRECTORY PACKAGE_CACHE' unless packages
fixture = File.expand_path(fixture)
output = File.expand_path(output)
abort 'Expected a separate, disposable checkout copy' if fixture == source || File.exist?(File.join(fixture, '.git'))
abort 'Expected a simulator UUID' unless sim.match?(/\A[0-9A-Fa-f-]{36}\z/)
FileUtils.mkdir_p(output)
FileUtils.cp(File.join(fixture, 'Tests/Native/TouchLibrarySmokeApp.swift'), File.join(fixture, 'FluxIPTVMac/FluxIPTVApp.swift'))
project = Xcodeproj::Project.open(File.join(fixture, 'FluxIPTV.xcodeproj'))
app = project.targets.find { |target| target.name == 'FluxIPTViOS' }
app.build_configurations.each { |configuration| configuration.build_settings['PRODUCT_BUNDLE_IDENTIFIER'] = 'com.dockiptv.fixture.touch' }
tests = project.new_target(:ui_test_bundle, 'DockTouchTests', :ios, '17.0')
tests.build_configurations.each do |configuration|
  configuration.build_settings.merge!('PRODUCT_BUNDLE_IDENTIFIER' => 'com.dockiptv.fixture.touch.tests',
    'PRODUCT_NAME' => 'DockTouchTests', 'TEST_TARGET_NAME' => app.name, 'GENERATE_INFOPLIST_FILE' => 'YES', 'SWIFT_VERSION' => '5.0',
    'TARGETED_DEVICE_FAMILY' => '1,2')
end
tests.add_dependency(app)
file = project.main_group.new_file('Tests/Native/TouchLibraryNavigationTests.swift')
tests.source_build_phase.add_file_reference(file)
project.save
scheme = Xcodeproj::XCScheme.new
scheme.add_build_target(app)
scheme.add_test_target(tests)
scheme.set_launch_target(app)
scheme.save_as(project.path, 'DockTouchTests', true)
exec 'xcodebuild', '-scheme', 'DockTouchTests', '-project', project.path.to_s, '-configuration', 'Debug',
  '-destination', "platform=iOS Simulator,id=#{sim}", '-derivedDataPath', File.join(output, 'derived'),
  '-clonedSourcePackagesDirPath', packages, '-disableAutomaticPackageResolution', '-parallel-testing-enabled', 'NO',
  '-resultBundlePath', File.join(output, 'touch.xcresult'), 'CODE_SIGNING_ALLOWED=NO',
  'SWIFT_ACTIVE_COMPILATION_CONDITIONS=DEBUG FLUX_CATALOG_UI_TESTING', 'ONLY_ACTIVE_ARCH=YES', 'test'
