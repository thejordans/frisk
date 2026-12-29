# An Xcode project of only the test beside it: it opens no app of its own, it uses the phone.
require 'xcodeproj'

path = File.join(__dir__, 'Locked.xcodeproj')
project = Xcodeproj::Project.new(path)
target = project.new_target(:ui_test_bundle, 'Locked', :ios, '17.0')
target.add_file_references([project.new_file('Locked.swift')])
target.build_configurations.each do |c|
  c.build_settings.merge!(
    'PRODUCT_NAME' => 'Locked',
    'PRODUCT_BUNDLE_IDENTIFIER' => 'com.brallex.frisk.locked',
    'GENERATE_INFOPLIST_FILE' => 'YES',
    'SWIFT_VERSION' => '5.0',
    'CODE_SIGN_IDENTITY' => '-'
  )
end
project.save
scheme = Xcodeproj::XCScheme.new
scheme.add_test_target(target)
scheme.save_as(path, 'Locked', true)
