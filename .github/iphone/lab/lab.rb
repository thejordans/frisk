# The widget by itself, with an app that only starts it: builds in a minute or so.
require 'xcodeproj'

path = File.join(__dir__, 'Lab.xcodeproj')
widgets = File.expand_path('../../../app/ios/Widgets', __dir__)
project = Xcodeproj::Project.new(path)
common = {
  'SWIFT_VERSION' => '5.0', 'SWIFT_ACTIVE_COMPILATION_CONDITIONS' => 'LAB',
  # as fast as the real one: iOS gives it little time
  'SWIFT_OPTIMIZATION_LEVEL' => '-O', 'CODE_SIGN_IDENTITY' => '-', 'MARKETING_VERSION' => '1.0',
  'CURRENT_PROJECT_VERSION' => '1', 'TARGETED_DEVICE_FAMILY' => '1',
  'FLUTTER_BUILD_NAME' => '1.0', 'FLUTTER_BUILD_NUMBER' => '1', 'DEVELOPMENT_LANGUAGE' => 'en'
}
both = project.new_file(File.join(widgets, 'TrainingActivity.swift'))
make = lambda do |type, name, files, settings|
  t = project.new_target(type, name, :ios, '17.0', nil, :swift)
  t.frameworks_build_phase.files.to_a.each(&:remove_from_project)
  t.add_file_references(files)
  t.build_configurations.each { |c| c.build_settings.merge!(common).merge!('PRODUCT_NAME' => name).merge!(settings) }
  t
end
app = make.call(:application, 'Lab', [project.new_file('Lab.swift'), both], {
  'PRODUCT_BUNDLE_IDENTIFIER' => 'com.brallex.frisk.lab', 'GENERATE_INFOPLIST_FILE' => 'YES',
  'INFOPLIST_KEY_NSSupportsLiveActivities' => 'YES',
  'INFOPLIST_KEY_UILaunchScreen_Generation' => 'YES'
})
live = make.call(:app_extension, 'LabWidgets', [project.new_file(File.join(widgets, 'FriskWidgets.swift')), both], {
  'PRODUCT_BUNDLE_IDENTIFIER' => 'com.brallex.frisk.lab.widgets', 'SKIP_INSTALL' => 'YES',
  'INFOPLIST_FILE' => File.join(widgets, 'Info.plist')
})
live.resources_build_phase.add_file_reference(project.new_file(File.join(widgets, 'Until.ttf')))
app.add_dependency(live)
embed = app.new_copy_files_build_phase('Embed Foundation Extensions')
embed.symbol_dst_subfolder_spec = :plug_ins
embed.add_file_reference(live.product_reference).settings = { 'ATTRIBUTES' => ['RemoveHeadersOnCopy'] }
test = make.call(:ui_test_bundle, 'LabTest', [project.new_file('LabTest.swift')], {
  'PRODUCT_BUNDLE_IDENTIFIER' => 'com.brallex.frisk.lab.test', 'GENERATE_INFOPLIST_FILE' => 'YES'
})
project.save
scheme = Xcodeproj::XCScheme.new
scheme.add_build_target(app)
scheme.add_test_target(test)
scheme.save_as(path, 'Lab', true)
